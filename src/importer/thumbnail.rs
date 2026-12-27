use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader};

use crate::model::{ColorSwatch, color_distance_sq};

use super::raw::{decode_raw_image, path_is_raw};
type ColorBucketKey = (u8, u8, u8);
type ColorBucketSum = (u64, u64, u64, u64);

pub fn extract_dominant_colors(img: &DynamicImage, count: usize) -> Vec<ColorSwatch> {
    if count == 0 {
        return Vec::new();
    }
    let small = if img.width() > 64 || img.height() > 64 {
        img.resize(64, 64, FilterType::Triangle).to_rgba8()
    } else {
        img.to_rgba8()
    };
    let mut buckets: HashMap<ColorBucketKey, ColorBucketSum> = HashMap::new();

    for px in small.pixels() {
        if px[3] < 128 {
            continue;
        }
        let key = (px[0] >> 3, px[1] >> 3, px[2] >> 3);
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += px[0] as u64;
        entry.2 += px[1] as u64;
        entry.3 += px[2] as u64;
    }

    let mut ranked: Vec<(u64, (u8, u8, u8))> = buckets
        .into_values()
        .map(|(n, rs, gs, bs)| {
            (
                n,
                (
                    (rs / n).min(255) as u8,
                    (gs / n).min(255) as u8,
                    (bs / n).min(255) as u8,
                ),
            )
        })
        .collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.0));

    let min_dist_sq = 85.0 * 85.0;
    let mut chosen: Vec<ColorSwatch> = Vec::with_capacity(count);

    for &(_, rgb) in &ranked {
        if chosen.len() >= count {
            break;
        }
        let distinct = chosen
            .iter()
            .all(|c| color_distance_sq(c.rgb(), rgb) >= min_dist_sq);
        if distinct {
            chosen.push(ColorSwatch::from_rgb(rgb.0, rgb.1, rgb.2));
        }
    }

    if chosen.is_empty() && let Some(&(_, rgb)) = ranked.first() {
        chosen.push(ColorSwatch::from_rgb(rgb.0, rgb.1, rgb.2));
    }

    chosen
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub(super) fn thumb_hash_hex(norm_path: &str, modified_at: i64) -> String {
    let key_str = format!("{norm_path}|{modified_at}");
    format!("{:016x}", fnv1a_64(key_str.as_bytes()))
}

pub fn find_existing_thumbnail(norm_path: &str, modified_at: i64, thumb_dir: &Path) -> Option<PathBuf> {
    let stem = thumb_hash_hex(norm_path, modified_at);
    let jpg = thumb_dir.join(format!("{stem}.jpg"));
    if jpg.exists() {
        return Some(jpg);
    }
    let png = thumb_dir.join(format!("{stem}.png"));
    if png.exists() {
        return Some(png);
    }
    None
}

fn has_transparency(img: &DynamicImage) -> bool {
    if !img.color().has_alpha() {
        return false;
    }
    let rgba = img.to_rgba8();
    rgba.pixels().any(|p| p[3] < 250)
}

pub(super) fn save_thumbnail_from_resized(
    thumb: &DynamicImage,
    norm_path: &str,
    modified_at: i64,
    thumb_dir: &Path,
) -> Result<PathBuf> {
    fs::create_dir_all(thumb_dir)?;
    let stem = thumb_hash_hex(norm_path, modified_at);
    let transparent = has_transparency(thumb);
    let ext = if transparent { "png" } else { "jpg" };
    let thumb_path = thumb_dir.join(format!("{stem}.{ext}"));

    if thumb_path.exists() {
        return Ok(thumb_path);
    }

    if transparent {
        thumb.save_with_format(&thumb_path, ImageFormat::Png)?;
    } else {
        let rgb = thumb.to_rgb8();
        let mut out = File::create(&thumb_path)?;
        let mut encoder = JpegEncoder::new_with_quality(&mut out, 85);
        encoder.encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )?;
    }

    Ok(thumb_path)
}

pub(super) fn decode_image_fast(path: &Path) -> Result<DynamicImage> {
    if path_is_raw(path) {
        return decode_raw_image(path);
    }
    let reader = ImageReader::open(path)
        .with_context(|| format!("failed to open image: {}", path.display()))?
        .with_guessed_format()
        .with_context(|| format!("failed to guess image format: {}", path.display()))?;
    reader
        .decode()
        .with_context(|| format!("failed to decode image: {}", path.display()))
}

pub(super) fn resize_for_thumb(img: &DynamicImage, max_dim: u32) -> DynamicImage {
    if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        img.clone()
    }
}
