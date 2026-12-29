mod folders;
mod images;
mod settings;
mod tags;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use directories::ProjectDirs;
use rusqlite::Connection;

use crate::model::{ColorSwatch, ExifInfo};

#[derive(Clone, Debug)]
pub struct AppPaths {
    #[allow(dead_code)]
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub thumb_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Result<Self> {
        let data_dir = if let Ok(custom) = std::env::var("MIST_DECK_DATA_DIR") {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                PathBuf::from(trimmed)
            } else {
                default_data_dir()?
            }
        } else {
            default_data_dir()?
        };

        let thumb_dir = data_dir.join("thumbnails");
        fs::create_dir_all(&data_dir)
            .with_context(|| format!("failed to create data dir: {}", data_dir.display()))?;
        fs::create_dir_all(&thumb_dir)
            .with_context(|| format!("failed to create thumb dir: {}", thumb_dir.display()))?;

        let db_path = data_dir.join("library.sqlite");
        Ok(Self {
            data_dir,
            db_path,
            thumb_dir,
        })
    }
}

fn default_data_dir() -> Result<PathBuf> {
    if let Some(proj) = ProjectDirs::from("com", "mist-deck", "mist-deck") {
        Ok(proj.data_local_dir().to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(".mist-deck-data"))
    }
}

pub(super) fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug)]
pub struct NewImageInput {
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
    pub thumb_path: Option<String>,
    pub exif: ExifInfo,
    pub colors: Vec<ColorSwatch>,
}

#[derive(Clone, Debug)]
pub struct ThumbUpdate {
    pub image_id: i64,
    pub width: u32,
    pub height: u32,
    pub thumb_path: Option<String>,
    pub colors: Vec<ColorSwatch>,
}

