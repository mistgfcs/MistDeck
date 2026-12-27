use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use gpui::Context;

use crate::auto_import::{AutoImportEvent, spawn_auto_import_monitor};
use crate::importer::{
    ImportPhase, ImportUpdate, spawn_exif_backfill_job, spawn_import_job, spawn_link_verify_job,
    spawn_raw_dims_backfill_job,
};
use crate::model::SmartFilter;

use super::{FolderImportDialog, MistDeckApp};

impl MistDeckApp {
    pub fn start_auto_import_monitor(&mut self, cx: &mut Context<Self>) {
        let (wake_tx, rx) = spawn_auto_import_monitor(self.paths.db_path.clone());
        self.auto_import_wake_tx = Some(wake_tx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let mut events = Vec::new();
                let mut disconnected = false;
                loop {
                    match rx.try_recv() {
                        Ok(evt) => events.push(evt),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }
                if !events.is_empty() {
                    let ok = this.update(cx, |app, cx| {
                        for evt in events {
                            match evt {
                                AutoImportEvent::WatchNewFiles {
                                    paths,
                                    target_folder_id,
                                    folder_label,
                                } => {
                                    app.status_message = Some(
                                        app.language.fmt_watch_auto_import(
                                            &folder_label,
                                            paths.len(),
                                        ),
                                    );
                                    app.start_import_with_options(
                                        paths,
                                        target_folder_id,
                                        Vec::new(),
                                        cx,
                                    );
                                }
                                AutoImportEvent::CameraMoved {
                                    paths,
                                    target_folder_id,
                                    drive_label,
                                    errors,
                                } => {
                                    if !paths.is_empty() {
                                        app.status_message = Some(
                                            app.language.fmt_camera_moved(
                                                &drive_label,
                                                paths.len(),
                                            ),
                                        );
                                        app.start_import_with_options(
                                            paths,
                                            target_folder_id,
                                            Vec::new(),
                                            cx,
                                        );
                                    } else if errors > 0 {
                                        let msg = app
                                            .language
                                            .fmt_camera_move_errors(&drive_label, errors);
                                        app.set_status(msg, cx);
                                    }
                                }
                            }
                        }
                    });
                    if ok.is_err() {
                        break;
                    }
                }
                if disconnected {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn wake_auto_import_monitor(&self) {
        if let Some(tx) = &self.auto_import_wake_tx {
            let _ = tx.send(());
        }
    }

    pub fn start_link_verify_on_startup(&self, cx: &mut Context<Self>) {
        if self.stats.total == 0 {
            return;
        }
        let rx = spawn_link_verify_job(self.paths.db_path.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                match rx.try_recv() {
                    Ok((newly_missing, restored)) => {
                        if newly_missing > 0 || restored > 0 {
                            let _ = this.update(cx, |app, cx| {
                                app.reload_all(cx);
                            });
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
        })
        .detach();
    }

    pub fn start_raw_dims_backfill_if_needed(&self, cx: &mut Context<Self>) {
        let has_pending = self
            .db
            .list_unverified_raw_images()
            .is_ok_and(|rows| !rows.is_empty());
        if !has_pending {
            return;
        }
        let rx = spawn_raw_dims_backfill_job(self.paths.db_path.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                match rx.try_recv() {
                    Ok(updated_count) => {
                        if updated_count > 0 {
                            let _ = this.update(cx, |app, cx| {
                                app.reload_images(cx);
                            });
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
        })
        .detach();
    }

    pub fn start_exif_backfill_if_needed(&self, cx: &mut Context<Self>) {
        let has_unscanned = self
            .db
            .list_unscanned_exif_images()
            .is_ok_and(|rows| !rows.is_empty());
        if !has_unscanned {
            return;
        }
        let rx = spawn_exif_backfill_job(self.paths.db_path.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                match rx.try_recv() {
                    Ok(found_count) => {
                        if found_count > 0 {
                            let _ = this.update(cx, |app, cx| {
                                app.reload_images(cx);
                            });
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
        })
        .detach();
    }

    pub fn start_import(&mut self, inputs: Vec<PathBuf>, cx: &mut Context<Self>) {
        let target_folder_id = match self.filter.smart {
            SmartFilter::Folder(fid) => Some(fid),
            _ => None,
        };
        self.start_import_with_options(inputs, target_folder_id, Vec::new(), cx);
    }

    pub fn start_import_with_options(
        &mut self,
        inputs: Vec<PathBuf>,
        target_folder_id: Option<i64>,
        target_tags: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if inputs.is_empty() {
            return;
        }
        let rx = spawn_import_job(
            inputs,
            self.paths.db_path.clone(),
            self.paths.thumb_dir.clone(),
            target_folder_id,
            target_tags,
        );
        self.import_status = Some(ImportUpdate {
            phase: ImportPhase::Scanning,
            processed: 0,
            total: 0,
            imported: 0,
            errors: 0,
            done: false,
        });
        self.status_message = Some(self.language.s().st_scanning.to_string());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let mut last_phase = ImportPhase::Scanning;
            let mut last_processed = usize::MAX;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;

                let mut latest: Option<ImportUpdate> = None;
                let mut disconnected = false;
                loop {
                    match rx.try_recv() {
                        Ok(upd) => latest = Some(upd),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }

                if let Some(upd) = latest {
                    let entered_thumbnails =
                        upd.phase == ImportPhase::Thumbnails && last_phase != ImportPhase::Thumbnails;
                    let progressed = upd.processed != last_processed;
                    let should_reload = upd.done || entered_thumbnails || progressed;
                    last_phase = upd.phase;
                    last_processed = upd.processed;

                    let done = upd.done;
                    let ok = this.update(cx, |app, cx| {
                        if done {
                            app.import_status = None;
                            if upd.total == 0 && upd.imported == 0 {
                                app.status_message =
                                    Some(app.language.s().st_no_supported_images.to_string());
                            } else {
                                app.status_message = Some(
                                    app.language.fmt_status_import_done(upd.imported, upd.errors),
                                );
                            }
                            app.reload_all(cx);
                        } else {
                            app.import_status = Some(upd);
                            if should_reload {
                                app.reload_all(cx);
                            } else {
                                cx.notify();
                            }
                        }
                    });
                    if ok.is_err() || done {
                        break;
                    }
                }

                if disconnected {
                    let _ = this.update(cx, |app, cx| {
                        app.import_status = None;
                        app.reload_all(cx);
                    });
                    break;
                }
            }
        })
        .detach();
    }

    pub fn open_folder_import_dialog(&mut self, cx: &mut Context<Self>) {
        let title = self.language.s().dlg_pick_import_folder;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title(title)
                .pick_folder();
            let _ = tx.send(picked);
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                match rx.try_recv() {
                    Ok(Some(folder)) => {
                        let _ = this.update(cx, |app, cx| {
                            app.open_folder_import_options(folder, cx);
                        });
                        break;
                    }
                    Ok(None) | Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        })
        .detach();
    }

    pub fn open_folder_import_options(&mut self, folder_path: PathBuf, cx: &mut Context<Self>) {
        let default_folder_id = match self.filter.smart {
            SmartFilter::Folder(fid) => Some(fid),
            _ => None,
        };
        self.import_new_group_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        self.import_tag_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        self.import_tag_query.clear();
        self.folder_import_dialog = Some(FolderImportDialog {
            folder_path,
            target_folder_id: default_folder_id,
            tag_names: Vec::new(),
        });
        cx.notify();
    }

    pub fn confirm_folder_import(&mut self, cx: &mut Context<Self>) {
        let Some(mut dialog) = self.folder_import_dialog.take() else {
            return;
        };
        let new_group_name = self.import_new_group_input.read(cx).text().trim().to_string();
        let target_folder_id = if !new_group_name.is_empty() {
            match self.db.create_folder(&new_group_name, None) {
                Ok(gid) => Some(gid),
                Err(err) => {
                    let msg = self.language.fmt_err("グループ作成エラー", "Failed to create group", &err);
                    self.set_status(msg, cx);
                    return;
                }
            }
        } else {
            dialog.target_folder_id
        };

        let pending_tag = self.import_tag_input.read(cx).text().trim().to_string();
        if !pending_tag.is_empty() && !dialog.tag_names.iter().any(|t| t == &pending_tag) {
            dialog.tag_names.push(pending_tag);
        }

        self.import_new_group_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        self.import_tag_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        self.import_tag_query.clear();
        self.start_import_with_options(
            vec![dialog.folder_path],
            target_folder_id,
            dialog.tag_names,
            cx,
        );
    }

    pub fn open_files_import_dialog(&mut self, cx: &mut Context<Self>) {
        let title = self.language.s().dlg_pick_import_files;
        let filter_label = self.language.s().dlg_image_files_filter;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title(title)
                .add_filter(
                    filter_label,
                    &[
                        "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "ico", "tga",
                        "qoi", "arw", "cr2", "cr3", "crm", "crw", "dng", "erf", "iiq", "kdc",
                        "mef", "mos", "mrw", "nef", "nrw", "orf", "ori", "pef", "raf", "raw",
                        "rw2", "rwl", "srw", "3fr", "fff", "x3f",
                    ],
                )
                .pick_files();
            let _ = tx.send(picked.unwrap_or_default());
        });
        self.poll_dialog_result(rx, cx);
    }

    fn poll_dialog_result(&mut self, rx: mpsc::Receiver<Vec<PathBuf>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                match rx.try_recv() {
                    Ok(paths) => {
                        if !paths.is_empty() {
                            let _ = this.update(cx, |app, cx| {
                                app.start_import(paths, cx);
                            });
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
        })
        .detach();
    }

    pub fn verify_missing_files(&mut self, cx: &mut Context<Self>) {
        match self.db.verify_missing_files() {
            Ok((missing, restored)) => {
                self.status_message = Some(self.language.fmt_verify_result(missing, restored));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("リンク確認エラー", "Link check error", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn open_auto_import_dialog(&mut self, cx: &mut Context<Self>) {
        self.watch_folders = self.db.list_watch_folders().unwrap_or_default();
        self.auto_import_dialog_open = true;
        cx.notify();
    }

    pub fn add_watch_folders_batch(&mut self, paths: &[String], cx: &mut Context<Self>) {
        let mut added = 0usize;
        for p in paths {
            if self.db.add_watch_folder(p, None).is_ok() {
                added += 1;
            }
        }
        if added > 0 {
            self.status_message = Some(self.language.fmt_added_watch_folders(added));
            self.reload_all(cx);
            self.wake_auto_import_monitor();
        }
    }

    pub fn open_add_watch_folder_dialog(&mut self, cx: &mut Context<Self>) {
        let title = self.language.s().dlg_pick_watch_folder;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title(title)
                .pick_folder();
            let _ = tx.send(picked);
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                match rx.try_recv() {
                    Ok(Some(folder)) => {
                        let _ = this.update(cx, |app, cx| {
                            let s = folder.to_string_lossy().to_string();
                            if let Err(err) = app.db.add_watch_folder(&s, None) {
                                let msg = app.language.fmt_err("監視追加エラー", "Failed to add watch folder", &err);
                                app.set_status(msg, cx);
                            } else {
                                app.status_message =
                                    Some(app.language.s().st_watch_added.to_string());
                                app.reload_all(cx);
                                app.wake_auto_import_monitor();
                            }
                        });
                        break;
                    }
                    Ok(None) | Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        })
        .detach();
    }

    pub fn toggle_watch_folder(&mut self, id: i64, enabled: bool, cx: &mut Context<Self>) {
        if let Err(err) = self.db.set_watch_folder_enabled(id, enabled) {
            let msg = self.language.fmt_err("監視更新エラー", "Failed to update watch folder", &err);
            self.set_status(msg, cx);
            return;
        }
        self.watch_folders = self.db.list_watch_folders().unwrap_or_default();
        if enabled {
            self.wake_auto_import_monitor();
        }
        cx.notify();
    }

    pub fn set_watch_folder_target(
        &mut self,
        id: i64,
        target: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = self.db.set_watch_folder_target(id, target) {
            let msg = self.language.fmt_err("監視グループ更新エラー", "Failed to update watch group", &err);
            self.set_status(msg, cx);
            return;
        }
        self.watch_folders = self.db.list_watch_folders().unwrap_or_default();
        cx.notify();
    }

    pub fn remove_watch_folder(&mut self, id: i64, cx: &mut Context<Self>) {
        if let Err(err) = self.db.remove_watch_folder(id) {
            let msg = self.language.fmt_err("監視削除エラー", "Failed to remove watch folder", &err);
            self.set_status(msg, cx);
            return;
        }
        self.watch_folders = self.db.list_watch_folders().unwrap_or_default();
        cx.notify();
    }

    pub fn persist_camera_sync_settings(&mut self) {
        if let Err(err) = self.db.save_camera_sync_settings(&self.camera_sync) {
            log::warn!("failed to save camera sync settings: {err:#}");
        }
    }

    pub fn open_camera_dest_dialog(&mut self, cx: &mut Context<Self>) {
        let title = self.language.s().dlg_pick_camera_dest;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title(title)
                .pick_folder();
            let _ = tx.send(picked);
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                match rx.try_recv() {
                    Ok(Some(folder)) => {
                        let _ = this.update(cx, |app, cx| {
                            app.camera_sync.dest_dir = folder.to_string_lossy().to_string();
                            app.persist_camera_sync_settings();
                            app.wake_auto_import_monitor();
                            cx.notify();
                        });
                        break;
                    }
                    Ok(None) | Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        })
        .detach();
    }
}
