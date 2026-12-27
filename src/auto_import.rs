use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use chrono::{Local, TimeZone};
use directories::UserDirs;
use walkdir::WalkDir;

use crate::db::Database;
use crate::importer::{extract_exif_metadata, normalize_path};
use crate::model::is_supported_image_ext;

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const MIN_FILE_AGE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub enum AutoImportEvent {
    WatchNewFiles {
        paths: Vec<PathBuf>,
        target_folder_id: Option<i64>,
        folder_label: String,
    },
    CameraMoved {
        paths: Vec<PathBuf>,
        target_folder_id: Option<i64>,
        drive_label: String,
        errors: usize,
    },
}

pub fn default_camera_dest_dir() -> String {
    UserDirs::new()
        .and_then(|u| u.picture_dir().map(|p| p.join("MistDeck")))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn is_file_settled(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return true;
    };
    match SystemTime::now().duration_since(modified) {
        Ok(elapsed) => elapsed >= MIN_FILE_AGE,
        Err(_) => false,
    }
}

fn has_supported_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(is_supported_image_ext)
}

fn unique_dest_path(dst_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dst_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let src_path = Path::new(file_name);
    let stem = src_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());
    let ext = src_path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    for i in 1..10_000 {
        let alt = dst_dir.join(format!("{stem}_{i}{ext}"));
        if !alt.exists() {
            return alt;
        }
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    dst_dir.join(format!("{stem}_{ts}{ext}"))
}

/// Safely moves `src` into `dst_dir` by copying to a temporary `.mistpart` file,
/// verifying byte count, atomically renaming to the final unique filename, and
/// only then removing `src` (logging a warning if `src` is write-protected).
pub fn safe_move_file(src: &Path, dst_dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dst_dir)
        .with_context(|| format!("failed to create destination dir: {}", dst_dir.display()))?;
    let src_len = fs::metadata(src)
        .with_context(|| format!("failed to stat source file: {}", src.display()))?
        .len();
    let file_name = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "image.bin".to_string());
    let final_path = unique_dest_path(dst_dir, &file_name);
    let tmp_path = dst_dir.join(format!(
        ".{}.mistpart",
        final_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "tmp".to_string())
    ));

    let copied = fs::copy(src, &tmp_path).with_context(|| {
        format!(
            "failed to copy {} -> {}",
            src.display(),
            tmp_path.display()
        )
    })?;
    if copied != src_len {
        let _ = fs::remove_file(&tmp_path);
        anyhow::bail!(
            "byte length mismatch copying {}: expected {src_len}, got {copied}",
            src.display()
        );
    }
    if let Err(err) = fs::rename(&tmp_path, &final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!(
                "failed to finalize {} -> {}",
                tmp_path.display(),
                final_path.display()
            )
        });
    }
    if let Err(err) = fs::remove_file(src) {
        log::warn!(
            "copied {} to {} but failed to remove source (write-protected?): {err}",
            src.display(),
            final_path.display()
        );
    }
    Ok(final_path)
}

fn date_subfolder_for(path: &Path) -> String {
    let (taken_at, _) = extract_exif_metadata(path);
    let ts = taken_at.unwrap_or_else(|| {
        fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|st| st.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    });
    if ts > 0
        && let Some(dt) = Local.timestamp_opt(ts, 0).single()
    {
        return dt.format("%Y-%m-%d").to_string();
    }
    "unknown".to_string()
}

/// Walks a camera `DCIM` directory, safely moves settled supported images into `dest_dir`,
/// and returns `(moved_paths, error_count)`.
pub fn scan_dcim_and_move(
    dcim_dir: &Path,
    dest_dir: &Path,
    organize_by_date: bool,
) -> (Vec<PathBuf>, usize) {
    let mut moved = Vec::new();
    let mut errors = 0usize;
    if !dcim_dir.is_dir() {
        return (moved, errors);
    }

    for entry in WalkDir::new(dcim_dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if !p.is_file() || !has_supported_ext(p) {
            continue;
        }
        if !is_file_settled(p) {
            continue;
        }
        let target_dir = if organize_by_date {
            dest_dir.join(date_subfolder_for(p))
        } else {
            dest_dir.to_path_buf()
        };
        match safe_move_file(p, &target_dir) {
            Ok(dst) => moved.push(normalize_path(&dst)),
            Err(err) => {
                log::warn!("camera move failed for {}: {err:#}", p.display());
                errors += 1;
            }
        }
    }
    (moved, errors)
}