pub struct Database {
    pub(super) conn: Connection,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("failed to open sqlite db: {}", db_path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;",
        )?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS images (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                file_path    TEXT NOT NULL UNIQUE,
                file_name    TEXT NOT NULL,
                title        TEXT NOT NULL DEFAULT '',
                ext          TEXT NOT NULL,
                file_size    INTEGER NOT NULL DEFAULT 0,
                width        INTEGER NOT NULL DEFAULT 0,
                height       INTEGER NOT NULL DEFAULT 0,
                taken_at     INTEGER,
                created_at   INTEGER NOT NULL,
                modified_at  INTEGER NOT NULL,
                imported_at  INTEGER NOT NULL,
                rating       INTEGER NOT NULL DEFAULT 0,
                annotation   TEXT NOT NULL DEFAULT '',
                source_url   TEXT NOT NULL DEFAULT '',
                thumb_path   TEXT,
                is_missing   INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS image_colors (
                image_id  INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
                rank      INTEGER NOT NULL,
                r         INTEGER NOT NULL,
                g         INTEGER NOT NULL,
                b         INTEGER NOT NULL,
                hex       TEXT NOT NULL,
                PRIMARY KEY (image_id, rank)
            );

            CREATE TABLE IF NOT EXISTS folders (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT NOT NULL,
                parent_id  INTEGER REFERENCES folders(id) ON DELETE CASCADE,
                sort_order INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS image_folders (
                image_id  INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
                folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
                PRIMARY KEY (image_id, folder_id)
            );

            CREATE TABLE IF NOT EXISTS tags (
                id    INTEGER PRIMARY KEY AUTOINCREMENT,
                name  TEXT NOT NULL UNIQUE,
                color TEXT
            );

            CREATE TABLE IF NOT EXISTS image_tags (
                image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
                tag_id   INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                PRIMARY KEY (image_id, tag_id)
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tag_groups (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT NOT NULL UNIQUE,
                sort_order INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS watch_folders (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                path             TEXT NOT NULL UNIQUE,
                target_folder_id INTEGER REFERENCES folders(id) ON DELETE SET NULL,
                enabled          INTEGER NOT NULL DEFAULT 1,
                created_at       INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_images_taken_at ON images(taken_at);
            CREATE INDEX IF NOT EXISTS idx_images_created_at ON images(created_at);
            CREATE INDEX IF NOT EXISTS idx_images_imported_at ON images(imported_at);
            CREATE INDEX IF NOT EXISTS idx_images_ext ON images(ext);
            CREATE INDEX IF NOT EXISTS idx_images_rating ON images(rating);
            CREATE INDEX IF NOT EXISTS idx_image_folders_folder ON image_folders(folder_id);
            CREATE INDEX IF NOT EXISTS idx_image_tags_tag ON image_tags(tag_id);
            ",
        )?;
        self.migrate_images_exif_columns()?;
        self.migrate_tags_group_column()?;
        Ok(())
    }

    fn migrate_tags_group_column(&self) -> Result<()> {
        let mut stmt = self.conn.prepare("PRAGMA table_info(tags)")?;
        let existing: HashSet<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        if !existing.contains("group_id") {
            self.conn.execute(
                "ALTER TABLE tags ADD COLUMN group_id INTEGER REFERENCES tag_groups(id) ON DELETE SET NULL",
                [],
            )?;
        }
        Ok(())
    }

    fn migrate_images_exif_columns(&self) -> Result<()> {
        let mut stmt = self.conn.prepare("PRAGMA table_info(images)")?;
        let existing: HashSet<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;

        let additions = [
            ("camera_model", "TEXT NOT NULL DEFAULT ''"),
            ("lens_model", "TEXT NOT NULL DEFAULT ''"),
            ("f_number", "TEXT NOT NULL DEFAULT ''"),
            ("exposure_time", "TEXT NOT NULL DEFAULT ''"),
            ("iso", "TEXT NOT NULL DEFAULT ''"),
            ("focal_length", "TEXT NOT NULL DEFAULT ''"),
            ("exposure_bias", "TEXT NOT NULL DEFAULT ''"),
            ("exif_scanned", "INTEGER NOT NULL DEFAULT 0"),
            ("raw_dims_scanned", "INTEGER NOT NULL DEFAULT 0"),
        ];

        for (col, decl) in additions {
            if !existing.contains(col) {
                self.conn
                    .execute(&format!("ALTER TABLE images ADD COLUMN {col} {decl}"), [])?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CameraSyncSettings, ColorSwatch, DateField, DateGranularity, DisplaySettings, ExifInfo,
        FilterState, SmartFilter, SortBy, ViewMode,
    };

    fn temp_db() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("test.sqlite")).unwrap();
        (dir, db)
    }

    fn sample_input(path: &str, name: &str, ext: &str, taken: i64, r: u8, g: u8, b: u8) -> NewImageInput {
        NewImageInput {
            file_path: path.to_string(),
            file_name: name.to_string(),
            title: name.to_string(),
            ext: ext.to_string(),
            file_size: 2048,
            width: 100,
            height: 100,
            taken_at: Some(taken),
            created_at: taken,
            modified_at: taken,
            thumb_path: None,
            exif: ExifInfo::default(),
            colors: vec![ColorSwatch::from_rgb(r, g, b)],
        }
    }

    #[test]
    fn upsert_deduplicates_and_preserves_user_metadata() {
        let (_dir, mut db) = temp_db();
        let id1 = db
            .upsert_image(&sample_input("C:/a/photo.png", "photo.png", "png", 1000, 220, 40, 40))
            .unwrap();
        db.set_rating(&[id1], 5).unwrap();
        db.update_annotation(id1, "お気に入り構図").unwrap();
        db.update_title(id1, "夕焼け").unwrap();

        let id2 = db
            .upsert_image(&sample_input("C:/a/photo.png", "photo.png", "png", 2000, 200, 50, 50))
            .unwrap();
        assert_eq!(id1, id2);

        let all = db.query_images(&FilterState::default()).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].rating, 5);
        assert_eq!(all[0].title, "夕焼け");
        assert_eq!(all[0].annotation, "お気に入り構図");
        assert_eq!(all[0].taken_at, Some(2000));
    }

    #[test]
    fn nested_folder_tag_search_and_color_filters_work() {
        let (_dir, mut db) = temp_db();
        let id_red = db
            .upsert_image(&sample_input("C:/a/red.png", "red.png", "png", 1000, 230, 30, 30))
            .unwrap();
        let id_blue = db
            .upsert_image(&sample_input("C:/a/blue.jpg", "blue.jpg", "jpg", 2000, 30, 60, 230))
            .unwrap();

        let root_f = db.create_folder("仕事", None).unwrap();
        let child_f = db.create_folder("UI参考", Some(root_f)).unwrap();
        db.assign_images_to_folder(&[id_red], child_f).unwrap();

        let t_ui = db.add_tag_to_images(&[id_red, id_blue], "ui").unwrap();
        let t_hero = db.add_tag_to_images(&[id_red], "hero").unwrap();

        // Recursive parent folder filter includes child folder images
        let f_folder = FilterState {
            smart: SmartFilter::Folder(root_f),
            ..Default::default()
        };
        assert_eq!(db.query_images(&f_folder).unwrap().len(), 1);
        assert_eq!(db.query_images(&f_folder).unwrap()[0].id, id_red);

        // Multi-tag AND filter
        let f_tags = FilterState {
            tag_ids: vec![t_ui, t_hero],
            ..Default::default()
        };
        let res = db.query_images(&f_tags).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].id, id_red);

