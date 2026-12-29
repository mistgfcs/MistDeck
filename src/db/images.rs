use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use crate::model::{
    ColorSwatch, DateField, ExifInfo, FilterState, ImageRecord, LibraryStats, SmartFilter, SortBy,
    color_distance_sq, effective_timestamp, is_raw_image_ext, timestamp_to_local_date,
};

use super::{Database, NewImageInput, ThumbUpdate, now_unix_secs};

impl Database {
    /// Inserts a new image record or refreshes file metadata if `file_path` already exists,
    /// preserving user-edited title (when non-empty), rating, annotation, and source_url.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_image(&mut self, input: &NewImageInput) -> Result<i64> {
        let tx = self.conn.transaction()?;
        let imported_at = now_unix_secs();

        let existing_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM images WHERE file_path = ?1",
                params![input.file_path],
                |row| row.get(0),
            )
            .optional()?;

        let image_id = if let Some(id) = existing_id {
            tx.execute(
                "UPDATE images
                 SET file_name = ?1,
                     title = CASE WHEN trim(title) = '' THEN ?2 ELSE title END,
                     ext = ?3,
                     file_size = ?4,
                     width = ?5,
                     height = ?6,
                     taken_at = ?7,
                     created_at = ?8,
                     modified_at = ?9,
                     thumb_path = ?10,
                     is_missing = 0,
                     camera_model = ?11,
                     lens_model = ?12,
                     f_number = ?13,
                     exposure_time = ?14,
                     iso = ?15,
                     focal_length = ?16,
                     exposure_bias = ?17,
                     exif_scanned = 1,
                     raw_dims_scanned = 2
                 WHERE id = ?18",
                params![
                    input.file_name,
                    input.title,
                    input.ext.to_ascii_lowercase(),
                    input.file_size as i64,
                    input.width as i64,
                    input.height as i64,
                    input.taken_at,
                    input.created_at,
                    input.modified_at,
                    input.thumb_path,
                    input.exif.camera_model,
                    input.exif.lens_model,
                    input.exif.f_number,
                    input.exif.exposure_time,
                    input.exif.iso,
                    input.exif.focal_length,
                    input.exif.exposure_bias,
                    id,
                ],
            )?;
            id
        } else {
            tx.execute(
                "INSERT INTO images (
                    file_path, file_name, title, ext, file_size, width, height,
                    taken_at, created_at, modified_at, imported_at, thumb_path, is_missing,
                    camera_model, lens_model, f_number, exposure_time, iso, focal_length,
                    exposure_bias, exif_scanned, raw_dims_scanned
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0,
                    ?13, ?14, ?15, ?16, ?17, ?18, ?19, 1, 2
                )",
                params![
                    input.file_path,
                    input.file_name,
                    input.title,
                    input.ext.to_ascii_lowercase(),
                    input.file_size as i64,
                    input.width as i64,
                    input.height as i64,
                    input.taken_at,
                    input.created_at,
                    input.modified_at,
                    imported_at,
                    input.thumb_path,
                    input.exif.camera_model,
                    input.exif.lens_model,
                    input.exif.f_number,
                    input.exif.exposure_time,
                    input.exif.iso,
                    input.exif.focal_length,
                    input.exif.exposure_bias,
                ],
            )?;
            tx.last_insert_rowid()
        };

        tx.execute(
            "DELETE FROM image_colors WHERE image_id = ?1",
            params![image_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO image_colors (image_id, rank, r, g, b, hex)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (rank, c) in input.colors.iter().enumerate() {
                stmt.execute(params![
                    image_id,
                    rank as i64,
                    c.r as i64,
                    c.g as i64,
                    c.b as i64,
                    c.hex,
                ])?;
            }
        }

        tx.commit()?;
        Ok(image_id)
    }

    /// Registers or refreshes many image headers in a single SQLite transaction.
    /// Returns `(image_id, file_path, modified_at, needs_work)` for each input so callers
    /// can show placeholder cards immediately and run thumbnail/color decoding in parallel.
    pub fn bulk_upsert_images(
        &mut self,
        inputs: &[NewImageInput],
        target_folder_id: Option<i64>,
        target_tags: &[String],
        thumb_dir: &Path,
    ) -> Result<Vec<(i64, PathBuf, i64, bool)>> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let tx = self.conn.transaction()?;
        let imported_at = now_unix_secs();
        let mut results = Vec::with_capacity(inputs.len());

        let mut target_tag_ids: Vec<i64> = Vec::new();
        {
            let mut insert_tag_def =
                tx.prepare("INSERT OR IGNORE INTO tags (name) VALUES (?1)")?;
            let mut select_tag_id = tx.prepare("SELECT id FROM tags WHERE name = ?1")?;
            for raw in target_tags {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                insert_tag_def.execute(params![trimmed])?;
                let tid: i64 = select_tag_id.query_row(params![trimmed], |r| r.get(0))?;
                if !target_tag_ids.contains(&tid) {
                    target_tag_ids.push(tid);
                }
            }
        }

        {
            let mut select_existing = tx.prepare(
                "SELECT id, thumb_path,
                        EXISTS(SELECT 1 FROM image_colors c WHERE c.image_id = images.id)
                 FROM images
                 WHERE file_path = ?1",
            )?;
            let mut update_existing = tx.prepare(
                "UPDATE images
                 SET file_name = ?1,
                     title = CASE WHEN trim(title) = '' THEN ?2 ELSE title END,
                     ext = ?3,
                     file_size = ?4,
                     width = CASE WHEN ?5 > 0 THEN ?5 ELSE width END,
                     height = CASE WHEN ?6 > 0 THEN ?6 ELSE height END,
                     taken_at = COALESCE(?7, taken_at),
                     created_at = ?8,
                     modified_at = ?9,
                     thumb_path = COALESCE(?10, thumb_path),
                     is_missing = 0,
                     camera_model = ?11,
                     lens_model = ?12,
                     f_number = ?13,
                     exposure_time = ?14,
                     iso = ?15,
                     focal_length = ?16,
                     exposure_bias = ?17,
                     exif_scanned = 1,
                     raw_dims_scanned = 2
                 WHERE id = ?18",
            )?;
            let mut insert_new = tx.prepare(
                "INSERT INTO images (
                    file_path, file_name, title, ext, file_size, width, height,
                    taken_at, created_at, modified_at, imported_at, thumb_path, is_missing,
                    camera_model, lens_model, f_number, exposure_time, iso, focal_length,
                    exposure_bias, exif_scanned, raw_dims_scanned
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0,
                    ?13, ?14, ?15, ?16, ?17, ?18, ?19, 1, 2
                )",
            )?;
            let mut insert_folder = tx.prepare(
                "INSERT OR IGNORE INTO image_folders (image_id, folder_id) VALUES (?1, ?2)",
            )?;
            let mut insert_img_tag = tx.prepare(
                "INSERT OR IGNORE INTO image_tags (image_id, tag_id) VALUES (?1, ?2)",
            )?;

            for input in inputs {
                let existing: Option<(i64, Option<String>, bool)> = select_existing
                    .query_row(params![input.file_path], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? != 0))
                    })
                    .optional()?;

                let (image_id, needs_work) = if let Some((id, existing_thumb, has_colors)) = existing
                {
                    update_existing.execute(params![
                        input.file_name,
                        input.title,
                        input.ext.to_ascii_lowercase(),
                        input.file_size as i64,
                        input.width as i64,
                        input.height as i64,
                        input.taken_at,
                        input.created_at,
                        input.modified_at,
                        input.thumb_path,
                        input.exif.camera_model,
                        input.exif.lens_model,
                        input.exif.f_number,
                        input.exif.exposure_time,
                        input.exif.iso,
                        input.exif.focal_length,
                        input.exif.exposure_bias,
                        id,
                    ])?;
                    let final_thumb = input.thumb_path.as_deref().or(existing_thumb.as_deref());
                    let thumb_valid = final_thumb.is_some_and(|p| Path::new(p).exists());
                    let preview_valid = !is_raw_image_ext(&input.ext)
                        || crate::importer::raw_preview_path_for(
                            &input.file_path,
                            input.modified_at,
                            thumb_dir,
                        )
                        .exists();
                    (id, !thumb_valid || !preview_valid || !has_colors)
                } else {
                    insert_new.execute(params![
                        input.file_path,
                        input.file_name,
                        input.title,
                        input.ext.to_ascii_lowercase(),
                        input.file_size as i64,
                        input.width as i64,
                        input.height as i64,
                        input.taken_at,
                        input.created_at,
                        input.modified_at,
                        imported_at,
                        input.thumb_path,
                        input.exif.camera_model,
                        input.exif.lens_model,
                        input.exif.f_number,
                        input.exif.exposure_time,
                        input.exif.iso,
                        input.exif.focal_length,
                        input.exif.exposure_bias,
                    ])?;
                    let id = tx.last_insert_rowid();
                    let thumb_valid = input
                        .thumb_path
                        .as_deref()
                        .is_some_and(|p| Path::new(p).exists());
                    let preview_valid = !is_raw_image_ext(&input.ext)
                        || crate::importer::raw_preview_path_for(
                            &input.file_path,
                            input.modified_at,
                            thumb_dir,
                        )
                        .exists();
                    (id, !thumb_valid || !preview_valid || input.colors.is_empty())
                };

                if let Some(folder_id) = target_folder_id {
                    insert_folder.execute(params![image_id, folder_id])?;
                }
                for &tag_id in &target_tag_ids {
                    insert_img_tag.execute(params![image_id, tag_id])?;
                }

                results.push((
                    image_id,
                    PathBuf::from(&input.file_path),
                    input.modified_at,
                    needs_work,
                ));
            }
        }

        tx.commit()?;
        Ok(results)
    }

    /// Updates dimensions, thumbnail paths, and dominant colors for a batch of images
    /// in a single SQLite transaction.
    pub fn bulk_update_thumbnails(&mut self, updates: &[ThumbUpdate]) -> Result<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut update_img = tx.prepare(
                "UPDATE images
                 SET width = CASE WHEN ?1 > 0 THEN ?1 ELSE width END,
                     height = CASE WHEN ?2 > 0 THEN ?2 ELSE height END,
                     thumb_path = COALESCE(?3, thumb_path)
                 WHERE id = ?4",
            )?;
            let mut clear_colors = tx.prepare("DELETE FROM image_colors WHERE image_id = ?1")?;
            let mut insert_color = tx.prepare(
                "INSERT INTO image_colors (image_id, rank, r, g, b, hex)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;

            for u in updates {
                update_img.execute(params![
                    u.width as i64,
                    u.height as i64,
                    u.thumb_path,
                    u.image_id,
                ])?;
                if !u.colors.is_empty() {
                    clear_colors.execute(params![u.image_id])?;
                    for (rank, c) in u.colors.iter().enumerate() {
                        insert_color.execute(params![
                            u.image_id,
                            rank as i64,
                            c.r as i64,
                            c.g as i64,
                            c.b as i64,
                            c.hex,
                        ])?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_unscanned_exif_images(&self) -> Result<Vec<(i64, PathBuf)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, file_path FROM images WHERE exif_scanned = 0 AND is_missing = 0")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, PathBuf::from(r.get::<_, String>(1)?))))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn bulk_update_exif(&mut self, updates: &[(i64, Option<i64>, ExifInfo)]) -> Result<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE images
                 SET taken_at = COALESCE(taken_at, ?1),
                     camera_model = ?2,
                     lens_model = ?3,
                     f_number = ?4,
                     exposure_time = ?5,
                     iso = ?6,
                     focal_length = ?7,
                     exposure_bias = ?8,
                     exif_scanned = 1
                 WHERE id = ?9",
            )?;
            for (id, taken_at, exif) in updates {
                stmt.execute(params![
                    taken_at,
                    exif.camera_model,
                    exif.lens_model,
                    exif.f_number,
                    exif.exposure_time,
                    exif.iso,
                    exif.focal_length,
                    exif.exposure_bias,
                    id,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_unverified_raw_images(&self) -> Result<Vec<(i64, PathBuf)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, file_path, ext FROM images WHERE raw_dims_scanned < 2 AND is_missing = 0",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .filter(|(_, _, ext)| is_raw_image_ext(ext))
            .map(|(id, path, _)| (id, PathBuf::from(path)))
            .collect())
    }

    pub fn bulk_update_raw_dimensions(&mut self, updates: &[(i64, u32, u32)]) -> Result<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE images
                 SET width = CASE WHEN ?1 > 0 THEN ?1 ELSE width END,
                     height = CASE WHEN ?2 > 0 THEN ?2 ELSE height END,
                     raw_dims_scanned = 2
                 WHERE id = ?3",
            )?;
            for &(id, w, h) in updates {
                stmt.execute(params![w as i64, h as i64, id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn query_images(&self, filter: &FilterState) -> Result<Vec<ImageRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, file_path, file_name, title, ext, file_size, width, height,
                    taken_at, created_at, modified_at, imported_at, rating, annotation,
                    source_url, thumb_path, is_missing,
                    camera_model, lens_model, f_number, exposure_time, iso, focal_length,
                    exposure_bias
             FROM images",
        )?;

        let mut images: Vec<ImageRecord> = stmt
            .query_map([], |row| {
                Ok(ImageRecord {
                    id: row.get(0)?,
                    file_path: row.get(1)?,
                    file_name: row.get(2)?,
                    title: row.get(3)?,
                    ext: row.get(4)?,
                    file_size: row.get::<_, i64>(5)?.max(0) as u64,
                    width: row.get::<_, i64>(6)?.max(0) as u32,
                    height: row.get::<_, i64>(7)?.max(0) as u32,
                    taken_at: row.get(8)?,
                    created_at: row.get(9)?,
                    modified_at: row.get(10)?,
                    imported_at: row.get(11)?,
                    rating: row.get::<_, i64>(12)?.clamp(0, 5) as u8,
                    annotation: row.get(13)?,
                    source_url: row.get(14)?,
                    thumb_path: row.get(15)?,
                    is_missing: row.get::<_, i64>(16)? != 0,
                    exif: ExifInfo {
                        camera_model: row.get(17)?,
                        lens_model: row.get(18)?,
                        f_number: row.get(19)?,
                        exposure_time: row.get(20)?,
                        iso: row.get(21)?,
                        focal_length: row.get(22)?,
                        exposure_bias: row.get(23)?,
                    },
                    colors: Vec::new(),
                    folder_ids: Vec::new(),
                    tag_ids: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        // Batch-load colors, folder links, tag links, and tag names (no N+1 queries).
        let mut colors_map: HashMap<i64, Vec<ColorSwatch>> = HashMap::new();
        {
            let mut cstmt = self.conn.prepare(
                "SELECT image_id, r, g, b, hex FROM image_colors ORDER BY image_id, rank",
            )?;
            let rows = cstmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    ColorSwatch {
                        r: row.get::<_, i64>(1)? as u8,
                        g: row.get::<_, i64>(2)? as u8,
                        b: row.get::<_, i64>(3)? as u8,
                        hex: row.get(4)?,
                    },
                ))
            })?;
            for r in rows {
                let (img_id, swatch) = r?;
                colors_map.entry(img_id).or_default().push(swatch);
            }
        }

        let mut folders_map: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut fstmt = self
                .conn
                .prepare("SELECT image_id, folder_id FROM image_folders ORDER BY folder_id")?;
            let rows = fstmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })?;
            for r in rows {
                let (img_id, fid) = r?;
                folders_map.entry(img_id).or_default().push(fid);
            }
        }

        let mut tags_map: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut tstmt = self
                .conn
                .prepare("SELECT image_id, tag_id FROM image_tags ORDER BY tag_id")?;
            let rows = tstmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })?;
            for r in rows {
                let (img_id, tid) = r?;
                tags_map.entry(img_id).or_default().push(tid);
            }
        }

        let mut tag_names: HashMap<i64, String> = HashMap::new();
        {
            let mut nstmt = self.conn.prepare("SELECT id, name FROM tags")?;
            let rows = nstmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (tid, name) = r?;
                tag_names.insert(tid, name.to_lowercase());
            }
        }

        for img in &mut images {
            if let Some(c) = colors_map.remove(&img.id) {
                img.colors = c;
            }
            if let Some(f) = folders_map.remove(&img.id) {
                img.folder_ids = f;
            }
            if let Some(t) = tags_map.remove(&img.id) {
                img.tag_ids = t;
            }
        }

        // Precompute recursive descendant folder IDs when filtering by folder.
        let folder_scope: Option<HashSet<i64>> = match filter.smart {
            SmartFilter::Folder(root_id) => {
                if filter.hide_subgroups {
                    Some(HashSet::from([root_id]))
                } else {
                    Some(self.collect_descendant_folder_ids(root_id)?)
                }
            }
            _ => None,
        };

        let search_lower = filter.search.trim().to_lowercase();
        let ext_lower = filter.ext_filter.as_ref().map(|e| e.to_ascii_lowercase());
        let tol_sq = filter.color_tolerance * filter.color_tolerance;
        let date_bounds = filter.date_filter.map(|df| df.date_bounds());

        images.retain(|img| {
            // Smart / folder filter
            match filter.smart {
                SmartFilter::All => {}
                SmartFilter::Uncategorized => {
                    if !img.folder_ids.is_empty() {
                        return false;
                    }
                }
                SmartFilter::Untagged => {
                    if !img.tag_ids.is_empty() {
                        return false;
                    }
                }
                SmartFilter::Favorites => {
                    if img.rating < 4 {
                        return false;
                    }
                }
                SmartFilter::Missing => {
                    if !img.is_missing {
                        return false;
                    }
                }
                SmartFilter::Folder(_) => {
                    if let Some(scope) = &folder_scope
                        && !img.folder_ids.iter().any(|fid| scope.contains(fid))
                    {
                        return false;
                    }
                }
            }

            // Multi-tag AND filter
            if !filter.tag_ids.is_empty()
                && !filter.tag_ids.iter().all(|tid| img.tag_ids.contains(tid))
            {
                return false;
            }

            // Rating filter
            if filter.min_rating > 0 && img.rating < filter.min_rating {
                return false;
            }

            // Extension filter
            if let Some(ext) = &ext_lower
                && img.ext.to_ascii_lowercase() != *ext
            {
                return false;
            }

            // Color filter (matches any of the image's extracted dominant colors)
            if let Some(target) = filter.color_filter {
                let matched = img
                    .colors
                    .iter()
                    .any(|swatch| color_distance_sq(swatch.rgb(), target) <= tol_sq);
                if !matched {
                    return false;
                }
            }

            // Date filter (year / month / day with on/after, on/before, exact, between)
            if let Some((min_d, max_d)) = date_bounds {
                let ts = effective_timestamp(img, filter.date_field);
                let Some(img_date) = timestamp_to_local_date(ts) else {
                    return false;
                };
                if min_d.is_some_and(|lo| img_date < lo) || max_d.is_some_and(|hi| img_date > hi) {
                    return false;
                }
            }

            // Search filter (title, file_name, annotation, source_url, tags)
            if !search_lower.is_empty() {
                let in_meta = img.title.to_lowercase().contains(&search_lower)
                    || img.file_name.to_lowercase().contains(&search_lower)
                    || img.annotation.to_lowercase().contains(&search_lower)
                    || img.source_url.to_lowercase().contains(&search_lower)
                    || img.exif.camera_model.to_lowercase().contains(&search_lower)
                    || img.exif.lens_model.to_lowercase().contains(&search_lower);
                let in_tags = img.tag_ids.iter().any(|tid| {
                    tag_names
                        .get(tid)
                        .is_some_and(|name| name.contains(&search_lower))
                });
                if !in_meta && !in_tags {
                    return false;
                }
            }

            true
        });

        let date_field = filter.date_field;
        images.sort_by(|a, b| match filter.sort {
            SortBy::DateDesc => effective_timestamp(b, date_field)
                .cmp(&effective_timestamp(a, date_field))
                .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase())),
            SortBy::DateAsc => effective_timestamp(a, date_field)
                .cmp(&effective_timestamp(b, date_field))
                .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase())),
            SortBy::NameAsc => a
                .display_title()
                .to_lowercase()
                .cmp(&b.display_title().to_lowercase()),
            SortBy::NameDesc => b
                .display_title()
                .to_lowercase()
                .cmp(&a.display_title().to_lowercase()),
            SortBy::SizeDesc => b.file_size.cmp(&a.file_size),
            SortBy::RatingDesc => b
                .rating
                .cmp(&a.rating)
                .then_with(|| {
                    effective_timestamp(b, date_field).cmp(&effective_timestamp(a, date_field))
                }),
            SortBy::ImportedDesc => b
                .imported_at
                .cmp(&a.imported_at)
                .then_with(|| b.id.cmp(&a.id)),
        });

        Ok(images)
    }

    pub fn list_image_years(&self, field: DateField) -> Result<Vec<i32>> {
        use chrono::Datelike;

        let mut stmt = self
            .conn
            .prepare("SELECT taken_at, created_at, modified_at, imported_at FROM images")?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut years: HashSet<i32> = HashSet::new();
        for (taken_at, created_at, modified_at, imported_at) in rows {
            let ts = match field {
                DateField::Effective => taken_at.unwrap_or_else(|| created_at.min(modified_at)),
                DateField::Imported => imported_at,
                DateField::Modified => modified_at,
            };
            if let Some(d) = timestamp_to_local_date(ts) {
                years.insert(d.year());
            }
        }
        let mut sorted: Vec<i32> = years.into_iter().collect();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        Ok(sorted)
    }

    pub fn get_library_stats(&self) -> Result<LibraryStats> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM images", [], |r| r.get(0))?;
        let uncategorized: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM images i
             WHERE NOT EXISTS (SELECT 1 FROM image_folders f WHERE f.image_id = i.id)",
            [],
            |r| r.get(0),
        )?;
        let untagged: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM images i
             WHERE NOT EXISTS (SELECT 1 FROM image_tags t WHERE t.image_id = i.id)",
            [],
            |r| r.get(0),
        )?;
        let favorites: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM images WHERE rating >= 4",
            [],
            |r| r.get(0),
        )?;
        let missing: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM images WHERE is_missing != 0",
            [],
            |r| r.get(0),
        )?;
        Ok(LibraryStats {
            total: total.max(0) as usize,
            uncategorized: uncategorized.max(0) as usize,
            untagged: untagged.max(0) as usize,
            favorites: favorites.max(0) as usize,
            missing: missing.max(0) as usize,
        })
    }

    pub fn remove_missing_images(&mut self) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM images WHERE is_missing = 1", [])?;
        Ok(changed)
    }

    pub fn list_known_image_path_keys(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT file_path FROM images")?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().map(|p| p.to_lowercase()).collect())
    }

    pub fn set_rating(&mut self, image_ids: &[i64], rating: u8) -> Result<()> {
        let clamped = rating.min(5) as i64;
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("UPDATE images SET rating = ?1 WHERE id = ?2")?;
            for &img_id in image_ids {
                stmt.execute(params![clamped, img_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_title(&self, image_id: i64, title: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE images SET title = ?1 WHERE id = ?2",
            params![title.trim(), image_id],
        )?;
        Ok(())
    }

    pub fn update_annotation(&self, image_id: i64, annotation: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE images SET annotation = ?1 WHERE id = ?2",
            params![annotation, image_id],
        )?;
        Ok(())
    }

    pub fn update_source_url(&self, image_id: i64, url: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE images SET source_url = ?1 WHERE id = ?2",
            params![url.trim(), image_id],
        )?;
        Ok(())
    }

    /// Removes image records from SQLite ONLY. Original files on disk are never touched.
    pub fn remove_images_from_library(&mut self, image_ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM images WHERE id = ?1")?;
            for &img_id in image_ids {
                stmt.execute(params![img_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Checks whether tracked files still exist at their original paths.
    /// Returns `(missing_count, restored_count)`.
    pub fn verify_missing_files_detailed(&mut self) -> Result<(usize, usize, usize)> {
        let rows: Vec<(i64, String, bool)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT id, file_path, is_missing FROM images")?;
            let iter = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? != 0,
                ))
            })?;
            iter.collect::<rusqlite::Result<Vec<_>>>()?
        };

        let mut total_missing = 0usize;
        let mut newly_missing = 0usize;
        let mut restored_count = 0usize;
        let mut changes: Vec<(i64, bool)> = Vec::new();
        for (id, path, was_missing) in rows {
            let exists = Path::new(&path).exists();
            if !exists {
                total_missing += 1;
                if !was_missing {
                    newly_missing += 1;
                    changes.push((id, true));
                }
            } else if was_missing {
                restored_count += 1;
                changes.push((id, false));
            }
        }

        if !changes.is_empty() {
            let tx = self.conn.transaction()?;
            {
                let mut stmt =
                    tx.prepare("UPDATE images SET is_missing = ?1 WHERE id = ?2")?;
                for (id, missing) in changes {
                    stmt.execute(params![i64::from(missing), id])?;
                }
            }
            tx.commit()?;
        }

        Ok((total_missing, newly_missing, restored_count))
    }

    pub fn verify_missing_files(&mut self) -> Result<(usize, usize)> {
        let (total_missing, _newly_missing, restored) = self.verify_missing_files_detailed()?;
        Ok((total_missing, restored))
    }

    pub fn list_extensions(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT ext FROM images ORDER BY ext COLLATE NOCASE")?;
        let exts = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(exts)
    }
}
