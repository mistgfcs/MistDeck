use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::{ClipboardItem, Context, Focusable, Pixels, Point, Resource, Window, px};

use crate::i18n::Language;
use crate::importer::raw_preview_path_for;
use crate::model::{
    DisplaySettings, ImageRecord, SmartFilter, TagGroupFilter, hsv_to_rgb, is_raw_image_ext,
    rgb_to_hsv,
};

use super::{
    CloseOverlay, GalleryRow, MAX_TILE_SIZE, MIN_TILE_SIZE, ManageDeleteKind, MistDeckApp,
    NextImage, PrevImage, TagPickerMode, ToggleLightbox,
};

impl MistDeckApp {
    pub fn reload_all(&mut self, cx: &mut Context<Self>) {
        self.folders = self.db.list_folders().unwrap_or_default();
        let valid_folder_ids: HashSet<i64> = self.folders.iter().map(|f| f.id).collect();
        let prev_collapsed_len = self.collapsed_groups.len();
        self.collapsed_groups
            .retain(|id| valid_folder_ids.contains(id));
        if self.collapsed_groups.len() != prev_collapsed_len {
            self.persist_collapsed_groups();
        }
        self.tags = self.db.list_tags().unwrap_or_default();
        self.tag_groups = self.db.list_tag_groups().unwrap_or_default();
        self.watch_folders = self.db.list_watch_folders().unwrap_or_default();
        if self.folder_manager_open {
            self.disk_folders = self.db.list_disk_folders().unwrap_or_default();
        }
        self.extensions = self.db.list_extensions().unwrap_or_default();
        self.available_years = self
            .db
            .list_image_years(self.filter.date_field)
            .unwrap_or_default();
        self.stats = self.db.get_library_stats().unwrap_or_default();
        self.reload_images(cx);
    }

    pub fn reload_images(&mut self, cx: &mut Context<Self>) {
        match self.db.query_images(&self.filter) {
            Ok(list) => self.images = list,
            Err(err) => {
                log::error!("query_images failed: {err:#}");
                self.status_message = Some(self.language.fmt_err("読み込みエラー", "Load error", &err));
            }
        }
        let valid_ids: HashSet<i64> = self.images.iter().map(|i| i.id).collect();
        self.selected_ids.retain(|id| valid_ids.contains(id));
        if let Some(lid) = self.lightbox_image_id
            && !valid_ids.contains(&lid)
        {
            self.lightbox_image_id = None;
        }
        self.data_rev = self.data_rev.wrapping_add(1);
        self.sync_inspector_inputs_if_needed(cx);
        cx.notify();
    }

    pub fn primary_selected_id(&self) -> Option<i64> {
        if self.selected_ids.len() == 1 {
            Some(self.selected_ids[0])
        } else {
            None
        }
    }

    pub fn selected_image(&self) -> Option<&ImageRecord> {
        let id = self.primary_selected_id()?;
        self.images.iter().find(|i| i.id == id)
    }

    pub fn sync_inspector_inputs_if_needed(&mut self, cx: &mut Context<Self>) {
        let target_id = self.primary_selected_id();
        if target_id == self.synced_inspector_id {
            return;
        }
        self.synced_inspector_id = target_id;
        self.inspector_group_picker_open = false;
        if self.tag_picker_mode == Some(TagPickerMode::Inspector) {
            self.tag_picker_mode = None;
        }
        if let Some(img) = target_id.and_then(|id| self.images.iter().find(|i| i.id == id)) {
            let title = img.title.clone();
            let url = img.source_url.clone();
            let note = img.annotation.clone();
            self.title_input.update(cx, |inp, cx| inp.set_text(title, cx));
            self.url_input.update(cx, |inp, cx| inp.set_text(url, cx));
            self.note_input.update(cx, |inp, cx| inp.set_text(note, cx));
        }
    }

    pub fn set_smart_filter(&mut self, smart: SmartFilter, cx: &mut Context<Self>) {
        if self.filter.smart != smart {
            self.filter.smart = smart;
            self.selected_ids.clear();
            self.last_clicked_id = None;
            self.pending_card_click = None;
        }
        self.reload_images(cx);
    }

