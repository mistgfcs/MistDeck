use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Result;
use image::codecs::jpeg::JpegEncoder;
use image::DynamicImage;
use rawler::RawLoader;
use rawler::decoders::RawDecodeParams;
use rawler::formats::tiff::GenericTiffReader;
use rawler::formats::tiff::reader::TiffReader;
use rawler::imgop::develop::RawDevelop;
use rawler::rawsource::RawSource;
use rawler::tags::TiffCommonTag;

use crate::model::{ExifInfo, is_raw_image_ext};

use super::RAW_PREVIEW_MAX_DIM;
use super::exif::{
    clean_exif_text, combine_camera_name, format_exposure_bias, format_exposure_time,
    format_f_number, format_focal_length, parse_exif_datetime,
};
use super::thumbnail::{resize_for_thumb, thumb_hash_hex};
fn raw_loader() -> &'static RawLoader {
    static LOADER: OnceLock<RawLoader> = OnceLock::new();
    LOADER.get_or_init(RawLoader::new)
}

pub(super) fn path_is_raw(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(is_raw_image_ext)
}

pub fn raw_preview_path_for(norm_path: &str, modified_at: i64, thumb_dir: &Path) -> PathBuf {
    let stem = thumb_hash_hex(norm_path, modified_at);
    thumb_dir.join(format!("{stem}_preview.jpg"))
}

pub(super) fn apply_exif_orientation(img: DynamicImage, orientation: Option<u16>) -> DynamicImage {
    match orientation {
        Some(2) => img.fliph(),
        Some(3) => img.rotate180(),
        Some(4) => img.flipv(),
        Some(5) => img.rotate90().fliph(),
        Some(6) => img.rotate90(),
        Some(7) => img.rotate270().fliph(),
        Some(8) => img.rotate270(),
        _ => img,
    }
}

pub(super) fn apply_orientation_to_dims(w: u32, h: u32, orientation: Option<u16>) -> (u32, u32) {
    if matches!(orientation, Some(5..=8)) {
        (h, w)
    } else {
        (w, h)
    }
}

fn extract_tiff_crop_size(
    rawfile: &RawSource,
    raw_bounds: Option<(u32, u32)>,
) -> Option<(u32, u32)> {
    let tiff = GenericTiffReader::new(&mut rawfile.reader(), 0, 0, None, &[]).ok()?;
    for tag in [0x74C8u16, 0xC620u16] {
        for ifd in tiff.find_ifds_with_tag(tag) {
            if let Some(entry) = ifd.get_entry(tag)
                && entry.count() >= 2
            {
                let cw = entry.force_usize(0) as u32;
                let ch = entry.force_usize(1) as u32;
                if cw > 0
                    && ch > 0
                    && raw_bounds.is_none_or(|(rw, rh)| cw <= rw && ch <= rh)
                {
                    return Some((cw, ch));
                }
            }
        }
    }
    None
}

/// Reads the true RAW sensor dimensions (header-only, no pixel decode) with crop & orientation applied.
/// Prefers Sony `SonyCropSize` (`0x74C8`) / DNG `DefaultCropSize` (`0xC620`) when present,
/// then falls back to `rawler` crop/active/sensor bounds and finally EXIF PixelXDimension/PixelYDimension.
pub fn extract_raw_dimensions(path: &Path) -> Option<(u32, u32)> {
    let rawler_dims = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let rawfile = RawSource::new(path).ok()?;
        let decoder = raw_loader().get_decoder(&rawfile).ok()?;
        let params = RawDecodeParams::default();
        let orientation = decoder
            .raw_metadata(&rawfile, &params)
            .ok()
            .and_then(|m| m.exif.orientation)
            .or_else(|| {
                let tiff = GenericTiffReader::new(&mut rawfile.reader(), 0, 0, None, &[]).ok()?;
                tiff.find_ifds_with_tag(TiffCommonTag::Orientation)
                    .into_iter()
                    .find_map(|ifd| {
                        ifd.get_entry(TiffCommonTag::Orientation)
                            .map(|e| e.force_u32(0) as u16)
                    })
            });
        let raw_dims = decoder.raw_image(&rawfile, &params, true).ok().and_then(|raw_img| {
            let (w, h) = if let Some(crop) = raw_img.crop_area
                && crop.d.w > 0
                && crop.d.h > 0
            {
                (crop.d.w as u32, crop.d.h as u32)
            } else if let Some(active) = raw_img.active_area
                && active.d.w > 0
                && active.d.h > 0
            {
                (active.d.w as u32, active.d.h as u32)
            } else {
                (raw_img.width as u32, raw_img.height as u32)
            };
            (w > 0 && h > 0).then_some((w, h))
        });
        let (w, h) = extract_tiff_crop_size(&rawfile, raw_dims).or(raw_dims)?;
        Some(apply_orientation_to_dims(w, h, orientation))
    }))
    .ok()
    .flatten();

    if rawler_dims.is_some() {
        return rawler_dims;
    }

    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    let w = exif
        .get_field(exif::Tag::PixelXDimension, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))?;
    let h = exif
        .get_field(exif::Tag::PixelYDimension, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))?;
    let orientation = exif
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .map(|v| v as u16);
    if w > 0 && h > 0 {
        Some(apply_orientation_to_dims(w, h, orientation))
    } else {
        None
    }
}

