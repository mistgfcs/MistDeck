mod exif;
mod raw;
mod thumbnail;

pub use exif::extract_exif_metadata;
pub use raw::{extract_raw_dimensions, raw_preview_path_for};
pub use thumbnail::{extract_dominant_colors, find_existing_thumbnail};

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use image::GenericImageView;
use walkdir::WalkDir;

use crate::db::{Database, NewImageInput, ThumbUpdate};
use crate::model::{ExifInfo, is_supported_image_ext};

use raw::{path_is_raw, save_raw_preview_jpeg};
use thumbnail::{decode_image_fast, resize_for_thumb, save_thumbnail_from_resized};

pub const THUMB_MAX_DIM: u32 = 400;
pub const RAW_PREVIEW_MAX_DIM: u32 = 2560;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportPhase {
    Scanning,
    Thumbnails,
    Done,
}

#[derive(Clone, Debug)]
pub struct ImportUpdate {
    pub phase: ImportPhase,
    pub processed: usize,
    pub total: usize,
    pub imported: usize,
    pub errors: usize,
    pub done: bool,
}

/// Canonicalizes a path when possible and strips Windows verbatim `\\?\` prefix.
pub fn normalize_path(path: &Path) -> PathBuf {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    strip_windows_verbatim(resolved)
}

fn strip_windows_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path
}

pub fn collect_image_paths(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for input in inputs {
        if input.is_dir() {
            for entry in WalkDir::new(input)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let p = entry.path();
                if p.is_file() && has_supported_ext(p) {
                    let norm = normalize_path(p);
                    let key = norm.to_string_lossy().to_lowercase();
                    if seen.insert(key) {
                        out.push(norm);
                    }
                }
            }
        } else if input.is_file() && has_supported_ext(input) {
            let norm = normalize_path(input);
            let key = norm.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                out.push(norm);
            }
        }
    }

    out
}

fn has_supported_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(is_supported_image_ext)
}

fn system_time_to_unix(st: SystemTime) -> i64 {
    st.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Phase 1: fast header-only scan (no full pixel decode) so cards appear immediately.
pub fn scan_image_metadata_fast(path: &Path, thumb_dir: &Path) -> Result<NewImageInput> {
    let norm = normalize_path(path);
    let meta = fs::metadata(&norm)
        .with_context(|| format!("failed to read metadata: {}", norm.display()))?;
    let file_size = meta.len();
    let modified_at = meta.modified().map(system_time_to_unix).unwrap_or(0);
    let created_at = meta
        .created()
        .map(system_time_to_unix)
        .unwrap_or(modified_at);
    let (taken_at, exif) = extract_exif_metadata(&norm);

    let file_name = norm
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| norm.to_string_lossy().to_string());
    let title = norm
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.clone());
    let ext = norm
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (width, height) = if path_is_raw(&norm) {
        extract_raw_dimensions(&norm).unwrap_or((0, 0))
    } else {
        image::image_dimensions(&norm).unwrap_or((0, 0))
    };
    let norm_str = norm.to_string_lossy().to_string();
    let thumb_path = find_existing_thumbnail(&norm_str, modified_at, thumb_dir)
        .map(|p| p.to_string_lossy().to_string());

    Ok(NewImageInput {
        file_path: norm_str,
        file_name,
        title,
        ext,
        file_size,
        width,
        height,
        taken_at,
        created_at,
        modified_at,
        thumb_path,
        exif,
        colors: Vec::new(),
    })
}

/// Generates thumbnail & dominant colors for a single registered image.
fn generate_thumb_and_colors(
    image_id: i64,
    path: &Path,
    modified_at: i64,
    thumb_dir: &Path,
) -> Result<ThumbUpdate> {
    let norm = normalize_path(path);
    let norm_str = norm.to_string_lossy().to_string();
    let img = decode_image_fast(&norm)?;
    let is_raw = path_is_raw(&norm);
    let (width, height) = if is_raw {
        extract_raw_dimensions(&norm).unwrap_or_else(|| img.dimensions())
    } else {
        img.dimensions()
    };
    if is_raw {
        let _ = save_raw_preview_jpeg(&img, &norm_str, modified_at, thumb_dir);
    }
    let thumb = resize_for_thumb(&img, THUMB_MAX_DIM);
    let colors = extract_dominant_colors(&thumb, 5);
    let thumb_path = save_thumbnail_from_resized(&thumb, &norm_str, modified_at, thumb_dir)
        .ok()
        .map(|p| p.to_string_lossy().to_string());

    Ok(ThumbUpdate {
        image_id,
        width,
        height,
        thumb_path,
        colors,
    })
}

