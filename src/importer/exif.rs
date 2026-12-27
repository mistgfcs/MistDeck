use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use chrono::{Local, NaiveDateTime, TimeZone};

use crate::model::ExifInfo;

use super::raw::{extract_exif_from_rawler, path_is_raw};
pub fn extract_exif_metadata(path: &Path) -> (Option<i64>, ExifInfo) {
    let (mut taken_at, mut info) = extract_exif_from_kamadak(path);
    if path_is_raw(path) && (taken_at.is_none() || info.is_empty()) {
        let (r_taken, r_info) = extract_exif_from_rawler(path);
        if taken_at.is_none() {
            taken_at = r_taken;
        }
        if info.camera_model.is_empty() {
            info.camera_model = r_info.camera_model;
        }
        if info.lens_model.is_empty() {
            info.lens_model = r_info.lens_model;
        }
        if info.f_number.is_empty() {
            info.f_number = r_info.f_number;
        }
        if info.exposure_time.is_empty() {
            info.exposure_time = r_info.exposure_time;
        }
        if info.iso.is_empty() {
            info.iso = r_info.iso;
        }
        if info.focal_length.is_empty() {
            info.focal_length = r_info.focal_length;
        }
        if info.exposure_bias.is_empty() {
            info.exposure_bias = r_info.exposure_bias;
        }
    }
    (taken_at, info)
}

fn extract_exif_from_kamadak(path: &Path) -> (Option<i64>, ExifInfo) {
    let Ok(file) = File::open(path) else {
        return (None, ExifInfo::default());
    };
    let mut reader = BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut reader) else {
        return (None, ExifInfo::default());
    };

    let candidate_tags = [
        exif::Tag::DateTimeOriginal,
        exif::Tag::DateTimeDigitized,
        exif::Tag::DateTime,
    ];

    let mut taken_at = None;
    for tag in candidate_tags {
        if let Some(field) = exif.get_field(tag, exif::In::PRIMARY) {
            let raw = field.display_value().to_string();
            if let Some(ts) = parse_exif_datetime(&raw) {
                taken_at = Some(ts);
                break;
            }
        }
    }

    let make = exif
        .get_field(exif::Tag::Make, exif::In::PRIMARY)
        .map(|f| clean_exif_text(&f.display_value().to_string()))
        .unwrap_or_default();
    let model = exif
        .get_field(exif::Tag::Model, exif::In::PRIMARY)
        .map(|f| clean_exif_text(&f.display_value().to_string()))
        .unwrap_or_default();
    let camera_model = combine_camera_name(&make, &model);

    let lens_model = exif
        .get_field(exif::Tag::LensModel, exif::In::PRIMARY)
        .map(|f| clean_exif_text(&f.display_value().to_string()))
        .unwrap_or_default();

    let f_number = exif
        .get_field(exif::Tag::FNumber, exif::In::PRIMARY)
        .and_then(|f| rational_to_f64(&f.value))
        .map(format_f_number)
        .unwrap_or_default();

    let exposure_time = exif
        .get_field(exif::Tag::ExposureTime, exif::In::PRIMARY)
        .and_then(|f| match &f.value {
            exif::Value::Rational(v) => v.first().map(|r| format_exposure_time(r.num, r.denom)),
            _ => None,
        })
        .unwrap_or_default();

    let iso = exif
        .get_field(exif::Tag::PhotographicSensitivity, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .map(|v| format!("ISO {v}"))
        .unwrap_or_default();

    let focal_mm = exif
        .get_field(exif::Tag::FocalLength, exif::In::PRIMARY)
        .and_then(|f| rational_to_f64(&f.value));
    let focal_35mm = exif
        .get_field(exif::Tag::FocalLengthIn35mmFilm, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0));
    let focal_length = format_focal_length(focal_mm, focal_35mm);

    let exposure_bias = exif
        .get_field(exif::Tag::ExposureBiasValue, exif::In::PRIMARY)
        .and_then(|f| match &f.value {
            exif::Value::SRational(v) if !v.is_empty() && v[0].denom != 0 => {
                Some(format_exposure_bias(v[0].num as f64 / v[0].denom as f64))
            }
            _ => None,
        })
        .unwrap_or_default();

    let info = ExifInfo {
        camera_model,
        lens_model,
        f_number,
        exposure_time,
        iso,
        focal_length,
        exposure_bias,
    };

    (taken_at, info)
}

pub(super) fn clean_exif_text(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .trim_end_matches('\0')
        .trim()
        .to_string()
}

pub(super) fn combine_camera_name(make: &str, model: &str) -> String {
    if make.is_empty() {
        return model.to_string();
    }
    if model.is_empty() {
        return make.to_string();
    }
    if model
        .to_ascii_lowercase()
        .starts_with(&make.to_ascii_lowercase())
    {
        model.to_string()
    } else {
        format!("{make} {model}")
    }
}

fn rational_to_f64(value: &exif::Value) -> Option<f64> {
    match value {
        exif::Value::Rational(v) => v.first().and_then(|r| {
            if r.denom == 0 {
                None
            } else {
                Some(r.num as f64 / r.denom as f64)
            }
        }),
        exif::Value::SRational(v) => v.first().and_then(|r| {
            if r.denom == 0 {
                None
            } else {
                Some(r.num as f64 / r.denom as f64)
            }
        }),
        _ => None,
    }
}

fn format_trim_decimal(val: f64, decimals: usize) -> String {
    let s = format!("{val:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

pub(super) fn format_f_number(f: f64) -> String {
    if f <= 0.0 {
        return String::new();
    }
    format!("f/{}", format_trim_decimal(f, 1))
}

pub(super) fn format_exposure_time(num: u32, denom: u32) -> String {
    if num == 0 || denom == 0 {
        return String::new();
    }
    let secs = num as f64 / denom as f64;
    if secs >= 1.0 {
        format!("{}s", format_trim_decimal(secs, 1))
    } else if secs > 0.0 {
        let inv = (denom as f64 / num as f64).round() as u64;
        if inv >= 2 {
            format!("1/{inv}s")
        } else {
            format!("{:.2}s", secs)
        }
    } else {
        String::new()
    }
}

pub(super) fn format_focal_length(mm: Option<f64>, mm_35: Option<u32>) -> String {
    match (mm, mm_35) {
        (Some(m), Some(eq)) if m > 0.0 && eq > 0 && (m - eq as f64).abs() >= 1.0 => {
            format!("{}mm (換算{}mm)", format_trim_decimal(m, 1), eq)
        }
        (Some(m), _) if m > 0.0 => format!("{}mm", format_trim_decimal(m, 1)),
        (None, Some(eq)) if eq > 0 => format!("{eq}mm"),
        _ => String::new(),
    }
}

pub(super) fn format_exposure_bias(ev: f64) -> String {
    if ev.abs() < 0.01 {
        "0 EV".to_string()
    } else if ev > 0.0 {
        format!("+{ev:.1} EV")
    } else {
        format!("{ev:.1} EV")
    }
}

pub(super) fn parse_exif_datetime(raw: &str) -> Option<i64> {
    let s = raw.trim().trim_matches('"');
    let head = s.get(..19)?;
    let naive = NaiveDateTime::parse_from_str(head, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(head, "%Y:%m:%d %H:%M:%S"))
        .ok()?;
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp())
}