pub(super) fn decode_raw_image(path: &Path) -> Result<DynamicImage> {
    let rawfile = RawSource::new(path)
        .map_err(|err| anyhow::anyhow!("failed to open RAW {}: {err}", path.display()))?;
    let decoder = raw_loader()
        .get_decoder(&rawfile)
        .map_err(|err| anyhow::anyhow!("no RAW decoder for {}: {err}", path.display()))?;
    let params = RawDecodeParams::default();
    let orientation = decoder
        .raw_metadata(&rawfile, &params)
        .ok()
        .and_then(|m| m.exif.orientation);

    if let Ok(Some(img)) = decoder.full_image(&rawfile, &params) {
        return Ok(apply_exif_orientation(img, orientation));
    }
    if let Ok(Some(img)) = decoder.preview_image(&rawfile, &params) {
        return Ok(apply_exif_orientation(img, orientation));
    }
    if let Ok(raw_img) = decoder.raw_image(&rawfile, &params, false)
        && let Ok(intermediate) = RawDevelop::default().develop_intermediate(&raw_img)
        && let Some(img) = intermediate.to_dynamic_image()
    {
        return Ok(apply_exif_orientation(img, orientation));
    }
    if let Ok(Some(img)) = decoder.thumbnail_image(&rawfile, &params) {
        return Ok(apply_exif_orientation(img, orientation));
    }

    anyhow::bail!("failed to extract image from RAW: {}", path.display())
}

pub(super) fn save_raw_preview_jpeg(
    img: &DynamicImage,
    norm_path: &str,
    modified_at: i64,
    thumb_dir: &Path,
) -> Result<PathBuf> {
    fs::create_dir_all(thumb_dir)?;
    let preview_path = raw_preview_path_for(norm_path, modified_at, thumb_dir);
    if preview_path.exists() {
        return Ok(preview_path);
    }
    let resized = resize_for_thumb(img, RAW_PREVIEW_MAX_DIM);
    let rgb = resized.to_rgb8();
    let mut out = File::create(&preview_path)?;
    let mut encoder = JpegEncoder::new_with_quality(&mut out, 90);
    encoder.encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(preview_path)
}

pub(super) fn extract_exif_from_rawler(path: &Path) -> (Option<i64>, ExifInfo) {
    let Ok(rawfile) = RawSource::new(path) else {
        return (None, ExifInfo::default());
    };
    let Ok(decoder) = raw_loader().get_decoder(&rawfile) else {
        return (None, ExifInfo::default());
    };
    let params = RawDecodeParams::default();
    let Ok(meta) = decoder.raw_metadata(&rawfile, &params) else {
        return (None, ExifInfo::default());
    };
    let ex = &meta.exif;

    let taken_at = ex
        .date_time_original
        .as_deref()
        .or(ex.create_date.as_deref())
        .or(ex.modify_date.as_deref())
        .and_then(parse_exif_datetime);

    let camera_model = combine_camera_name(&clean_exif_text(&meta.make), &clean_exif_text(&meta.model));
    let lens_model = ex
        .lens_model
        .as_deref()
        .map(clean_exif_text)
        .unwrap_or_default();
    let f_number = ex
        .fnumber
        .filter(|r| r.d != 0)
        .map(|r| format_f_number(r.n as f64 / r.d as f64))
        .unwrap_or_default();
    let exposure_time = ex
        .exposure_time
        .filter(|r| r.n != 0 && r.d != 0)
        .map(|r| format_exposure_time(r.n, r.d))
        .unwrap_or_default();
    let iso = ex
        .iso_speed_ratings
        .map(u32::from)
        .or(ex.iso_speed)
        .or(ex.recommended_exposure_index)
        .map(|v| format!("ISO {v}"))
        .unwrap_or_default();
    let focal_mm = ex
        .focal_length
        .filter(|r| r.d != 0)
        .map(|r| r.n as f64 / r.d as f64);
    let focal_length = format_focal_length(focal_mm, None);
    let exposure_bias = ex
        .exposure_bias
        .filter(|r| r.d != 0)
        .map(|r| format_exposure_bias(r.n as f64 / r.d as f64))
        .unwrap_or_default();

    (
        taken_at,
        ExifInfo {
            camera_model,
            lens_model,
            f_number,
            exposure_time,
            iso,
            focal_length,
            exposure_bias,
        },
    )
}
