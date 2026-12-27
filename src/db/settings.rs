use std::collections::HashSet;

use anyhow::Result;
use rusqlite::params;

use crate::i18n::Language;
use crate::model::{
    CameraSyncSettings, DateField, DateGranularity, DisplaySettings, SavedWindowMode, SortBy,
    ViewMode, WatchFolder, WindowGeometry,
};

use super::{Database, now_unix_secs};

impl Database {
    pub fn list_watch_folders(&self) -> Result<Vec<WatchFolder>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, target_folder_id, enabled
             FROM watch_folders
             ORDER BY id DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(WatchFolder {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    target_folder_id: r.get(2)?,
                    enabled: r.get::<_, i64>(3)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn add_watch_folder(&self, path: &str, target_folder_id: Option<i64>) -> Result<i64> {
        let trimmed = path.trim();
        anyhow::ensure!(!trimmed.is_empty(), "監視フォルダパスが空です");
        self.conn.execute(
            "INSERT INTO watch_folders (path, target_folder_id, enabled, created_at)
             VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(path) DO UPDATE SET enabled = 1, target_folder_id = COALESCE(excluded.target_folder_id, target_folder_id)",
            params![trimmed, target_folder_id, now_unix_secs()],
        )?;
        let id: i64 = self.conn.query_row(
            "SELECT id FROM watch_folders WHERE path = ?1",
            params![trimmed],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn remove_watch_folder(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM watch_folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn set_watch_folder_enabled(&self, id: i64, enabled: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE watch_folders SET enabled = ?1 WHERE id = ?2",
            params![i64::from(enabled), id],
        )?;
        Ok(())
    }

    pub fn set_watch_folder_target(&self, id: i64, target_folder_id: Option<i64>) -> Result<()> {
        self.conn.execute(
            "UPDATE watch_folders SET target_folder_id = ?1 WHERE id = ?2",
            params![target_folder_id, id],
        )?;
        Ok(())
    }

    pub fn load_camera_sync_settings(&self) -> CameraSyncSettings {
        let mut settings = CameraSyncSettings::default();
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT key, value FROM app_settings WHERE key LIKE 'camera_sync_%'")
        else {
            return settings;
        };
        let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        else {
            return settings;
        };
        for row in rows.flatten() {
            let (k, v) = row;
            match k.as_str() {
                "camera_sync_enabled" => settings.enabled = v == "1" || v == "true",
                "camera_sync_dest_dir" => settings.dest_dir = v,
                "camera_sync_target_folder_id" => {
                    settings.target_folder_id = v.parse::<i64>().ok();
                }
                "camera_sync_organize_by_date" => {
                    settings.organize_by_date = v != "0" && v != "false";
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save_camera_sync_settings(&mut self, settings: &CameraSyncSettings) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            let folder_str = settings
                .target_folder_id
                .map(|id| id.to_string())
                .unwrap_or_default();
            let pairs = [
                (
                    "camera_sync_enabled",
                    if settings.enabled { "1" } else { "0" }.to_string(),
                ),
                ("camera_sync_dest_dir", settings.dest_dir.clone()),
                ("camera_sync_target_folder_id", folder_str),
                (
                    "camera_sync_organize_by_date",
                    if settings.organize_by_date { "1" } else { "0" }.to_string(),
                ),
            ];
            for (k, v) in pairs {
                stmt.execute(params![k, v])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_display_settings(&self) -> DisplaySettings {
        let mut settings = DisplaySettings::default();
        let Ok(mut stmt) = self.conn.prepare("SELECT key, value FROM app_settings") else {
            return settings;
        };
        let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        else {
            return settings;
        };
        for row in rows.flatten() {
            let (k, v) = row;
            match k.as_str() {
                "view_mode" => {
                    if let Some(m) = ViewMode::from_str_key(&v) {
                        settings.view_mode = m;
                    }
                }
                "sort" => {
                    if let Some(s) = SortBy::from_str_key(&v) {
                        settings.sort = s;
                    }
                }
                "date_field" => {
                    if let Some(f) = DateField::from_str_key(&v) {
                        settings.date_field = f;
                    }
                }
                "date_granularity" => {
                    if let Some(g) = DateGranularity::from_str_key(&v) {
                        settings.date_granularity = g;
                    }
                }
                "tile_size" => {
                    if let Ok(val) = v.parse::<f32>()
                        && val.is_finite()
                    {
                        settings.tile_size = val.clamp(100.0, 340.0);
                    }
                }
                "sidebar_width" => {
                    if let Ok(val) = v.parse::<f32>()
                        && val.is_finite()
                    {
                        settings.sidebar_width = val.clamp(160.0, 480.0);
                    }
                }
                "show_inspector" => match v.as_str() {
                    "1" | "true" => settings.show_inspector = true,
                    "0" | "false" => settings.show_inspector = false,
                    _ => {}
                },
                "hide_subgroups" => match v.as_str() {
                    "1" | "true" => settings.hide_subgroups = true,
                    "0" | "false" => settings.hide_subgroups = false,
                    _ => {}
                },
                "language" => {
                    if let Some(lang) = Language::from_str_key(&v) {
                        settings.language = lang;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save_display_settings(&mut self, settings: &DisplaySettings) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            let pairs = [
                ("view_mode", settings.view_mode.as_str().to_string()),
                ("sort", settings.sort.as_str().to_string()),
                ("date_field", settings.date_field.as_str().to_string()),
                (
                    "date_granularity",
                    settings.date_granularity.as_str().to_string(),
                ),
                ("tile_size", format!("{:.1}", settings.tile_size)),
                ("sidebar_width", format!("{:.1}", settings.sidebar_width)),
                (
                    "show_inspector",
                    if settings.show_inspector { "1" } else { "0" }.to_string(),
                ),
                (
                    "hide_subgroups",
                    if settings.hide_subgroups { "1" } else { "0" }.to_string(),
                ),
                ("language", settings.language.as_str().to_string()),
            ];
            for (k, v) in pairs {
                stmt.execute(params![k, v])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_window_geometry(&self) -> Option<WindowGeometry> {
        let mut x: Option<f32> = None;
        let mut y: Option<f32> = None;
        let mut width: Option<f32> = None;
        let mut height: Option<f32> = None;
        let mut mode = SavedWindowMode::Windowed;
        let mut display_uuid: Option<String> = None;

        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM app_settings WHERE key LIKE 'window_%'")
            .ok()?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .ok()?;

        for row in rows.flatten() {
            let (k, v) = row;
            match k.as_str() {
                "window_x" => x = v.parse::<f32>().ok(),
                "window_y" => y = v.parse::<f32>().ok(),
                "window_width" => width = v.parse::<f32>().ok(),
                "window_height" => height = v.parse::<f32>().ok(),
                "window_mode" => {
                    if let Some(m) = SavedWindowMode::from_str_key(&v) {
                        mode = m;
                    }
                }
                "window_display_uuid" => {
                    let trimmed = v.trim();
                    if !trimmed.is_empty() {
                        display_uuid = Some(trimmed.to_string());
                    }
                }
                _ => {}
            }
        }

        let geom = WindowGeometry {
            x: x?,
            y: y?,
            width: width?,
            height: height?,
            mode,
            display_uuid,
        };
        geom.is_valid().then_some(geom)
    }

    pub fn save_window_geometry(&mut self, geom: &WindowGeometry) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            let pairs = [
                ("window_x", format!("{:.1}", geom.x)),
                ("window_y", format!("{:.1}", geom.y)),
                ("window_width", format!("{:.1}", geom.width)),
                ("window_height", format!("{:.1}", geom.height)),
                ("window_mode", geom.mode.as_str().to_string()),
                (
                    "window_display_uuid",
                    geom.display_uuid.clone().unwrap_or_default(),
                ),
            ];
            for (k, v) in pairs {
                stmt.execute(params![k, v])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_collapsed_groups(&self) -> HashSet<i64> {
        let val: String = self
            .conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = 'collapsed_groups'",
                [],
                |r| r.get(0),
            )
            .unwrap_or_default();
        val.split(',')
            .filter_map(|part| {
                let trimmed = part.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    trimmed.parse::<i64>().ok()
                }
            })
            .collect()
    }

    pub fn save_collapsed_groups(&mut self, ids: &HashSet<i64>) -> Result<()> {
        let mut sorted: Vec<i64> = ids.iter().copied().collect();
        sorted.sort_unstable();
        let serialized = sorted
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        self.conn.execute(
            "INSERT INTO app_settings (key, value) VALUES ('collapsed_groups', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![serialized],
        )?;
        Ok(())
    }
}
