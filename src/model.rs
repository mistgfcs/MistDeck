use std::collections::BTreeMap;

use chrono::{Datelike, Local, NaiveDate, TimeZone};

use crate::i18n::Language;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorSwatch {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub hex: String,
}

impl ColorSwatch {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
            hex: format!("#{r:02X}{g:02X}{b:02X}"),
        }
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        (self.r, self.g, self.b)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExifInfo {
    pub camera_model: String,
    pub lens_model: String,
    pub f_number: String,
    pub exposure_time: String,
    pub iso: String,
    pub focal_length: String,
    pub exposure_bias: String,
}

impl ExifInfo {
    pub fn is_empty(&self) -> bool {
        self.camera_model.is_empty()
            && self.lens_model.is_empty()
            && self.f_number.is_empty()
            && self.exposure_time.is_empty()
            && self.iso.is_empty()
            && self.focal_length.is_empty()
            && self.exposure_bias.is_empty()
    }

    pub fn shooting_chips(&self) -> Vec<&str> {
        [
            self.f_number.as_str(),
            self.exposure_time.as_str(),
            self.iso.as_str(),
            self.focal_length.as_str(),
            self.exposure_bias.as_str(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect()
    }

    pub fn summary_line(&self) -> String {
        let mut parts: Vec<&str> = self.shooting_chips();
        if !self.camera_model.is_empty() {
            parts.push(&self.camera_model);
        }
        parts.join("  ·  ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageRecord {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub title: String,
    pub ext: String,
    pub file_size: u64,
    pub width: u32,
    pub height: u32,
    pub taken_at: Option<i64>,
    pub created_at: i64,
    pub modified_at: i64,
    pub imported_at: i64,
    pub rating: u8,
    pub annotation: String,
    pub source_url: String,
    pub thumb_path: Option<String>,
    pub is_missing: bool,
    pub exif: ExifInfo,
    pub colors: Vec<ColorSwatch>,
    pub folder_ids: Vec<i64>,
    pub tag_ids: Vec<i64>,
}

impl ImageRecord {
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.file_name
        } else {
            &self.title
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub sort_order: i64,
    pub image_count: usize,
    pub total_image_count: usize,
}

impl Folder {
    pub fn format_count(&self, has_children: bool) -> String {
        if has_children {
            format!("{}({})", self.image_count, self.total_image_count)
        } else {
            self.image_count.to_string()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
    pub group_id: Option<i64>,
    pub image_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagGroup {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub tag_count: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TagGroupFilter {
    #[default]
    All,
    Ungrouped,
    Group(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchFolder {
    pub id: i64,
    pub path: String,
    pub target_folder_id: Option<i64>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraSyncSettings {
    pub enabled: bool,
    pub dest_dir: String,
    pub target_folder_id: Option<i64>,
    pub organize_by_date: bool,
}

impl Default for CameraSyncSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            dest_dir: String::new(),
            target_folder_id: None,
            organize_by_date: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskFolderEntry {
    pub dir_path: String,
    pub display_name: String,
    pub image_count: usize,
    pub missing_count: usize,
    pub total_size: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ManageViewTab {
    #[default]
    DiskFolders,
    Groups,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LibraryStats {
    pub total: usize,
    pub uncategorized: usize,
    pub untagged: usize,
    pub favorites: usize,
    pub missing: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewMode {
    DateGrouped,
    Grid,
}

impl ViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ViewMode::DateGrouped => "date_grouped",
            ViewMode::Grid => "grid",
        }
    }

    pub fn from_str_key(s: &str) -> Option<Self> {
        match s {
            "date_grouped" => Some(ViewMode::DateGrouped),
            "grid" => Some(ViewMode::Grid),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateField {
    Effective,
    Imported,
    Modified,
}

impl DateField {
    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (DateField::Effective, Language::Ja) => "撮影/作成日",
            (DateField::Effective, Language::En) => "Taken / Created",
            (DateField::Imported, Language::Ja) => "取込日",
            (DateField::Imported, Language::En) => "Imported",
            (DateField::Modified, Language::Ja) => "更新日",
            (DateField::Modified, Language::En) => "Modified",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DateField::Effective => "effective",
            DateField::Imported => "imported",
            DateField::Modified => "modified",
        }
    }

    pub fn from_str_key(s: &str) -> Option<Self> {
        match s {
            "effective" => Some(DateField::Effective),
            "imported" => Some(DateField::Imported),
            "modified" => Some(DateField::Modified),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateGranularity {
    Day,
    Month,
    Year,
}

impl DateGranularity {
    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (DateGranularity::Day, Language::Ja) => "日",
            (DateGranularity::Day, Language::En) => "Day",
            (DateGranularity::Month, Language::Ja) => "月",
            (DateGranularity::Month, Language::En) => "Month",
            (DateGranularity::Year, Language::Ja) => "年",
            (DateGranularity::Year, Language::En) => "Year",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DateGranularity::Day => "day",
            DateGranularity::Month => "month",
            DateGranularity::Year => "year",
        }
    }

    pub fn from_str_key(s: &str) -> Option<Self> {
        match s {
            "day" => Some(DateGranularity::Day),
            "month" => Some(DateGranularity::Month),
            "year" => Some(DateGranularity::Year),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortBy {
    DateDesc,
    DateAsc,
    NameAsc,
    NameDesc,
    SizeDesc,
    RatingDesc,
    ImportedDesc,
}

impl SortBy {
    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (SortBy::DateDesc, Language::Ja) => "日付 新しい順",
            (SortBy::DateDesc, Language::En) => "Date (Newest)",
            (SortBy::DateAsc, Language::Ja) => "日付 古い順",
            (SortBy::DateAsc, Language::En) => "Date (Oldest)",
            (SortBy::NameAsc, Language::Ja) => "名前 A→Z",
            (SortBy::NameAsc, Language::En) => "Name (A→Z)",
            (SortBy::NameDesc, Language::Ja) => "名前 Z→A",
            (SortBy::NameDesc, Language::En) => "Name (Z→A)",
            (SortBy::SizeDesc, Language::Ja) => "サイズ 大きい順",
            (SortBy::SizeDesc, Language::En) => "Size (Largest)",
            (SortBy::RatingDesc, Language::Ja) => "評価 高い順",
            (SortBy::RatingDesc, Language::En) => "Rating (Highest)",
            (SortBy::ImportedDesc, Language::Ja) => "取込 新しい順",
            (SortBy::ImportedDesc, Language::En) => "Imported (Newest)",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SortBy::DateDesc => "date_desc",
            SortBy::DateAsc => "date_asc",
            SortBy::NameAsc => "name_asc",
            SortBy::NameDesc => "name_desc",
            SortBy::SizeDesc => "size_desc",
            SortBy::RatingDesc => "rating_desc",
            SortBy::ImportedDesc => "imported_desc",
        }
    }

    pub fn from_str_key(s: &str) -> Option<Self> {
        match s {
            "date_desc" => Some(SortBy::DateDesc),
            "date_asc" => Some(SortBy::DateAsc),
            "name_asc" => Some(SortBy::NameAsc),
            "name_desc" => Some(SortBy::NameDesc),
            "size_desc" => Some(SortBy::SizeDesc),
            "rating_desc" => Some(SortBy::RatingDesc),
            "imported_desc" => Some(SortBy::ImportedDesc),
            _ => None,
        }
    }

    pub fn is_date_descending(self) -> bool {
        !matches!(self, SortBy::DateAsc)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplaySettings {
    pub view_mode: ViewMode,
    pub sort: SortBy,
    pub date_field: DateField,
    pub date_granularity: DateGranularity,
    pub tile_size: f32,
    pub sidebar_width: f32,
    pub show_inspector: bool,
    pub hide_subgroups: bool,
    pub language: Language,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            view_mode: ViewMode::DateGrouped,
            sort: SortBy::DateDesc,
            date_field: DateField::Effective,
            date_granularity: DateGranularity::Day,
            tile_size: 180.0,
            sidebar_width: 236.0,
            show_inspector: true,
            hide_subgroups: false,
            language: Language::Ja,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SavedWindowMode {
    #[default]
    Windowed,
    Maximized,
    Fullscreen,
}

impl SavedWindowMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SavedWindowMode::Windowed => "windowed",
            SavedWindowMode::Maximized => "maximized",
            SavedWindowMode::Fullscreen => "fullscreen",
        }
    }

    pub fn from_str_key(s: &str) -> Option<Self> {
        match s {
            "windowed" => Some(SavedWindowMode::Windowed),
            "maximized" => Some(SavedWindowMode::Maximized),
            "fullscreen" => Some(SavedWindowMode::Fullscreen),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub mode: SavedWindowMode,
    pub display_uuid: Option<String>,
}

impl WindowGeometry {
    pub fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 320.0
            && self.height >= 240.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmartFilter {
    All,
    Uncategorized,
    Untagged,
    Favorites,
    Missing,
    Folder(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DateFilterOp {
    #[default]
    OnOrAfter,
    OnOrBefore,
    Exact,
    Between,
}

impl DateFilterOp {
    pub const ALL: [DateFilterOp; 4] = [
        DateFilterOp::OnOrAfter,
        DateFilterOp::OnOrBefore,
        DateFilterOp::Exact,
        DateFilterOp::Between,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        let s = lang.s();
        match self {
            DateFilterOp::OnOrAfter => s.df_op_after,
            DateFilterOp::OnOrBefore => s.df_op_before,
            DateFilterOp::Exact => s.df_op_exact,
            DateFilterOp::Between => s.df_op_between,
        }
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let m = month.clamp(1, 12);
    let next_year = if m == 12 { year + 1 } else { year };
    let next_month = if m == 12 { 1 } else { m + 1 };
    let first_of_next = NaiveDate::from_ymd_opt(next_year, next_month, 1);
    let first_of_cur = NaiveDate::from_ymd_opt(year, m, 1);
    match (first_of_cur, first_of_next) {
        (Some(c), Some(n)) => (n - c).num_days().max(28) as u32,
        _ => 31,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PartialDate {
    pub year: i32,
    pub month: Option<u32>,
    pub day: Option<u32>,
}

impl PartialDate {
    pub fn clamped(self) -> Self {
        let year = self.year.clamp(1900, 2100);
        let month = self.month.map(|m| m.clamp(1, 12));
        let day = month.and_then(|m| self.day.map(|d| d.clamp(1, days_in_month(year, m))));
        Self { year, month, day }
    }

    pub fn min_date(self) -> NaiveDate {
        let c = self.clamped();
        let m = c.month.unwrap_or(1);
        let d = c.day.unwrap_or(1);
        NaiveDate::from_ymd_opt(c.year, m, d).unwrap_or(NaiveDate::MIN)
    }

    pub fn max_date(self) -> NaiveDate {
        let c = self.clamped();
        let m = c.month.unwrap_or(12);
        let d = c.day.unwrap_or_else(|| days_in_month(c.year, m));
        NaiveDate::from_ymd_opt(c.year, m, d).unwrap_or(NaiveDate::MAX)
    }

    pub fn format_short(self) -> String {
        let c = self.clamped();
        match (c.month, c.day) {
            (Some(m), Some(d)) => format!("{:04}-{:02}-{:02}", c.year, m, d),
            (Some(m), None) => format!("{:04}-{:02}", c.year, m),
            (None, _) => format!("{:04}", c.year),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateFilter {
    pub op: DateFilterOp,
    pub start: PartialDate,
    pub end: Option<PartialDate>,
}

impl DateFilter {
    pub fn date_bounds(self) -> (Option<NaiveDate>, Option<NaiveDate>) {
        match self.op {
            DateFilterOp::OnOrAfter => (Some(self.start.min_date()), None),
            DateFilterOp::OnOrBefore => (None, Some(self.start.max_date())),
            DateFilterOp::Exact => (Some(self.start.min_date()), Some(self.start.max_date())),
            DateFilterOp::Between => {
                let end = self.end.unwrap_or(self.start);
                let lo = self.start.min_date().min(end.min_date());
                let hi = self.start.max_date().max(end.max_date());
                (Some(lo), Some(hi))
            }
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn matches_local_date(self, date: NaiveDate) -> bool {
        let (min_d, max_d) = self.date_bounds();
        if let Some(lo) = min_d
            && date < lo
        {
            return false;
        }
        if let Some(hi) = max_d
            && date > hi
        {
            return false;
        }
        true
    }

    pub fn label(self, lang: Language) -> String {
        let start = self.start.format_short();
        match (self.op, lang) {
            (DateFilterOp::OnOrAfter, Language::Ja) => format!("{start} 以降"),
            (DateFilterOp::OnOrAfter, Language::En) => format!("≥ {start}"),
            (DateFilterOp::OnOrBefore, Language::Ja) => format!("{start} 以前"),
            (DateFilterOp::OnOrBefore, Language::En) => format!("≤ {start}"),
            (DateFilterOp::Exact, _) => start,
            (DateFilterOp::Between, Language::Ja) => {
                let end = self.end.unwrap_or(self.start).format_short();
                format!("{start} 〜 {end}")
            }
            (DateFilterOp::Between, Language::En) => {
                let end = self.end.unwrap_or(self.start).format_short();
                format!("{start} – {end}")
            }
        }
    }
}

pub fn timestamp_to_local_date(ts: i64) -> Option<NaiveDate> {
    if ts <= 0 {
        return None;
    }
    Local.timestamp_opt(ts, 0).single().map(|dt| dt.date_naive())
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilterState {
    pub smart: SmartFilter,
    pub tag_ids: Vec<i64>,
    pub search: String,
    pub min_rating: u8,
    pub ext_filter: Option<String>,
    pub color_filter: Option<(u8, u8, u8)>,
    pub color_tolerance: f32,
    pub date_filter: Option<DateFilter>,
    pub sort: SortBy,
    pub date_field: DateField,
    pub hide_subgroups: bool,
}

impl Default for FilterState {
    fn default() -> Self {
        Self {
            smart: SmartFilter::All,
            tag_ids: Vec::new(),
            search: String::new(),
            min_rating: 0,
            ext_filter: None,
            color_filter: None,
            color_tolerance: 135.0,
            date_filter: None,
            sort: SortBy::DateDesc,
            date_field: DateField::Effective,
            hide_subgroups: false,
        }
    }
}

impl FilterState {
    pub fn has_active_refinement(&self) -> bool {
        !self.tag_ids.is_empty()
            || !self.search.trim().is_empty()
            || self.min_rating > 0
            || self.ext_filter.is_some()
            || self.color_filter.is_some()
            || self.date_filter.is_some()
    }

    pub fn clear_refinements(&mut self) {
        self.tag_ids.clear();
        self.search.clear();
        self.min_rating = 0;
        self.ext_filter = None;
        self.color_filter = None;
        self.date_filter = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateGroup {
    pub key: String,
    pub label: String,
    pub image_indices: Vec<usize>,
}

pub fn effective_timestamp(img: &ImageRecord, field: DateField) -> i64 {
    match field {
        DateField::Effective => img
            .taken_at
            .unwrap_or_else(|| img.created_at.min(img.modified_at)),
        DateField::Imported => img.imported_at,
        DateField::Modified => img.modified_at,
    }
}

pub fn format_date_key_and_label(
    ts: i64,
    granularity: DateGranularity,
    lang: Language,
) -> (String, String) {
    let Some(dt) = Local.timestamp_opt(ts, 0).single() else {
        let label = match lang {
            Language::Ja => "日付不明",
            Language::En => "Unknown Date",
        };
        return ("unknown".to_string(), label.to_string());
    };
    let year = dt.year();
    let month = dt.month();
    let day = dt.day();
    match (granularity, lang) {
        (DateGranularity::Day, Language::Ja) => {
            const WEEKDAYS: [&str; 7] = ["日", "月", "火", "水", "木", "金", "土"];
            let wd = WEEKDAYS[dt.weekday().num_days_from_sunday() as usize];
            (
                format!("{year:04}-{month:02}-{day:02}"),
                format!("{year:04}年{month:02}月{day:02}日 ({wd})"),
            )
        }
        (DateGranularity::Day, Language::En) => (
            format!("{year:04}-{month:02}-{day:02}"),
            dt.format("%b %d, %Y (%a)").to_string(),
        ),
        (DateGranularity::Month, Language::Ja) => (
            format!("{year:04}-{month:02}"),
            format!("{year:04}年{month:02}月"),
        ),
        (DateGranularity::Month, Language::En) => (
            format!("{year:04}-{month:02}"),
            dt.format("%b %Y").to_string(),
        ),
        (DateGranularity::Year, Language::Ja) => (format!("{year:04}"), format!("{year:04}年")),
        (DateGranularity::Year, Language::En) => (format!("{year:04}"), format!("{year:04}")),
    }
}

pub fn group_images_by_date(
    images: &[ImageRecord],
    field: DateField,
    granularity: DateGranularity,
    descending: bool,
    lang: Language,
) -> Vec<DateGroup> {
    let mut buckets: BTreeMap<String, (String, Vec<usize>)> = BTreeMap::new();
    for (idx, img) in images.iter().enumerate() {
        let ts = effective_timestamp(img, field);
        let (key, label) = format_date_key_and_label(ts, granularity, lang);
        buckets
            .entry(key)
            .or_insert_with(|| (label, Vec::new()))
            .1
            .push(idx);
    }

    let mut groups: Vec<DateGroup> = buckets
        .into_iter()
        .map(|(key, (label, image_indices))| DateGroup {
            key,
            label,
            image_indices,
        })
        .collect();

    if descending {
        groups.reverse();
    }
    groups
}

pub fn is_standard_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "ico" | "tga" | "qoi"
    )
}

pub fn is_raw_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "ari"
            | "arw"
            | "cr2"
            | "cr3"
            | "crm"
            | "crw"
            | "dcr"
            | "dcs"
            | "dng"
            | "erf"
            | "iiq"
            | "kdc"
            | "mef"
            | "mos"
            | "mrw"
            | "nef"
            | "nrw"
            | "orf"
            | "ori"
            | "pef"
            | "raf"
            | "raw"
            | "rw2"
            | "rwl"
            | "srw"
            | "3fr"
            | "fff"
            | "x3f"
            | "qtk"
    )
}

pub fn is_supported_image_ext(ext: &str) -> bool {
    is_standard_image_ext(ext) || is_raw_image_ext(ext)
}

/// Redmean perceptual RGB distance squared.
pub fn color_distance_sq(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let r_mean = (a.0 as f32 + b.0 as f32) * 0.5;
    let dr = a.0 as f32 - b.0 as f32;
    let dg = a.1 as f32 - b.1 as f32;
    let db = a.2 as f32 - b.2 as f32;
    (2.0 + r_mean / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - r_mean) / 256.0) * db * db
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_timestamp_full(ts: i64, lang: Language) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%Y/%m/%d %H:%M").to_string())
        .unwrap_or_else(|| match lang {
            Language::Ja => "不明".to_string(),
            Language::En => "Unknown".to_string(),
        })
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match (h / 60.0).floor() as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let h = if delta < 1e-6 {
        0.0
    } else if (max - rf).abs() < 1e-6 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-6 {
        60.0 * ((bf - rf) / delta + 2.0)
    } else {
        60.0 * ((rf - gf) / delta + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { delta / max };
    (h, s, max)
}

pub fn parse_hex_rgb(input: &str) -> Option<(u8, u8, u8)> {
    let s = input.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_img(id: i64, taken: Option<i64>, created: i64, modified: i64, imported: i64) -> ImageRecord {
        ImageRecord {
            id,
            file_path: format!("C:/img/{id}.png"),
            file_name: format!("{id}.png"),
            title: String::new(),
            ext: "png".to_string(),
            file_size: 1024,
            width: 800,
            height: 600,
            taken_at: taken,
            created_at: created,
            modified_at: modified,
            imported_at: imported,
            rating: 0,
            annotation: String::new(),
            source_url: String::new(),
            thumb_path: None,
            is_missing: false,
            exif: ExifInfo::default(),
            colors: Vec::new(),
            folder_ids: Vec::new(),
            tag_ids: Vec::new(),
        }
    }

    fn local_ts(year: i32, month: u32, day: u32, hour: u32, min: u32) -> i64 {
        Local
            .with_ymd_and_hms(year, month, day, hour, min, 0)
            .single()
            .unwrap()
            .timestamp()
    }

    #[test]
    fn effective_timestamp_prefers_taken_at_and_falls_back_to_min_fs_time() {
        let a = make_img(1, Some(100), 500, 300, 900);
        assert_eq!(effective_timestamp(&a, DateField::Effective), 100);
        assert_eq!(effective_timestamp(&a, DateField::Imported), 900);
        assert_eq!(effective_timestamp(&a, DateField::Modified), 300);

        let b = make_img(2, None, 500, 300, 900);
        assert_eq!(effective_timestamp(&b, DateField::Effective), 300);
    }

    #[test]
    fn format_date_key_and_label_handles_all_granularities() {
        let ts = local_ts(2026, 12, 26, 10, 30); // Saturday
        let (k, l) = format_date_key_and_label(ts, DateGranularity::Day, Language::Ja);
        assert_eq!(k, "2026-12-26");
        assert_eq!(l, "2026年12月26日 (土)");
        let (_, l_en) = format_date_key_and_label(ts, DateGranularity::Day, Language::En);
        assert_eq!(l_en, "Dec 26, 2026 (Sat)");

        let (k, l) = format_date_key_and_label(ts, DateGranularity::Month, Language::Ja);
        assert_eq!(k, "2026-12");
        assert_eq!(l, "2026年12月");
        let (_, l_en) = format_date_key_and_label(ts, DateGranularity::Month, Language::En);
        assert_eq!(l_en, "Dec 2026");

        let (k, l) = format_date_key_and_label(ts, DateGranularity::Year, Language::Ja);
        assert_eq!(k, "2026");
        assert_eq!(l, "2026年");
        let (_, l_en) = format_date_key_and_label(ts, DateGranularity::Year, Language::En);
        assert_eq!(l_en, "2026");
    }

    #[test]
    fn group_images_by_date_groups_and_orders_correctly() {
        let d1 = local_ts(2026, 12, 20, 9, 0);
        let d2a = local_ts(2026, 12, 26, 8, 0);
        let d2b = local_ts(2026, 12, 26, 21, 0);
        let d3 = local_ts(2025, 5, 1, 12, 0);
        let images = vec![
            make_img(1, Some(d1), d1, d1, d1),
            make_img(2, Some(d2a), d2a, d2a, d2a),
            make_img(3, Some(d2b), d2b, d2b, d2b),
            make_img(4, Some(d3), d3, d3, d3),
        ];

        let desc = group_images_by_date(
            &images,
            DateField::Effective,
            DateGranularity::Day,
            true,
            Language::Ja,
        );
        assert_eq!(desc.len(), 3);
        assert_eq!(desc[0].key, "2026-12-26");
        assert_eq!(desc[0].image_indices, vec![1, 2]);
        assert_eq!(desc[1].key, "2026-12-20");
        assert_eq!(desc[2].key, "2025-05-01");

        let asc = group_images_by_date(
            &images,
            DateField::Effective,
            DateGranularity::Month,
            false,
            Language::En,
        );
        assert_eq!(asc.len(), 2);
        assert_eq!(asc[0].key, "2025-05");
        assert_eq!(asc[1].key, "2026-12");
        assert_eq!(asc[1].image_indices, vec![0, 1, 2]);
    }

    #[test]
    fn color_distance_orders_similar_closer_than_opposite() {
        let red = (230, 40, 40);
        let warm_red = (210, 60, 50);
        let blue = (30, 60, 230);
        assert!(color_distance_sq(red, warm_red) < color_distance_sq(red, blue));
    }

    #[test]
    fn supported_extensions_check() {
        assert!(is_supported_image_ext("PNG"));
        assert!(is_supported_image_ext("jpeg"));
        assert!(is_supported_image_ext("qoi"));
        assert!(is_raw_image_ext("arw"));
        assert!(is_raw_image_ext("CR3"));
        assert!(is_raw_image_ext("nef"));
        assert!(is_raw_image_ext("dng"));
        assert!(is_raw_image_ext("raf"));
        assert!(is_raw_image_ext("rw2"));
        assert!(is_raw_image_ext("orf"));
        assert!(is_supported_image_ext("ARW"));
        assert!(is_supported_image_ext("cr3"));
        assert!(!is_raw_image_ext("png"));
        assert!(!is_supported_image_ext("txt"));
        assert!(!is_supported_image_ext("mp4"));
    }

    #[test]
    fn format_file_size_units() {
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(2048), "2.0 KB");
        assert_eq!(format_file_size(5 * 1024 * 1024), "5.00 MB");
    }

    #[test]
    fn hsv_rgb_and_hex_conversions_roundtrip() {
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), (255, 0, 0));
        assert_eq!(hsv_to_rgb(120.0, 1.0, 1.0), (0, 255, 0));
        assert_eq!(hsv_to_rgb(240.0, 1.0, 1.0), (0, 0, 255));
        assert_eq!(hsv_to_rgb(0.0, 0.0, 0.0), (0, 0, 0));
        assert_eq!(hsv_to_rgb(0.0, 0.0, 1.0), (255, 255, 255));

        let sample = (76u8, 139u8, 245u8);
        let (h, s, v) = rgb_to_hsv(sample.0, sample.1, sample.2);
        let back = hsv_to_rgb(h, s, v);
        assert!((sample.0 as i32 - back.0 as i32).abs() <= 1);
        assert!((sample.1 as i32 - back.1 as i32).abs() <= 1);
        assert!((sample.2 as i32 - back.2 as i32).abs() <= 1);

        assert_eq!(parse_hex_rgb("#4C8BF5"), Some((0x4C, 0x8B, 0xF5)));
        assert_eq!(parse_hex_rgb("ff00aa"), Some((0xFF, 0x00, 0xAA)));
        assert_eq!(parse_hex_rgb("#12345"), None);
        assert_eq!(parse_hex_rgb("zzzzzz"), None);
    }

    #[test]
    fn date_filter_year_month_day_and_operators() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2025, 4), 30);
        assert_eq!(days_in_month(2025, 12), 31);

        // Day cleared when month is None; day clamped when exceeding month length.
        let clamped_no_month = PartialDate {
            year: 2025,
            month: None,
            day: Some(15),
        }
        .clamped();
        assert_eq!(clamped_no_month.day, None);
        let clamped_feb = PartialDate {
            year: 2025,
            month: Some(2),
            day: Some(31),
        }
        .clamped();
        assert_eq!(clamped_feb.day, Some(28));

        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();

        let after_2025_03 = DateFilter {
            op: DateFilterOp::OnOrAfter,
            start: PartialDate {
                year: 2025,
                month: Some(3),
                day: None,
            },
            end: None,
        };
        assert!(!after_2025_03.matches_local_date(d(2025, 2, 28)));
        assert!(after_2025_03.matches_local_date(d(2025, 3, 1)));
        assert!(after_2025_03.matches_local_date(d(2026, 1, 1)));

        let before_2024 = DateFilter {
            op: DateFilterOp::OnOrBefore,
            start: PartialDate {
                year: 2024,
                month: None,
                day: None,
            },
            end: None,
        };
        assert!(before_2024.matches_local_date(d(2024, 12, 31)));
        assert!(!before_2024.matches_local_date(d(2025, 1, 1)));

        let exact_day = DateFilter {
            op: DateFilterOp::Exact,
            start: PartialDate {
                year: 2025,
                month: Some(6),
                day: Some(15),
            },
            end: None,
        };
        assert!(!exact_day.matches_local_date(d(2025, 6, 14)));
        assert!(exact_day.matches_local_date(d(2025, 6, 15)));
        assert!(!exact_day.matches_local_date(d(2025, 6, 16)));

        // Reversed between bounds are normalized cleanly.
        let between = DateFilter {
            op: DateFilterOp::Between,
            start: PartialDate {
                year: 2025,
                month: Some(10),
                day: None,
            },
            end: Some(PartialDate {
                year: 2024,
                month: Some(5),
                day: None,
            }),
        };
        assert!(!between.matches_local_date(d(2024, 4, 30)));
        assert!(between.matches_local_date(d(2024, 5, 1)));
        assert!(between.matches_local_date(d(2025, 10, 31)));
        assert!(!between.matches_local_date(d(2025, 11, 1)));
    }
}