        // Search by tag name
        let f_search = FilterState {
            search: "HERO".to_string(),
            ..Default::default()
        };
        assert_eq!(db.query_images(&f_search).unwrap().len(), 1);

        // Color filter
        let f_color = FilterState {
            color_filter: Some((20, 50, 220)),
            ..Default::default()
        };
        let cres = db.query_images(&f_color).unwrap();
        assert_eq!(cres.len(), 1);
        assert_eq!(cres[0].id, id_blue);

        // Stats
        let stats = db.get_library_stats().unwrap();
        assert_eq!(stats.total, 2);
        assert_eq!(stats.uncategorized, 1);
        assert_eq!(stats.untagged, 0);
    }

    #[test]
    fn remove_from_library_keeps_disk_file_and_verify_missing_detects_deletion() {
        let (dir, mut db) = temp_db();
        let keep_path = dir.path().join("keep.png");
        let vanish_path = dir.path().join("vanish.png");
        fs::write(&keep_path, b"dummy1").unwrap();
        fs::write(&vanish_path, b"dummy2").unwrap();

        let keep_id = db
            .upsert_image(&sample_input(
                &keep_path.to_string_lossy(),
                "keep.png",
                "png",
                100,
                10,
                10,
                10,
            ))
            .unwrap();
        let _vanish_id = db
            .upsert_image(&sample_input(
                &vanish_path.to_string_lossy(),
                "vanish.png",
                "png",
                200,
                20,
                20,
                20,
            ))
            .unwrap();

        // Remove from library only
        db.remove_images_from_library(&[keep_id]).unwrap();
        assert!(keep_path.exists(), "original file on disk must never be deleted");

        // Delete vanish.png externally and check missing detection
        fs::remove_file(&vanish_path).unwrap();
        let (missing, restored) = db.verify_missing_files().unwrap();
        assert_eq!(missing, 1);
        assert_eq!(restored, 0);

        let f_missing = FilterState {
            smart: SmartFilter::Missing,
            ..Default::default()
        };
        assert_eq!(db.query_images(&f_missing).unwrap().len(), 1);
    }

    #[test]
    fn legacy_schema_migrates_exif_columns_and_backfills() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("legacy.sqlite");
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE images (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    file_path TEXT NOT NULL UNIQUE,
                    file_name TEXT NOT NULL,
                    title TEXT NOT NULL DEFAULT '',
                    ext TEXT NOT NULL,
                    file_size INTEGER NOT NULL DEFAULT 0,
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    taken_at INTEGER,
                    created_at INTEGER NOT NULL,
                    modified_at INTEGER NOT NULL,
                    imported_at INTEGER NOT NULL,
                    rating INTEGER NOT NULL DEFAULT 0,
                    annotation TEXT NOT NULL DEFAULT '',
                    source_url TEXT NOT NULL DEFAULT '',
                    thumb_path TEXT,
                    is_missing INTEGER NOT NULL DEFAULT 0
                );
                INSERT INTO images (file_path, file_name, ext, created_at, modified_at, imported_at)
                VALUES ('C:/old/a.jpg', 'a.jpg', 'jpg', 100, 100, 100);",
            )
            .unwrap();
        }

        let mut db = Database::open(&db_path).unwrap();
        let unscanned = db.list_unscanned_exif_images().unwrap();
        assert_eq!(unscanned.len(), 1);
        let id = unscanned[0].0;
        let info = ExifInfo {
            camera_model: "SONY ILCE-7M4".to_string(),
            lens_model: "FE 50mm F1.4 GM".to_string(),
            f_number: "f/1.4".to_string(),
            exposure_time: "1/500s".to_string(),
            iso: "ISO 200".to_string(),
            focal_length: "50mm".to_string(),
            exposure_bias: "+0.3 EV".to_string(),
        };
        db.bulk_update_exif(&[(id, Some(999), info.clone())]).unwrap();
        assert!(db.list_unscanned_exif_images().unwrap().is_empty());

        let items = db.query_images(&FilterState::default()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].exif, info);
        assert_eq!(items[0].taken_at, Some(999));

        // Search matches camera/lens model
        let f_lens = FilterState {
            search: "gm".to_string(),
            ..Default::default()
        };
        assert_eq!(db.query_images(&f_lens).unwrap().len(), 1);
    }

    #[test]
    fn move_folder_updates_parent_and_prevents_cycles() {
        let (_dir, mut db) = temp_db();
        let a = db.create_folder("A", None).unwrap();
        let b = db.create_folder("B", Some(a)).unwrap();
        let c = db.create_folder("C", Some(b)).unwrap();
        let d = db.create_folder("D", None).unwrap();

        // Self-move is a no-op
        db.move_folder(a, Some(a)).unwrap();

        // Moving A into its descendant B or C must fail
        assert!(db.move_folder(a, Some(b)).is_err());
        assert!(db.move_folder(a, Some(c)).is_err());

        // Moving A into D succeeds
        db.move_folder(a, Some(d)).unwrap();
        let folders = db.list_folders().unwrap();
        let f_a = folders.iter().find(|f| f.id == a).unwrap();
        assert_eq!(f_a.parent_id, Some(d));

        // Moving C back to root succeeds
        db.move_folder(c, None).unwrap();
        let folders = db.list_folders().unwrap();
        let f_c = folders.iter().find(|f| f.id == c).unwrap();
        assert_eq!(f_c.parent_id, None);
    }

    #[test]
    fn move_folder_at_reorders_and_promotes_to_root() {
        let (_dir, mut db) = temp_db();
        let g1 = db.create_folder("Alpha", None).unwrap();
        let g2 = db.create_folder("Beta", None).unwrap();
        let child = db.create_folder("Child", Some(g1)).unwrap();

        // Newly created groups appear at the top
        let initial_roots: Vec<i64> = db
            .list_folders()
            .unwrap()
            .into_iter()
            .filter(|f| f.parent_id.is_none())
            .map(|f| f.id)
            .collect();
        assert_eq!(initial_roots, vec![g2, g1]);

        // Promote child to top-level right before Beta
        db.move_folder_at(child, None, Some(g2)).unwrap();
        let root_ids: Vec<i64> = db
            .list_folders()
            .unwrap()
            .into_iter()
            .filter(|f| f.parent_id.is_none())
            .map(|f| f.id)
            .collect();
        assert_eq!(root_ids, vec![child, g2, g1]);

        // Reorder Alpha before Child
        db.move_folder_at(g1, None, Some(child)).unwrap();
        let root_ids: Vec<i64> = db
            .list_folders()
            .unwrap()
            .into_iter()
            .filter(|f| f.parent_id.is_none())
            .map(|f| f.id)
            .collect();
        assert_eq!(root_ids, vec![g1, child, g2]);
    }

    #[test]
    fn display_settings_roundtrip_and_defaults() {
        let (_dir, mut db) = temp_db();
        assert_eq!(db.load_display_settings(), DisplaySettings::default());

        let custom = DisplaySettings {
            view_mode: ViewMode::Grid,
            sort: SortBy::NameAsc,
            date_field: DateField::Imported,
            date_granularity: DateGranularity::Month,
            tile_size: 240.0,
            sidebar_width: 310.0,
            show_inspector: false,
            hide_subgroups: true,
            language: crate::i18n::Language::En,
        };
        db.save_display_settings(&custom).unwrap();
        assert_eq!(db.load_display_settings(), custom);
    }

    #[test]
    fn bulk_upsert_assigns_target_folder_and_tags() {
        let (dir, mut db) = temp_db();
        let thumb_dir = dir.path().join("thumbs");
        let fid = db.create_folder("Travel", None).unwrap();
        let input = NewImageInput {
            file_path: "C:/pics/trip.jpg".to_string(),
            file_name: "trip.jpg".to_string(),
            title: "trip".to_string(),
            ext: "jpg".to_string(),
            file_size: 100,
            width: 100,
            height: 100,
            taken_at: None,
            created_at: 10,
            modified_at: 10,
            thumb_path: None,
            exif: ExifInfo::default(),
            colors: Vec::new(),
        };
        let tags = vec![
            "夏".to_string(),
            "  海  ".to_string(),
            "".to_string(),
            "夏".to_string(),
        ];
        db.bulk_upsert_images(&[input], Some(fid), &tags, &thumb_dir)
            .unwrap();

        let items = db.query_images(&FilterState::default()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].folder_ids, vec![fid]);
        assert_eq!(items[0].tag_ids.len(), 2);

        let tag_names: HashSet<String> = db.list_tags().unwrap().into_iter().map(|t| t.name).collect();
        assert!(tag_names.contains("夏"));
        assert!(tag_names.contains("海"));
    }

    #[test]
    fn remove_images_from_folder_tree_removes_batch_and_descendants() {
        let (_dir, mut db) = temp_db();
        let parent = db.create_folder("Parent", None).unwrap();
        let child = db.create_folder("Child", Some(parent)).unwrap();
        let other = db.create_folder("Other", None).unwrap();

        let make_input = |name: &str| NewImageInput {
            file_path: format!("C:/pics/{name}"),
            file_name: name.to_string(),
            title: name.to_string(),
            ext: "jpg".to_string(),
            file_size: 100,
            width: 100,
            height: 100,
            taken_at: None,
            created_at: 10,
            modified_at: 10,
            thumb_path: None,
            exif: ExifInfo::default(),
            colors: Vec::new(),
        };
        let id1 = db.upsert_image(&make_input("a.jpg")).unwrap();
        let id2 = db.upsert_image(&make_input("b.jpg")).unwrap();
        let id3 = db.upsert_image(&make_input("c.jpg")).unwrap();

        db.assign_images_to_folder(&[id1], parent).unwrap();
        db.assign_images_to_folder(&[id2], child).unwrap();
        db.assign_images_to_folder(&[id2, id3], other).unwrap();

        db.remove_images_from_folder_tree(&[id1, id2], parent)
            .unwrap();

        let in_parent = db
            .query_images(&FilterState {
                smart: SmartFilter::Folder(parent),
                ..Default::default()
            })
            .unwrap();
        assert!(in_parent.is_empty());

        let all = db.query_images(&FilterState::default()).unwrap();
        assert_eq!(all.len(), 3);
        let in_other = db
            .query_images(&FilterState {
                smart: SmartFilter::Folder(other),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(in_other.len(), 2);
    }

    #[test]
    fn tag_groups_watch_folders_and_disk_folders_work() {
        let (_dir, mut db) = temp_db();

        // Tag groups
        let tg = db.create_tag_group("ジャンル").unwrap();
        let tid = db.get_or_create_tag("風景").unwrap();
        db.set_tag_group(tid, Some(tg)).unwrap();
        let tags = db.list_tags().unwrap();
        assert_eq!(tags[0].group_id, Some(tg));
        let tgs = db.list_tag_groups().unwrap();
        assert_eq!(tgs.len(), 1);
        assert_eq!(tgs[0].tag_count, 1);
        db.delete_tag_group(tg).unwrap();
        assert_eq!(db.list_tags().unwrap()[0].group_id, None);

        // Watch folders
        let fid = db.create_folder("Auto", None).unwrap();
        let wid = db.add_watch_folder("C:/watch/inbox", Some(fid)).unwrap();
        assert_eq!(db.list_watch_folders().unwrap().len(), 1);
        db.set_watch_folder_enabled(wid, false).unwrap();
        assert!(!db.list_watch_folders().unwrap()[0].enabled);
        db.set_watch_folder_target(wid, None).unwrap();
        assert_eq!(db.list_watch_folders().unwrap()[0].target_folder_id, None);
        db.remove_watch_folder(wid).unwrap();
        assert!(db.list_watch_folders().unwrap().is_empty());

        // Camera sync settings roundtrip
        let cam = CameraSyncSettings {
            enabled: true,
            dest_dir: "C:/Pics/Cam".to_string(),
            target_folder_id: Some(fid),
            organize_by_date: false,
        };
        db.save_camera_sync_settings(&cam).unwrap();
        assert_eq!(db.load_camera_sync_settings(), cam);

        // Disk folders & batch removal
        let mk = |fp: &str, name: &str| NewImageInput {
            file_path: fp.to_string(),
            file_name: name.to_string(),
            title: name.to_string(),
            ext: "jpg".to_string(),
            file_size: 500,
            width: 100,
            height: 100,
            taken_at: None,
            created_at: 10,
            modified_at: 10,
            thumb_path: None,
            exif: ExifInfo::default(),
            colors: Vec::new(),
        };
        db.upsert_image(&mk("C:/DirA/1.jpg", "1.jpg")).unwrap();
        db.upsert_image(&mk("C:/DirA/2.jpg", "2.jpg")).unwrap();
        db.upsert_image(&mk("C:/DirB/3.jpg", "3.jpg")).unwrap();

        let disk = db.list_disk_folders().unwrap();
        assert_eq!(disk.len(), 2);
        assert_eq!(disk[0].image_count, 2);
        assert_eq!(disk[0].total_size, 1000);

        let removed = db
            .remove_images_in_disk_folders(&[disk[0].dir_path.clone()])
            .unwrap();
        assert_eq!(removed, 2);
        assert_eq!(db.list_disk_folders().unwrap().len(), 1);
    }

    #[test]
    fn window_geometry_roundtrip_and_invalid_handling() {
        use crate::model::{SavedWindowMode, WindowGeometry};

        let (_dir, mut db) = temp_db();
        assert!(db.load_window_geometry().is_none());

        let windowed = WindowGeometry {
            x: 120.5,
            y: 80.0,
            width: 1280.0,
            height: 720.0,
            mode: SavedWindowMode::Windowed,
            display_uuid: Some("display-uuid-1".to_string()),
        };
        db.save_window_geometry(&windowed).unwrap();
        assert_eq!(db.load_window_geometry(), Some(windowed));

        let maximized = WindowGeometry {
            x: 40.0,
            y: 50.0,
            width: 1400.0,
            height: 900.0,
            mode: SavedWindowMode::Maximized,
            display_uuid: None,
        };
        db.save_window_geometry(&maximized).unwrap();
        assert_eq!(db.load_window_geometry(), Some(maximized));

        let too_small = WindowGeometry {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
            mode: SavedWindowMode::Windowed,
            display_uuid: None,
        };
        db.save_window_geometry(&too_small).unwrap();
        assert!(db.load_window_geometry().is_none());

        db.conn
            .execute(
                "INSERT INTO app_settings (key, value) VALUES ('window_width', 'nan')
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [],
            )
            .unwrap();
        assert!(db.load_window_geometry().is_none());
    }

    #[test]
    fn collapsed_groups_roundtrip() {
        use std::collections::HashSet;

        let (_dir, mut db) = temp_db();
        assert!(db.load_collapsed_groups().is_empty());

        let ids: HashSet<i64> = [12, 3, 7].into_iter().collect();
        db.save_collapsed_groups(&ids).unwrap();
        assert_eq!(db.load_collapsed_groups(), ids);

        let empty = HashSet::new();
        db.save_collapsed_groups(&empty).unwrap();
        assert!(db.load_collapsed_groups().is_empty());
    }

    #[test]
    fn folder_subtree_counts_and_hide_subgroups_filter() {
        let (_dir, mut db) = temp_db();
        let parent = db.create_folder("Parent", None).unwrap();
        let child = db.create_folder("Child", Some(parent)).unwrap();
        let grandchild = db.create_folder("Grandchild", Some(child)).unwrap();

        let mk = |name: &str| NewImageInput {
            file_path: format!("C:/pics/{name}"),
            file_name: name.to_string(),
            title: name.to_string(),
            ext: "jpg".to_string(),
            file_size: 100,
            width: 100,
            height: 100,
            taken_at: None,
            created_at: 10,
            modified_at: 10,
            thumb_path: None,
            exif: ExifInfo::default(),
            colors: Vec::new(),
        };
        let i1 = db.upsert_image(&mk("1.jpg")).unwrap();
        let i2 = db.upsert_image(&mk("2.jpg")).unwrap();
        let i3 = db.upsert_image(&mk("3.jpg")).unwrap();

        // i1 is in both parent & child (should not double-count in parent's total)
        db.assign_images_to_folder(&[i1], parent).unwrap();
        db.assign_images_to_folder(&[i1, i2], child).unwrap();
        db.assign_images_to_folder(&[i3], grandchild).unwrap();

        let folders = db.list_folders().unwrap();
        let fp = folders.iter().find(|f| f.id == parent).unwrap();
        let fc = folders.iter().find(|f| f.id == child).unwrap();
        let fg = folders.iter().find(|f| f.id == grandchild).unwrap();

        assert_eq!((fp.image_count, fp.total_image_count), (1, 3));
        assert_eq!(fp.format_count(true), "1(3)");
        assert_eq!((fc.image_count, fc.total_image_count), (2, 3));
        assert_eq!(fc.format_count(true), "2(3)");
        assert_eq!((fg.image_count, fg.total_image_count), (1, 1));
        assert_eq!(fg.format_count(false), "1");

        let with_sub = db
            .query_images(&FilterState {
                smart: SmartFilter::Folder(parent),
                hide_subgroups: false,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(with_sub.len(), 3);

        let without_sub = db
            .query_images(&FilterState {
                smart: SmartFilter::Folder(parent),
                hide_subgroups: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(without_sub.len(), 1);
        assert_eq!(without_sub[0].id, i1);
    }

    #[test]
    fn date_filter_queries_by_year_month_day_and_range() {
        use crate::model::{DateFilter, DateFilterOp, PartialDate};
        use chrono::{Local, TimeZone};

        let (_dir, mut db) = temp_db();
        let ts = |y, m, d| {
            Local
                .with_ymd_and_hms(y, m, d, 12, 0, 0)
                .single()
                .unwrap()
                .timestamp()
        };
        let mk = |name: &str, taken_at: i64| NewImageInput {
            file_path: format!("C:/pics/{name}"),
            file_name: name.to_string(),
            title: name.to_string(),
            ext: "jpg".to_string(),
            file_size: 100,
            width: 100,
            height: 100,
            taken_at: Some(taken_at),
            created_at: taken_at,
            modified_at: taken_at,
            thumb_path: None,
            exif: ExifInfo::default(),
            colors: Vec::new(),
        };
        let id_2023 = db.upsert_image(&mk("2023.jpg", ts(2023, 8, 20))).unwrap();
        let id_2024_may = db.upsert_image(&mk("2024_may.jpg", ts(2024, 5, 10))).unwrap();
        let id_2025_jan = db.upsert_image(&mk("2025_jan.jpg", ts(2025, 1, 5))).unwrap();
        let id_2025_jun = db.upsert_image(&mk("2025_jun.jpg", ts(2025, 6, 15))).unwrap();

        assert_eq!(
            db.list_image_years(DateField::Effective).unwrap(),
            vec![2025, 2024, 2023]
        );

        let after_2025 = db
            .query_images(&FilterState {
                date_filter: Some(DateFilter {
                    op: DateFilterOp::OnOrAfter,
                    start: PartialDate {
                        year: 2025,
                        month: None,
                        day: None,
                    },
                    end: None,
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(after_2025.len(), 2);

        let before_2024_05 = db
            .query_images(&FilterState {
                date_filter: Some(DateFilter {
                    op: DateFilterOp::OnOrBefore,
                    start: PartialDate {
                        year: 2024,
                        month: Some(5),
                        day: None,
                    },
                    end: None,
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(before_2024_05.len(), 2);

        let exact_day = db
            .query_images(&FilterState {
                date_filter: Some(DateFilter {
                    op: DateFilterOp::Exact,
                    start: PartialDate {
                        year: 2025,
                        month: Some(6),
                        day: Some(15),
                    },
                    end: None,
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(exact_day.len(), 1);
        assert_eq!(exact_day[0].id, id_2025_jun);

        let between = db
            .query_images(&FilterState {
                date_filter: Some(DateFilter {
                    op: DateFilterOp::Between,
                    start: PartialDate {
                        year: 2024,
                        month: Some(1),
                        day: None,
                    },
                    end: Some(PartialDate {
                        year: 2025,
                        month: Some(2),
                        day: None,
                    }),
                }),
                ..Default::default()
            })
            .unwrap();
        let ids: Vec<i64> = between.iter().map(|i| i.id).collect();
        assert!(ids.contains(&id_2024_may));
        assert!(ids.contains(&id_2025_jan));
        assert!(!ids.contains(&id_2023));
        assert!(!ids.contains(&id_2025_jun));
    }
}