#[cfg(windows)]
fn detect_camera_drives() -> Vec<(String, PathBuf)> {
    const DRIVE_REMOVABLE: u32 = 2;
    unsafe extern "system" {
        fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
    }

    let mut out = Vec::new();
    for letter in b'D'..=b'Z' {
        let root_str = format!("{}:\\", letter as char);
        let wide: Vec<u16> = root_str.encode_utf16().chain(std::iter::once(0)).collect();
        let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if dtype == DRIVE_REMOVABLE {
            let dcim = PathBuf::from(&root_str).join("DCIM");
            if dcim.is_dir() {
                out.push((format!("{}:", letter as char), dcim));
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn detect_camera_drives() -> Vec<(String, PathBuf)> {
    Vec::new()
}

pub fn spawn_auto_import_monitor(db_path: PathBuf) -> (Sender<()>, Receiver<AutoImportEvent>) {
    let (wake_tx, wake_rx) = mpsc::channel::<()>();
    let (evt_tx, evt_rx) = mpsc::channel::<AutoImportEvent>();

    thread::spawn(move || {
        let mut queued_keys: HashSet<String> = HashSet::new();
        while let Ok(()) | Err(RecvTimeoutError::Timeout) = wake_rx.recv_timeout(POLL_INTERVAL) {

            let Ok(db) = Database::open(&db_path) else {
                continue;
            };
            let known_keys = db.list_known_image_path_keys().unwrap_or_default();
            // Prune queued keys once they have been persisted in SQLite.
            queued_keys.retain(|k| !known_keys.contains(k));

            // 1. Watch folders
            if let Ok(watches) = db.list_watch_folders() {
                for wf in watches {
                    if !wf.enabled {
                        continue;
                    }
                    let root = Path::new(&wf.path);
                    if !root.is_dir() {
                        continue;
                    }
                    let mut new_paths = Vec::new();
                    for entry in WalkDir::new(root)
                        .follow_links(false)
                        .into_iter()
                        .filter_map(|e| e.ok())
                    {
                        let p = entry.path();
                        if !p.is_file() || !has_supported_ext(p) || !is_file_settled(p) {
                            continue;
                        }
                        let norm = normalize_path(p);
                        let key = norm.to_string_lossy().to_lowercase();
                        if !known_keys.contains(&key) && queued_keys.insert(key) {
                            new_paths.push(norm);
                        }
                    }
                    if !new_paths.is_empty() {
                        let folder_label = root
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| wf.path.clone());
                        if evt_tx
                            .send(AutoImportEvent::WatchNewFiles {
                                paths: new_paths,
                                target_folder_id: wf.target_folder_id,
                                folder_label,
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                }
            }

            // 2. Camera DCIM auto-move & import
            let cam = db.load_camera_sync_settings();
            if cam.enabled && !cam.dest_dir.trim().is_empty() {
                let dest = PathBuf::from(cam.dest_dir.trim());
                for (drive_label, dcim_dir) in detect_camera_drives() {
                    let (moved, errors) = scan_dcim_and_move(&dcim_dir, &dest, cam.organize_by_date);
                    if !moved.is_empty() || errors > 0 {
                        for p in &moved {
                            queued_keys.insert(p.to_string_lossy().to_lowercase());
                        }
                        if evt_tx
                            .send(AutoImportEvent::CameraMoved {
                                paths: moved,
                                target_folder_id: cam.target_folder_id,
                                drive_label,
                                errors,
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                }
            }
        }
    });

    (wake_tx, evt_rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_move_file_copies_dedupes_and_removes_source() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("src");
        let dst_dir = dir.path().join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();

        let src1 = src_dir.join("photo.jpg");
        fs::write(&src1, b"first-payload").unwrap();
        let out1 = safe_move_file(&src1, &dst_dir).unwrap();
        assert!(!src1.exists());
        assert_eq!(fs::read(&out1).unwrap(), b"first-payload");
        assert_eq!(out1.file_name().unwrap(), "photo.jpg");

        let src2 = src_dir.join("photo.jpg");
        fs::write(&src2, b"second-payload").unwrap();
        let out2 = safe_move_file(&src2, &dst_dir).unwrap();
        assert!(!src2.exists());
        assert_eq!(fs::read(&out2).unwrap(), b"second-payload");
        assert_eq!(out2.file_name().unwrap(), "photo_1.jpg");
    }

    #[test]
    fn scan_dcim_and_move_handles_date_subfolders_and_ignores_non_images() {
        let dir = tempfile::tempdir().unwrap();
        let dcim = dir.path().join("DCIM").join("100MSDCF");
        let dest = dir.path().join("Pictures");
        fs::create_dir_all(&dcim).unwrap();

        let img_path = dcim.join("DSC00001.jpg");
        let txt_path = dcim.join("readme.txt");
        fs::write(&img_path, b"fake-jpeg-bytes").unwrap();
        fs::write(&txt_path, b"ignore-me").unwrap();

        // Backdate file mtime so `is_file_settled` returns true.
        let old = SystemTime::now() - Duration::from_secs(10);
        let f = fs::File::options().write(true).open(&img_path).unwrap();
        f.set_modified(old).unwrap();
        drop(f);

        let (moved, errors) = scan_dcim_and_move(&dcim, &dest, true);
        assert_eq!(errors, 0);
        assert_eq!(moved.len(), 1);
        assert!(!img_path.exists());
        assert!(txt_path.exists());
        assert!(moved[0].starts_with(normalize_path(&dest)));
        assert!(moved[0].exists());
    }
}