/// Reads an image in-place without moving, copying, or altering the source file.
#[cfg_attr(not(test), allow(dead_code))]
pub fn process_image_file(path: &Path, thumb_dir: &Path) -> Result<NewImageInput> {
    let mut input = scan_image_metadata_fast(path, thumb_dir)?;
    let norm = PathBuf::from(&input.file_path);
    let img = decode_image_fast(&norm)?;
    let is_raw = path_is_raw(&norm);
    let (width, height) = if is_raw {
        extract_raw_dimensions(&norm).unwrap_or_else(|| img.dimensions())
    } else {
        img.dimensions()
    };
    if is_raw {
        let _ = save_raw_preview_jpeg(&img, &input.file_path, input.modified_at, thumb_dir);
    }
    let thumb = resize_for_thumb(&img, THUMB_MAX_DIM);
    let colors = extract_dominant_colors(&thumb, 5);
    let thumb_path = save_thumbnail_from_resized(&thumb, &input.file_path, input.modified_at, thumb_dir)
        .ok()
        .map(|p| p.to_string_lossy().to_string());

    input.width = width;
    input.height = height;
    input.colors = colors;
    input.thumb_path = thumb_path;
    Ok(input)
}

pub fn spawn_import_job(
    inputs: Vec<PathBuf>,
    db_path: PathBuf,
    thumb_dir: PathBuf,
    target_folder_id: Option<i64>,
    target_tags: Vec<String>,
) -> Receiver<ImportUpdate> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(ImportUpdate {
            phase: ImportPhase::Scanning,
            processed: 0,
            total: 0,
            imported: 0,
            errors: 0,
            done: false,
        });

        let paths = collect_image_paths(&inputs);
        let total = paths.len();
        if total == 0 {
            let _ = tx.send(ImportUpdate {
                phase: ImportPhase::Done,
                processed: 0,
                total: 0,
                imported: 0,
                errors: 0,
                done: true,
            });
            return;
        }

        let mut db = match Database::open(&db_path) {
            Ok(db) => db,
            Err(err) => {
                log::error!("import failed to open db: {err:#}");
                let _ = tx.send(ImportUpdate {
                    phase: ImportPhase::Done,
                    processed: 0,
                    total,
                    imported: 0,
                    errors: total,
                    done: true,
                });
                return;
            }
        };

        // Phase 1: fast metadata-only scan and single bulk DB transaction.
        let mut scanned = Vec::with_capacity(total);
        let mut scan_errors = 0usize;
        for path in &paths {
            match scan_image_metadata_fast(path, &thumb_dir) {
                Ok(inp) => scanned.push(inp),
                Err(err) => {
                    log::warn!("failed to scan {}: {err:#}", path.display());
                    scan_errors += 1;
                }
            }
        }

        let registered = match db.bulk_upsert_images(&scanned, target_folder_id, &target_tags, &thumb_dir) {
            Ok(rows) => rows,
            Err(err) => {
                log::error!("bulk_upsert_images failed: {err:#}");
                let _ = tx.send(ImportUpdate {
                    phase: ImportPhase::Done,
                    processed: 0,
                    total,
                    imported: 0,
                    errors: total,
                    done: true,
                });
                return;
            }
        };

        let imported = registered.len();
        let pending: Vec<(i64, PathBuf, i64)> = registered
            .into_iter()
            .filter_map(|(id, path, modified_at, needs_work)| {
                needs_work.then_some((id, path, modified_at))
            })
            .collect();
        let pending_total = pending.len();

        if pending.is_empty() {
            let _ = tx.send(ImportUpdate {
                phase: ImportPhase::Done,
                processed: imported,
                total,
                imported,
                errors: scan_errors,
                done: true,
            });
            return;
        }

        // Notify UI immediately so all placeholder boxes appear right away.
        let _ = tx.send(ImportUpdate {
            phase: ImportPhase::Thumbnails,
            processed: 0,
            total: pending_total,
            imported,
            errors: scan_errors,
            done: false,
        });

        // Phase 2: decode + thumbnail + dominant colors in parallel across worker threads.
        let worker_count = thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4)
            .min(pending_total);
        let next_idx = AtomicUsize::new(0);
        let (res_tx, res_rx) = mpsc::channel::<Result<ThumbUpdate, String>>();

        thread::scope(|scope| {
            for _ in 0..worker_count {
                let pending_ref = &pending;
                let thumb_dir_ref = &thumb_dir;
                let next_idx_ref = &next_idx;
                let res_tx_clone = res_tx.clone();
                scope.spawn(move || {
                    loop {
                        let i = next_idx_ref.fetch_add(1, Ordering::Relaxed);
                        if i >= pending_ref.len() {
                            break;
                        }
                        let (image_id, ref path, modified_at) = pending_ref[i];
                        let res = generate_thumb_and_colors(image_id, path, modified_at, thumb_dir_ref)
                            .map_err(|err| format!("{}: {err:#}", path.display()));
                        if res_tx_clone.send(res).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(res_tx);

            let mut batch: Vec<ThumbUpdate> = Vec::with_capacity(8);
            let mut processed = 0usize;
            let mut thumb_errors = 0usize;
            let mut last_flush = Instant::now();

            loop {
                match res_rx.recv_timeout(Duration::from_millis(80)) {
                    Ok(Ok(upd)) => {
                        processed += 1;
                        batch.push(upd);
                    }
                    Ok(Err(msg)) => {
                        processed += 1;
                        thumb_errors += 1;
                        log::warn!("thumbnail generation failed: {msg}");
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }

                let should_flush =
                    !batch.is_empty() && (batch.len() >= 6 || last_flush.elapsed() >= Duration::from_millis(150));
                if should_flush {
                    if let Err(err) = db.bulk_update_thumbnails(&batch) {
                        log::warn!("bulk_update_thumbnails failed: {err:#}");
                    }
                    batch.clear();
                    last_flush = Instant::now();
                    let _ = tx.send(ImportUpdate {
                        phase: ImportPhase::Thumbnails,
                        processed,
                        total: pending_total,
                        imported,
                        errors: scan_errors + thumb_errors,
                        done: false,
                    });
                }
            }

            if !batch.is_empty()
                && let Err(err) = db.bulk_update_thumbnails(&batch)
            {
                log::warn!("final bulk_update_thumbnails failed: {err:#}");
            }

            let _ = tx.send(ImportUpdate {
                phase: ImportPhase::Done,
                processed,
                total: pending_total,
                imported,
                errors: scan_errors + thumb_errors,
                done: true,
            });
        });
    });
    rx
}

/// Fast header-only background backfill so previously imported libraries gain EXIF info.
pub fn spawn_exif_backfill_job(db_path: PathBuf) -> Receiver<usize> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut db = match Database::open(&db_path) {
            Ok(db) => db,
            Err(err) => {
                log::warn!("exif backfill failed to open db: {err:#}");
                let _ = tx.send(0);
                return;
            }
        };
        let unscanned = match db.list_unscanned_exif_images() {
            Ok(rows) => rows,
            Err(err) => {
                log::warn!("exif backfill failed to list images: {err:#}");
                let _ = tx.send(0);
                return;
            }
        };
        if unscanned.is_empty() {
            let _ = tx.send(0);
            return;
        }

        let mut updates = Vec::with_capacity(unscanned.len());
        let mut found_exif = 0usize;
        for (id, path) in unscanned {
            let (taken_at, info) = if path.exists() {
                extract_exif_metadata(&path)
            } else {
                (None, ExifInfo::default())
            };
            if !info.is_empty() {
                found_exif += 1;
            }
            updates.push((id, taken_at, info));
        }

        if let Err(err) = db.bulk_update_exif(&updates) {
            log::warn!("exif backfill bulk_update_exif failed: {err:#}");
            let _ = tx.send(0);
            return;
        }
        let _ = tx.send(found_exif);
    });
    rx
}