    pub fn set_status(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.status_message = Some(msg.into());
        cx.notify();
    }

    pub fn persist_display_settings(&mut self) {
        let settings = DisplaySettings {
            view_mode: self.view_mode,
            sort: self.filter.sort,
            date_field: self.filter.date_field,
            date_granularity: self.date_granularity,
            tile_size: self.tile_size,
            sidebar_width: self.sidebar_width,
            show_inspector: self.show_inspector,
            hide_subgroups: self.filter.hide_subgroups,
            language: self.language,
        };
        if let Err(err) = self.db.save_display_settings(&settings) {
            log::warn!("failed to save display settings: {err:#}");
        }
    }

    pub fn set_language(&mut self, lang: Language, cx: &mut Context<Self>) {
        if self.language == lang {
            return;
        }
        self.language = lang;
        let s = lang.s();
        self.search_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_search, cx));
        self.folder_filter_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_filter_groups, cx));
        self.tag_filter_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_filter_tags, cx));
        self.new_folder_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_new_group, cx));
        self.add_tag_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_add_tag, cx));
        self.import_new_group_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_import_new_group, cx));
        self.import_tag_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_import_tag, cx));
        self.new_tag_group_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_new_tag_group, cx));
        self.rename_group_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_rename_group, cx));
        self.folder_manager_search_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_filter_folders, cx));
        self.license_search_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_filter_licenses, cx));
        self.camera_group_search_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_filter_groups, cx));
        self.title_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_title, cx));
        self.note_input.update(cx, |inp, cx| inp.set_placeholder(s.ph_note, cx));
        self.status_message = None;
        self.persist_display_settings();
        cx.notify();
    }

    pub fn select_all_images(&mut self, cx: &mut Context<Self>) {
        if self.images.is_empty() {
            return;
        }
        self.selected_ids = self.images.iter().map(|i| i.id).collect();
        self.sync_inspector_inputs_if_needed(cx);
        cx.notify();
    }

    pub fn select_images_batch(
        &mut self,
        ids: &[i64],
        additive: bool,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        let all_selected = ids.iter().all(|id| self.selected_ids.contains(id));
        if all_selected {
            self.selected_ids.retain(|id| !ids.contains(id));
        } else if additive {
            for &id in ids {
                if !self.selected_ids.contains(&id) {
                    self.selected_ids.push(id);
                }
            }
        } else {
            self.selected_ids = ids.to_vec();
        }
        self.last_clicked_id = if self.selected_ids.is_empty() {
            None
        } else {
            ids.last().copied()
        };
        self.sync_inspector_inputs_if_needed(cx);
        cx.notify();
    }

    pub fn select_image(
        &mut self,
        id: i64,
        ctrl: bool,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        if shift && let Some(anchor) = self.last_clicked_id {
            let visual_ids: Vec<i64> = self
                .gallery_rows
                .iter()
                .flat_map(|row| match row {
                    GalleryRow::DateHeader { .. } => &[][..],
                    GalleryRow::ImageRow { indices } => indices.as_slice(),
                })
                .filter_map(|&ix| self.images.get(ix).map(|img| img.id))
                .collect();
            let ordered_ids = if visual_ids.contains(&anchor) && visual_ids.contains(&id) {
                visual_ids
            } else {
                self.images.iter().map(|i| i.id).collect()
            };
            let a_pos = ordered_ids.iter().position(|&x| x == anchor);
            let b_pos = ordered_ids.iter().position(|&x| x == id);
            if let (Some(a), Some(b)) = (a_pos, b_pos) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                self.selected_ids = ordered_ids[lo..=hi].to_vec();
            } else {
                self.selected_ids = vec![id];
            }
        } else if ctrl {
            if let Some(pos) = self.selected_ids.iter().position(|&x| x == id) {
                self.selected_ids.remove(pos);
            } else {
                self.selected_ids.push(id);
            }
            self.last_clicked_id = Some(id);
        } else {
            self.selected_ids = vec![id];
            self.last_clicked_id = Some(id);
        }
        self.sync_inspector_inputs_if_needed(cx);
        cx.notify();
    }

    pub fn create_folder(&mut self, name: &str, parent_id: Option<i64>, cx: &mut Context<Self>) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.creating_folder_parent = None;
            cx.notify();
            return;
        }
        match self.db.create_folder(trimmed, parent_id) {
            Ok(_) => {
                self.creating_folder_parent = None;
                self.new_folder_input.update(cx, |inp, cx| inp.set_text("", cx));
                self.status_message = Some(self.language.fmt_created_group(trimmed));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("グループ作成エラー", "Failed to create group", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn delete_folder(&mut self, folder_id: i64, cx: &mut Context<Self>) {
        if let Err(err) = self.db.delete_folder(folder_id) {
            let msg = self.language.fmt_err("グループ削除エラー", "Failed to delete group", &err);
            self.set_status(msg, cx);
            return;
        }
        if self.filter.smart == SmartFilter::Folder(folder_id) {
            self.filter.smart = SmartFilter::All;
            self.selected_ids.clear();
            self.last_clicked_id = None;
            self.pending_card_click = None;
        }
        self.status_message = Some(self.language.s().st_group_deleted.to_string());
        self.reload_all(cx);
    }

    pub fn confirm_delete_group(&mut self, cx: &mut Context<Self>) {
        if let Some(gid) = self.confirm_delete_group_id.take() {
            self.delete_folder(gid, cx);
        }
    }

    pub fn request_delete_tag(&mut self, tag_id: i64, cx: &mut Context<Self>) {
        let count = self
            .tags
            .iter()
            .find(|t| t.id == tag_id)
            .map(|t| t.image_count)
            .unwrap_or(0);
        if count == 0 {
            self.delete_tag_now(tag_id, cx);
        } else {
            self.confirm_delete_tag_id = Some(tag_id);
            cx.notify();
        }
    }

    pub fn delete_tag_now(&mut self, tag_id: i64, cx: &mut Context<Self>) {
        let name = self
            .tags
            .iter()
            .find(|t| t.id == tag_id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| self.language.s().tag_fallback.to_string());
        if let Err(err) = self.db.delete_tag(tag_id) {
            let msg = self.language.fmt_err("タグ削除エラー", "Failed to delete tag", &err);
            self.set_status(msg, cx);
            return;
        }
        self.filter.tag_ids.retain(|&id| id != tag_id);
        self.status_message = Some(self.language.fmt_deleted_tag(&name));
        self.reload_all(cx);
    }

    pub fn confirm_delete_tag(&mut self, cx: &mut Context<Self>) {
        if let Some(tid) = self.confirm_delete_tag_id.take() {
            self.delete_tag_now(tid, cx);
        }
    }

    pub fn create_tag_group(&mut self, name: &str, cx: &mut Context<Self>) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.creating_tag_group = false;
            cx.notify();
            return;
        }
        match self.db.create_tag_group(trimmed) {
            Ok(gid) => {
                self.creating_tag_group = false;
                self.new_tag_group_input
                    .update(cx, |inp, cx| inp.set_text("", cx));
                self.selected_tag_group_filter = TagGroupFilter::Group(gid);
                self.status_message = Some(self.language.fmt_created_tag_group(trimmed));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("タググループ作成エラー", "Failed to create tag group", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn delete_tag_group(&mut self, group_id: i64, cx: &mut Context<Self>) {
        if let Err(err) = self.db.delete_tag_group(group_id) {
            let msg = self.language.fmt_err("タググループ削除エラー", "Failed to delete tag group", &err);
            self.set_status(msg, cx);
            return;
        }
        if self.selected_tag_group_filter == TagGroupFilter::Group(group_id) {
            self.selected_tag_group_filter = TagGroupFilter::All;
        }
        self.status_message = Some(self.language.s().st_tag_group_deleted.to_string());
        self.reload_all(cx);
    }

    pub fn set_tag_group(&mut self, tag_id: i64, group_id: Option<i64>, cx: &mut Context<Self>) {
        if let Err(err) = self.db.set_tag_group(tag_id, group_id) {
            let msg = self.language.fmt_err("タググループ変更エラー", "Failed to update tag group", &err);
            self.set_status(msg, cx);
            return;
        }
        self.assigning_tag_group_id = None;
        self.reload_all(cx);
    }

    pub fn open_rename_group_dialog(
        &mut self,
        group_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current_name = self
            .folders
            .iter()
            .find(|f| f.id == group_id)
            .map(|f| f.name.clone())
            .unwrap_or_default();
        self.renaming_group_id = Some(group_id);
        self.rename_group_input.update(cx, |inp, cx| {
            inp.set_text(current_name, cx);
            window.focus(&inp.focus_handle(cx), cx);
        });
        cx.notify();
    }

    pub fn confirm_rename_group(&mut self, cx: &mut Context<Self>) {
        let Some(gid) = self.renaming_group_id else {
            return;
        };
        let new_name = self.rename_group_input.read(cx).text().trim().to_string();
        if new_name.is_empty() {
            self.renaming_group_id = None;
            cx.notify();
            return;
        }
        match self.db.rename_folder(gid, &new_name) {
            Ok(()) => {
                self.renaming_group_id = None;
                self.status_message = Some(self.language.fmt_renamed_group(&new_name));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("名前変更エラー", "Failed to rename group", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn open_folder_manager(&mut self, cx: &mut Context<Self>) {
        self.disk_folders = self.db.list_disk_folders().unwrap_or_default();
        self.selected_disk_folders.clear();
        self.selected_manage_group_ids.clear();
        self.folder_manager_query.clear();
        self.folder_manager_search_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        self.folder_manager_open = true;
        cx.notify();
    }

    pub fn confirm_manage_delete(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.manage_delete_confirm.take() else {
            return;
        };
        match kind {
            ManageDeleteKind::DiskFolders(paths) => {
                match self.db.remove_images_in_disk_folders(&paths) {
                    Ok(count) => {
                        self.selected_disk_folders.clear();
                        self.selected_ids.clear();
                        self.synced_inspector_id = None;
                        self.status_message = Some(
                            self.language.fmt_deleted_disk_folders(paths.len(), count),
                        );
                        self.reload_all(cx);
                    }
                    Err(err) => {
                        let msg = self.language.fmt_err("一括削除エラー", "Batch removal error", &err);
                        self.set_status(msg, cx);
                    }
                }
            }
            ManageDeleteKind::MissingImages(_) => match self.db.remove_missing_images() {
                Ok(count) => {
                    self.selected_ids.clear();
                    self.synced_inspector_id = None;
                    self.status_message = Some(self.language.fmt_deleted_missing(count));
                    self.reload_all(cx);
                }
                Err(err) => {
                    let msg = self.language.fmt_err("リンク切れ削除エラー", "Failed to remove missing items", &err);
                    self.set_status(msg, cx);
                }
            },
            ManageDeleteKind::Groups(ids) => match self.db.delete_folders_batch(&ids) {
                Ok(()) => {
                    if let SmartFilter::Folder(cur) = self.filter.smart
                        && ids.contains(&cur)
                    {
                        self.filter.smart = SmartFilter::All;
                        self.selected_ids.clear();
                    }
                    self.selected_manage_group_ids.clear();
                    self.status_message = Some(self.language.fmt_deleted_groups_batch(ids.len()));
                    self.reload_all(cx);
                }
                Err(err) => {
                    let msg = self.language.fmt_err("グループ一括削除エラー", "Failed to delete groups", &err);
                    self.set_status(msg, cx);
                }
            },
        }
    }

    pub fn reveal_folder_in_explorer(&self, dir_path: &str) {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer").arg(dir_path).spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(dir_path).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(dir_path).spawn();
        }
    }

    pub fn move_folder_at(
        &mut self,
        folder_id: i64,
        new_parent_id: Option<i64>,
        before_folder_id: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if new_parent_id == Some(folder_id) || before_folder_id == Some(folder_id) {
            return;
        }
        match self
            .db
            .move_folder_at(folder_id, new_parent_id, before_folder_id)
        {
            Ok(()) => {
                if let Some(pid) = new_parent_id
                    && self.collapsed_groups.remove(&pid)
                {
                    self.persist_collapsed_groups();
                }
                let s = self.language.s();
                let target_label = match new_parent_id {
                    Some(pid) => self
                        .folders
                        .iter()
                        .find(|f| f.id == pid)
                        .map_or(s.group_fallback, |f| f.name.as_str())
                        .to_string(),
                    None => s.root_level.to_string(),
                };
                self.status_message = Some(self.language.fmt_moved_group(&target_label));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("グループ移動エラー", "Failed to move group", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn assign_images_to_folder(
        &mut self,
        image_ids: &[i64],
        folder_id: i64,
        cx: &mut Context<Self>,
    ) {
        if image_ids.is_empty() {
            return;
        }
        match self.db.assign_images_to_folder(image_ids, folder_id) {
            Ok(()) => {
                let folder_name = self
                    .folders
                    .iter()
                    .find(|f| f.id == folder_id)
                    .map(|f| f.name.as_str())
                    .unwrap_or(self.language.s().group_fallback);
                self.status_message = Some(self.language.fmt_assigned_images(image_ids.len(), folder_name));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("グループ追加エラー", "Failed to add to group", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn remove_image_from_folder(
        &mut self,
        image_id: i64,
        folder_id: i64,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = self.db.remove_image_from_folder(image_id, folder_id) {
            let msg = self.language.fmt_err("グループ解除エラー", "Failed to remove from group", &err);
            self.set_status(msg, cx);
            return;
        }
        self.reload_all(cx);
    }

    pub fn remove_selected_from_folder(&mut self, folder_id: i64, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let ids = self.selected_ids.clone();
        let folder_name = self
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| self.language.s().group_fallback.to_string());
        match self.db.remove_images_from_folder_tree(&ids, folder_id) {
            Ok(()) => {
                self.status_message =
                    Some(self.language.fmt_removed_images_from_folder(ids.len(), &folder_name));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("グループ解除エラー", "Failed to remove from group", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn add_tag_to_selected(&mut self, tag_name: &str, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let ids = self.selected_ids.clone();
        match self.db.add_tag_to_images(&ids, tag_name) {
            Ok(_) => {
                self.status_message = Some(self.language.fmt_added_tag(tag_name));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("タグ追加エラー", "Failed to add tag", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn remove_tag_from_image(
        &mut self,
        image_id: i64,
        tag_id: i64,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = self.db.remove_tag_from_image(image_id, tag_id) {
            let msg = self.language.fmt_err("タグ削除エラー", "Failed to remove tag", &err);
            self.set_status(msg, cx);
            return;
        }
        self.reload_all(cx);
    }

    pub fn set_selected_rating(&mut self, rating: u8, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        let ids = self.selected_ids.clone();
        if let Err(err) = self.db.set_rating(&ids, rating) {
            let msg = self.language.fmt_err("評価更新エラー", "Failed to update rating", &err);
            self.set_status(msg, cx);
            return;
        }
        self.stats = self.db.get_library_stats().unwrap_or_default();
        self.reload_images(cx);
    }

    pub fn save_inspector_fields(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.primary_selected_id() else {
            return;
        };
        let title = self.title_input.read(cx).text().to_string();
        let url = self.url_input.read(cx).text().to_string();
        let note = self.note_input.read(cx).text().to_string();
        let _ = self.db.update_title(id, &title);
        let _ = self.db.update_source_url(id, &url);
        let _ = self.db.update_annotation(id, &note);
        self.status_message = Some(self.language.s().st_meta_saved.to_string());
        self.reload_images(cx);
    }

    pub fn persist_collapsed_groups(&mut self) {
        if let Err(err) = self.db.save_collapsed_groups(&self.collapsed_groups) {
            log::warn!("failed to save collapsed groups: {err:#}");
        }
    }

    pub fn toggle_group_collapse(&mut self, group_id: i64, cx: &mut Context<Self>) {
        if !self.collapsed_groups.remove(&group_id) {
            self.collapsed_groups.insert(group_id);
        }
        self.persist_collapsed_groups();
        cx.notify();
    }

    pub fn open_color_picker(&mut self, cx: &mut Context<Self>) {
        self.color_picker_open = !self.color_picker_open;
        if self.color_picker_open {
            self.menu_open = false;
            self.display_menu_open = false;
            self.date_filter_open = false;
            self.tag_picker_mode = None;
            self.card_context_menu = None;
            self.group_context_menu = None;
            let (r, g, b) = if let Some((r, g, b)) = self.filter.color_filter {
                let (h, s, v) = rgb_to_hsv(r, g, b);
                self.picker_hue = h;
                self.picker_sat = s;
                self.picker_val = v;
                (r, g, b)
            } else {
                hsv_to_rgb(self.picker_hue, self.picker_sat, self.picker_val)
            };
            let hex = format!("#{r:02X}{g:02X}{b:02X}");
            self.picker_hex_input
                .update(cx, |inp, cx| inp.set_text(hex, cx));
        }
        cx.notify();
    }

    pub fn update_picker_sv_from_pos(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let bounds = self.picker_sv_bounds.get();
        if bounds.size.width <= px(1.0) || bounds.size.height <= px(1.0) {
            return;
        }
        self.picker_sat = ((pos.x - bounds.left()) / bounds.size.width).clamp(0.0, 1.0);
        self.picker_val = (1.0 - (pos.y - bounds.top()) / bounds.size.height).clamp(0.0, 1.0);
        self.apply_picker_color(cx);
    }

    pub fn update_picker_hue_from_x(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.picker_hue_bounds.get();
        if bounds.size.width <= px(1.0) {
            return;
        }
        let ratio = ((x - bounds.left()) / bounds.size.width).clamp(0.0, 1.0);
        self.picker_hue = (ratio * 360.0).min(359.9);
        self.apply_picker_color(cx);
    }

    fn apply_picker_color(&mut self, cx: &mut Context<Self>) {
        let (r, g, b) = hsv_to_rgb(self.picker_hue, self.picker_sat, self.picker_val);
        let hex = format!("#{r:02X}{g:02X}{b:02X}");
        self.picker_hex_input
            .update(cx, |inp, cx| inp.set_text(hex, cx));
        self.filter.color_filter = Some((r, g, b));
        self.reload_images(cx);
    }

    pub fn request_delete_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.card_context_menu = None;
        self.group_context_menu = None;
        self.menu_open = false;
        self.display_menu_open = false;
        self.color_picker_open = false;
        self.confirm_delete_ids = Some(self.selected_ids.clone());
        cx.notify();
    }

    pub fn confirm_delete_from_library(&mut self, cx: &mut Context<Self>) {
        let Some(ids) = self.confirm_delete_ids.take() else {
            return;
        };
        if ids.is_empty() {
            cx.notify();
            return;
        }
        match self.db.remove_images_from_library(&ids) {
            Ok(()) => {
                self.selected_ids.clear();
                self.synced_inspector_id = None;
                self.card_context_menu = None;
                self.status_message = Some(self.language.fmt_deleted_images(ids.len()));
                self.reload_all(cx);
            }
            Err(err) => {
                let msg = self.language.fmt_err("削除エラー", "Delete error", &err);
                self.set_status(msg, cx);
            }
        }
    }

    pub fn reveal_in_explorer(&self, path: &str) {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{path}"))
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open")
                .args(["-R", path])
                .spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Some(parent) = std::path::Path::new(path).parent() {
                let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
            }
        }
    }

    pub fn open_with_program(&self, path: &str) {
        #[cfg(windows)]
        {
            let open_with = PathBuf::from(r"C:\Windows\System32\OpenWith.exe");
            if open_with.exists() {
                let _ = std::process::Command::new(open_with).arg(path).spawn();
            } else {
                let _ = std::process::Command::new("rundll32.exe")
                    .args(["shell32.dll,OpenAs_RunDLL", path])
                    .spawn();
            }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(path).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        }
    }

    pub fn copy_text_to_clipboard(&mut self, text: String, label: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let msg = self.language.fmt_copied(label);
        self.set_status(msg, cx);
    }

    pub fn toggle_date_collapse(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.collapsed_dates.remove(key) {
            self.collapsed_dates.insert(key.to_string());
        }
        self.collapsed_rev = self.collapsed_rev.wrapping_add(1);
        cx.notify();
    }

    pub fn set_tile_size_from_x(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.tile_slider_bounds.get();
        if bounds.size.width <= px(1.0) {
            return;
        }
        let ratio = ((x - bounds.left()) / bounds.size.width).clamp(0.0, 1.0);
        let next = (MIN_TILE_SIZE + ratio * (MAX_TILE_SIZE - MIN_TILE_SIZE)).round();
        if (next - self.tile_size).abs() >= 0.5 {
            self.tile_size = next;
            cx.notify();
        }
    }

    pub fn lightbox_image_path(&self, rec: &ImageRecord) -> PathBuf {
        if is_raw_image_ext(&rec.ext) {
            let preview = raw_preview_path_for(
                &rec.file_path,
                rec.modified_at,
                &self.paths.thumb_dir,
            );
            if preview.exists() {
                return preview;
            }
            if let Some(tp) = rec
                .thumb_path
                .as_deref()
                .filter(|p| std::path::Path::new(p).exists())
            {
                return PathBuf::from(tp);
            }
        }
        PathBuf::from(&rec.file_path)
    }

    pub fn preload_lightbox_neighbors(&self, center_id: i64, cx: &mut Context<Self>) {
        let len = self.images.len();
        if len == 0 {
            return;
        }
        let Some(pos) = self.images.iter().position(|i| i.id == center_id) else {
            return;
        };
        let mut to_preload = vec![pos];
        if len > 1 {
            to_preload.push((pos + 1) % len);
        }
        if len > 2 {
            to_preload.push((pos + len - 1) % len);
        }
        let resources: Vec<Resource> = to_preload
            .into_iter()
            .map(|ix| Resource::Path(self.lightbox_image_path(&self.images[ix]).into()))
            .collect();
        self.lightbox_cache.update(cx, |cache, cx| {
            for res in &resources {
                cache.preload(res, cx);
            }
        });
    }

    pub fn open_lightbox(&mut self, id: i64, cx: &mut Context<Self>) {
        self.lightbox_image_id = Some(id);
        self.lightbox_zoom = 1.0;
        self.lightbox_pan = (0.0, 0.0);
        self.lightbox_dragging = false;
        self.lightbox_drag_last_pos = None;
        if !self.selected_ids.contains(&id) {
            self.selected_ids = vec![id];
            self.sync_inspector_inputs_if_needed(cx);
        }
        self.preload_lightbox_neighbors(id, cx);
        cx.notify();
    }

    pub fn close_lightbox(&mut self, cx: &mut Context<Self>) {
        self.lightbox_image_id = None;
        self.lightbox_zoom = 1.0;
        self.lightbox_pan = (0.0, 0.0);
        self.lightbox_dragging = false;
        self.lightbox_drag_last_pos = None;
        cx.notify();
    }

    pub fn navigate_lightbox(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(cur_id) = self.lightbox_image_id else {
            return;
        };
        if self.images.is_empty() {
            return;
        }
        let cur_idx = self.images.iter().position(|i| i.id == cur_id).unwrap_or(0);
        let len = self.images.len() as isize;
        let next_idx = (cur_idx as isize + delta).rem_euclid(len) as usize;
        let next_id = self.images[next_idx].id;
        self.lightbox_image_id = Some(next_id);
        self.selected_ids = vec![next_id];
        self.last_clicked_id = Some(next_id);
        self.lightbox_zoom = 1.0;
        self.lightbox_pan = (0.0, 0.0);
        self.lightbox_dragging = false;
        self.lightbox_drag_last_pos = None;
        self.sync_inspector_inputs_if_needed(cx);
        self.preload_lightbox_neighbors(next_id, cx);
        cx.notify();
    }

    pub fn folder_name_map(&self) -> HashMap<i64, String> {
        self.folders.iter().map(|f| (f.id, f.name.clone())).collect()
    }

    pub fn tag_name_map(&self) -> HashMap<i64, String> {
        self.tags.iter().map(|t| (t.id, t.name.clone())).collect()
    }

    pub(super) fn on_toggle_lightbox(&mut self, _: &ToggleLightbox, _window: &mut Window, cx: &mut Context<Self>) {
        if self.lightbox_image_id.is_some() {
            self.close_lightbox(cx);
        } else if let Some(id) = self.selected_ids.first().copied() {
            self.open_lightbox(id, cx);
        }
    }

    pub(super) fn on_close_overlay(&mut self, _: &CloseOverlay, _window: &mut Window, cx: &mut Context<Self>) {
        if self.update_dialog_open {
            if !self.is_update_busy() {
                self.update_dialog_open = false;
                cx.notify();
            }
        } else if self.licenses_dialog_open {
            self.licenses_dialog_open = false;
            cx.notify();
        } else if self.manage_delete_confirm.is_some() {
            self.manage_delete_confirm = None;
            cx.notify();
        } else if self.renaming_group_id.is_some() {
            self.renaming_group_id = None;
            cx.notify();
        } else if self.folder_import_dialog.is_some() {
            self.folder_import_dialog = None;
            cx.notify();
        } else if self.camera_group_picker_open {
            self.camera_group_picker_open = false;
            cx.notify();
        } else if self.auto_import_dialog_open {
            self.auto_import_dialog_open = false;
            cx.notify();
        } else if self.folder_manager_open {
            self.folder_manager_open = false;
            cx.notify();
        } else if self.confirm_delete_ids.is_some() {
            self.confirm_delete_ids = None;
            cx.notify();
        } else if self.confirm_delete_tag_id.is_some() {
            self.confirm_delete_tag_id = None;
            cx.notify();
        } else if self.confirm_delete_group_id.is_some() {
            self.confirm_delete_group_id = None;
            cx.notify();
        } else if self.marquee_drag.is_some() {
            self.marquee_drag = None;
            cx.notify();
        } else if self.group_context_menu.is_some() {
            self.group_context_menu = None;
            cx.notify();
        } else if self.card_context_menu.is_some() {
            self.card_context_menu = None;
            cx.notify();
        } else if self.tag_picker_mode.is_some() {
            self.tag_picker_mode = None;
            cx.notify();
        } else if self.color_picker_open {
            self.color_picker_open = false;
            cx.notify();
        } else if self.date_filter_open {
            self.date_filter_open = false;
            cx.notify();
        } else if self.menu_open {
            self.menu_open = false;
            cx.notify();
        } else if self.display_menu_open {
            self.display_menu_open = false;
            cx.notify();
        } else if self.inspector_group_picker_open {
            self.inspector_group_picker_open = false;
            cx.notify();
        } else if self.lightbox_image_id.is_some() {
            self.close_lightbox(cx);
        } else if self.creating_folder_parent.is_some() {
            self.creating_folder_parent = None;
            cx.notify();
        }
    }

    pub(super) fn on_prev_image(&mut self, _: &PrevImage, _window: &mut Window, cx: &mut Context<Self>) {
        if self.lightbox_image_id.is_some() {
            self.navigate_lightbox(-1, cx);
        }
    }

    pub(super) fn on_next_image(&mut self, _: &NextImage, _window: &mut Window, cx: &mut Context<Self>) {
        if self.lightbox_image_id.is_some() {
            self.navigate_lightbox(1, cx);
        }
    }
}