/// Fast header-only background backfill so previously imported RAW files gain true dimensions.
pub fn spawn_raw_dims_backfill_job(db_path: PathBuf) -> Receiver<usize> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut db = match Database::open(&db_path) {
            Ok(db) => db,
            Err(err) => {
                log::warn!("raw dims backfill failed to open db: {err:#}");
                let _ = tx.send(0);
                return;
            }
        };
        let pending = match db.list_unverified_raw_images() {
            Ok(rows) => rows,
            Err(err) => {
                log::warn!("raw dims backfill failed to list images: {err:#}");
                let _ = tx.send(0);
                return;
            }
        };
        if pending.is_empty() {
            let _ = tx.send(0);
            return;
        }

        let mut updates = Vec::with_capacity(pending.len());
        let mut updated = 0usize;
        for (id, path) in pending {
            let (w, h) = if path.exists() {
                extract_raw_dimensions(&path).unwrap_or((0, 0))
            } else {
                (0, 0)
            };
            if w > 0 && h > 0 {
                updated += 1;
            }
            updates.push((id, w, h));
        }

        if let Err(err) = db.bulk_update_raw_dimensions(&updates) {
            log::warn!("raw dims backfill bulk_update_raw_dimensions failed: {err:#}");
            let _ = tx.send(0);
            return;
        }
        let _ = tx.send(updated);
    });
    rx
}

/// Checks file existence in the background and returns `(newly_missing, restored)`.
pub fn spawn_link_verify_job(db_path: PathBuf) -> Receiver<(usize, usize)> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut db = match Database::open(&db_path) {
            Ok(db) => db,
            Err(err) => {
                log::warn!("link verify failed to open db: {err:#}");
                let _ = tx.send((0, 0));
                return;
            }
        };
        match db.verify_missing_files_detailed() {
            Ok((_total_missing, newly_missing, restored)) => {
                let _ = tx.send((newly_missing, restored));
            }
            Err(err) => {
                log::warn!("link verify failed: {err:#}");
                let _ = tx.send((0, 0));
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::exif::{
        combine_camera_name, format_exposure_bias, format_exposure_time, format_f_number,
        format_focal_length, parse_exif_datetime,
    };
    use super::raw::apply_orientation_to_dims;
    use image::{ImageBuffer, Rgb, Rgba};

    #[test]
    fn process_image_file_leaves_source_in_place_and_creates_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("originals");
        let thumb_dir = dir.path().join("thumbs");
        fs::create_dir_all(&src_dir).unwrap();

        let img_path = src_dir.join("sample.png");
        let buf: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(600, 300, |x, _y| {
            if x < 300 {
                Rgb([220, 40, 40])
            } else {
                Rgb([30, 80, 220])
            }
        });
        buf.save(&img_path).unwrap();

        let txt_path = src_dir.join("notes.txt");
        fs::write(&txt_path, b"hello").unwrap();

        let found = collect_image_paths(std::slice::from_ref(&src_dir));
        assert_eq!(found.len(), 1);

        let rec = process_image_file(&img_path, &thumb_dir).unwrap();
        assert!(img_path.exists(), "source image must remain untouched");
        assert_eq!(rec.width, 600);
        assert_eq!(rec.height, 300);
        assert_eq!(rec.ext, "png");
        assert!(rec.colors.len() >= 2);
        let tp = PathBuf::from(rec.thumb_path.expect("thumbnail path should exist"));
        assert!(tp.exists());
        assert!(tp.starts_with(&thumb_dir));
    }

    #[test]
    fn transparent_png_thumbnail_preserves_png_format() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("alpha.png");
        let thumbs = dir.path().join("thumbs");
        let buf: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_fn(64, 64, |x, y| {
            if x < 32 && y < 32 {
                Rgba([0, 0, 0, 0])
            } else {
                Rgba([40, 180, 90, 255])
            }
        });
        buf.save(&src).unwrap();

        let rec = process_image_file(&src, &thumbs).unwrap();
        let tp = rec.thumb_path.unwrap();
        assert!(tp.ends_with(".png"), "expected transparent thumb to be .png, got {tp}");
    }

    #[test]
    fn parse_exif_datetime_supports_colon_and_dash_formats() {
        assert!(parse_exif_datetime("2026:12:26 14:30:05").is_some());
        assert!(parse_exif_datetime("2026-12-26 14:30:05").is_some());
        assert!(parse_exif_datetime("invalid").is_none());
    }

    #[test]
    fn two_phase_scan_and_bulk_update_populates_placeholder_then_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("lib.sqlite");
        let thumb_dir = dir.path().join("thumbs");
        let img_path = dir.path().join("fast.png");

        let buf: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(500, 250, |_, _| Rgb([40, 150, 230]));
        buf.save(&img_path).unwrap();

        let mut db = Database::open(&db_path).unwrap();
        let scanned = scan_image_metadata_fast(&img_path, &thumb_dir).unwrap();
        assert_eq!(scanned.width, 500);
        assert_eq!(scanned.height, 250);
        assert!(scanned.thumb_path.is_none());

        let registered = db.bulk_upsert_images(&[scanned], None, &[], &thumb_dir).unwrap();
        assert_eq!(registered.len(), 1);
        let (id, path, modified_at, needs_work) = &registered[0];
        assert!(*needs_work);

        let upd = generate_thumb_and_colors(*id, path, *modified_at, &thumb_dir).unwrap();
        assert!(upd.thumb_path.is_some());
        assert!(!upd.colors.is_empty());
        db.bulk_update_thumbnails(&[upd]).unwrap();

        let items = db.query_images(&crate::model::FilterState::default()).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].thumb_path.is_some());
        assert!(!items[0].colors.is_empty());
    }

    #[test]
    fn exif_formatters_produce_clean_labels() {
        assert_eq!(format_f_number(2.8), "f/2.8");
        assert_eq!(format_f_number(8.0), "f/8");
        assert_eq!(format_exposure_time(1, 250), "1/250s");
        assert_eq!(format_exposure_time(10, 2500), "1/250s");
        assert_eq!(format_exposure_time(5, 2), "2.5s");
        assert_eq!(format_exposure_time(2, 1), "2s");
        assert_eq!(format_focal_length(Some(35.0), Some(52)), "35mm (換算52mm)");
        assert_eq!(format_focal_length(Some(50.0), Some(50)), "50mm");
        assert_eq!(format_exposure_bias(0.333), "+0.3 EV");
        assert_eq!(format_exposure_bias(-1.0), "-1.0 EV");
        assert_eq!(format_exposure_bias(0.0), "0 EV");
        assert_eq!(combine_camera_name("NIKON", "NIKON Z 6"), "NIKON Z 6");
        assert_eq!(combine_camera_name("SONY", "ILCE-7M4"), "SONY ILCE-7M4");
    }

    #[test]
    fn apply_orientation_to_dims_swaps_for_rotated_orientations() {
        assert_eq!(apply_orientation_to_dims(6000, 4000, None), (6000, 4000));
        assert_eq!(apply_orientation_to_dims(6000, 4000, Some(1)), (6000, 4000));
        assert_eq!(apply_orientation_to_dims(6000, 4000, Some(3)), (6000, 4000));
        assert_eq!(apply_orientation_to_dims(6000, 4000, Some(5)), (4000, 6000));
        assert_eq!(apply_orientation_to_dims(6000, 4000, Some(6)), (4000, 6000));
        assert_eq!(apply_orientation_to_dims(6000, 4000, Some(7)), (4000, 6000));
        assert_eq!(apply_orientation_to_dims(6000, 4000, Some(8)), (4000, 6000));
    }
}
