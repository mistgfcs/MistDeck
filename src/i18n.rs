#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    Ja,
    En,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::Ja, Language::En];

    pub fn as_str(self) -> &'static str {
        match self {
            Language::Ja => "ja",
            Language::En => "en",
        }
    }

    pub fn from_str_key(s: &str) -> Option<Self> {
        match s {
            "ja" => Some(Language::Ja),
            "en" => Some(Language::En),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Language::Ja => "日本語",
            Language::En => "English",
        }
    }

    pub fn s(self) -> &'static Strings {
        match self {
            Language::Ja => &STRINGS_JA,
            Language::En => &STRINGS_EN,
        }
    }

    pub fn fmt_items_count(self, count: usize) -> String {
        match self {
            Language::Ja => format!("{count} 件"),
            Language::En => {
                if count == 1 {
                    "1 item".to_string()
                } else {
                    format!("{count} items")
                }
            }
        }
    }

    pub fn fmt_move_images(self, count: usize) -> String {
        match self {
            Language::Ja => format!("{count} 枚の画像を移動"),
            Language::En => {
                if count == 1 {
                    "Move 1 image".to_string()
                } else {
                    format!("Move {count} images")
                }
            }
        }
    }

    pub fn fmt_drag_group(self, name: &str) -> String {
        match self {
            Language::Ja => format!("グループ: {name}"),
            Language::En => format!("Group: {name}"),
        }
    }

    pub fn fmt_tag_btn_count(self, count: usize) -> String {
        match self {
            Language::Ja => format!("タグ ({count})"),
            Language::En => format!("Tags ({count})"),
        }
    }

    pub fn fmt_selected_images(self, count: usize) -> String {
        match self {
            Language::Ja => format!("{count} 枚の画像を選択中"),
            Language::En => format!("{count} images selected"),
        }
    }

    pub fn fmt_folder_tab_label(self, count: usize) -> String {
        match self {
            Language::Ja => format!("取り込みフォルダ ({count})"),
            Language::En => format!("Folders ({count})"),
        }
    }

    pub fn fmt_group_tab_label(self, count: usize) -> String {
        match self {
            Language::Ja => format!("グループ ({count})"),
            Language::En => format!("Groups ({count})"),
        }
    }

    pub fn fmt_missing_badge(self, count: usize) -> String {
        match self {
            Language::Ja => format!("リンク切れ {count}"),
            Language::En => format!("Missing {count}"),
        }
    }

    pub fn fmt_del_disk_folders_btn(self, count: usize) -> String {
        match self {
            Language::Ja => {
                if count > 0 {
                    format!("選択 ({count}) をDBから削除")
                } else {
                    "選択フォルダをDBから削除".to_string()
                }
            }
            Language::En => {
                if count > 0 {
                    format!("Remove selected ({count}) from DB")
                } else {
                    "Remove selected from DB".to_string()
                }
            }
        }
    }

    pub fn fmt_del_missing_btn(self, count: usize) -> String {
        match self {
            Language::Ja => format!("リンク切れ ({count}) を削除"),
            Language::En => format!("Remove missing ({count})"),
        }
    }

    pub fn fmt_del_groups_btn(self, count: usize) -> String {
        match self {
            Language::Ja => {
                if count > 0 {
                    format!("選択グループ ({count}) を一括削除")
                } else {
                    "選択グループを一括削除".to_string()
                }
            }
            Language::En => {
                if count > 0 {
                    format!("Delete selected ({count}) groups")
                } else {
                    "Delete selected groups".to_string()
                }
            }
        }
    }

    pub fn fmt_watch_target(self, target_label: &str) -> String {
        match self {
            Language::Ja => format!("先: {target_label}"),
            Language::En => format!("To: {target_label}"),
        }
    }

    pub fn fmt_cam_group_btn(self, target_label: &str) -> String {
        match self {
            Language::Ja => format!("グループ: {target_label}"),
            Language::En => format!("Group: {target_label}"),
        }
    }

    pub fn fmt_status_view_date(self, gran: &str, field: &str) -> String {
        match self {
            Language::Ja => format!("日付別 ({gran} / {field})"),
            Language::En => format!("Date ({gran} / {field})"),
        }
    }

    pub fn fmt_status_thumb_progress(
        self,
        processed: usize,
        total: usize,
        imported: usize,
        errors: usize,
    ) -> String {
        match self {
            Language::Ja => {
                if errors > 0 {
                    format!("サムネイル生成中: {processed} / {total} 件 (登録 {imported} 件 / エラー {errors} 件)")
                } else {
                    format!("サムネイル生成中: {processed} / {total} 件 (登録 {imported} 件)")
                }
            }
            Language::En => {
                if errors > 0 {
                    format!("Generating thumbnails: {processed}/{total} (imported {imported}, errors {errors})")
                } else {
                    format!("Generating thumbnails: {processed}/{total} (imported {imported})")
                }
            }
        }
    }

    pub fn fmt_status_import_done(self, imported: usize, errors: usize) -> String {
        match self {
            Language::Ja => {
                if errors > 0 {
                    format!("{imported} 件取り込み完了（{errors} 件エラー）")
                } else {
                    format!("{imported} 件取り込み完了")
                }
            }
            Language::En => {
                if errors > 0 {
                    format!("Imported {imported} items ({errors} errors)")
                } else {
                    format!("Imported {imported} items")
                }
            }
        }
    }

    pub fn fmt_status_counts(self, shown: usize, total: usize) -> String {
        match self {
            Language::Ja => format!("表示: {shown} / 全体: {total}"),
            Language::En => format!("Shown: {shown} / Total: {total}"),
        }
    }

    pub fn fmt_status_selected(self, selected: usize) -> String {
        match self {
            Language::Ja => format!("選択: {selected}"),
            Language::En => format!("Selected: {selected}"),
        }
    }

    pub fn fmt_status_view(self, mode_label: &str) -> String {
        match self {
            Language::Ja => format!("ビュー: {mode_label}"),
            Language::En => format!("View: {mode_label}"),
        }
    }

    pub fn fmt_delete_images_confirm(self, count: usize) -> String {
        match self {
            Language::Ja => {
                if count <= 1 {
                    "選択中の画像をライブラリから削除しますか？".to_string()
                } else {
                    format!("選択中の {count} 件の画像をライブラリから削除しますか？")
                }
            }
            Language::En => {
                if count <= 1 {
                    "Remove the selected image from the library?".to_string()
                } else {
                    format!("Remove {count} selected images from the library?")
                }
            }
        }
    }

    pub fn fmt_delete_group_confirm(self, name: &str) -> String {
        match self {
            Language::Ja => format!("グループ「{name}」を削除しますか？"),
            Language::En => format!("Delete group \"{name}\"?"),
        }
    }

    pub fn fmt_delete_tag_confirm(self, name: &str, count: usize) -> String {
        match self {
            Language::Ja => {
                format!("タグ「{name}」は {count} 件の画像に割り当てられています。削除しますか？")
            }
            Language::En => {
                format!("Tag \"{name}\" is assigned to {count} images. Delete it?")
            }
        }
    }

    pub fn fmt_delete_disk_folders_confirm(self, count: usize) -> String {
        match self {
            Language::Ja => {
                format!("選択した {count} 個のフォルダ内の画像をすべてDBから削除しますか？")
            }
            Language::En => {
                format!("Remove all images in the {count} selected folders from the database?")
            }
        }
    }

    pub fn fmt_delete_missing_confirm(self, count: usize) -> String {
        match self {
            Language::Ja => format!("リンク切れの画像 {count} 件をDBから削除しますか？"),
            Language::En => format!("Remove {count} missing images from the database?"),
        }
    }

    pub fn fmt_delete_groups_batch_confirm(self, count: usize) -> String {
        match self {
            Language::Ja => format!("選択した {count} 個のグループを削除しますか？"),
            Language::En => format!("Delete {count} selected groups?"),
        }
    }

    pub fn fmt_watch_auto_import(self, label: &str, count: usize) -> String {
        match self {
            Language::Ja => format!("「{label}」の新規画像 {count} 件を自動取り込み中..."),
            Language::En => format!("Auto-importing {count} new images from \"{label}\"..."),
        }
    }

    pub fn fmt_camera_moved(self, drive_label: &str, count: usize) -> String {
        match self {
            Language::Ja => format!("カメラ ({drive_label}) から {count} 件を移動して取り込み中..."),
            Language::En => {
                format!("Moving and importing {count} items from camera ({drive_label})...")
            }
        }
    }

    pub fn fmt_camera_move_errors(self, drive_label: &str, errors: usize) -> String {
        match self {
            Language::Ja => {
                format!("カメラ ({drive_label}) の移動で {errors} 件のエラーが発生しました")
            }
            Language::En => {
                format!("{errors} errors occurred while moving from camera ({drive_label})")
            }
        }
    }

    pub fn fmt_verify_result(self, missing: usize, restored: usize) -> String {
        match self {
            Language::Ja => format!("リンク確認完了: リンク切れ {missing} 件 / 復旧 {restored} 件"),
            Language::En => format!("Link check complete: {missing} missing / {restored} restored"),
        }
    }

    pub fn fmt_created_group(self, name: &str) -> String {
        match self {
            Language::Ja => format!("グループ「{name}」を作成しました"),
            Language::En => format!("Created group \"{name}\""),
        }
    }

    pub fn fmt_deleted_tag(self, name: &str) -> String {
        match self {
            Language::Ja => format!("タグ「{name}」を削除しました"),
            Language::En => format!("Deleted tag \"{name}\""),
        }
    }

    pub fn fmt_created_tag_group(self, name: &str) -> String {
        match self {
            Language::Ja => format!("タググループ「{name}」を作成しました"),
            Language::En => format!("Created tag group \"{name}\""),
        }
    }

    pub fn fmt_renamed_group(self, name: &str) -> String {
        match self {
            Language::Ja => format!("グループ名を「{name}」に変更しました"),
            Language::En => format!("Renamed group to \"{name}\""),
        }
    }

    pub fn fmt_deleted_disk_folders(self, folders: usize, count: usize) -> String {
        match self {
            Language::Ja => format!("{folders} フォルダ（{count} 件）をDBから削除しました"),
            Language::En => format!("Removed {folders} folders ({count} items) from DB"),
        }
    }

    pub fn fmt_deleted_missing(self, count: usize) -> String {
        match self {
            Language::Ja => format!("リンク切れ {count} 件を削除しました"),
            Language::En => format!("Removed {count} missing items"),
        }
    }

    pub fn fmt_deleted_groups_batch(self, count: usize) -> String {
        match self {
            Language::Ja => format!("{count} 個のグループを削除しました"),
            Language::En => format!("Deleted {count} groups"),
        }
    }

    pub fn fmt_added_watch_folders(self, count: usize) -> String {
        match self {
            Language::Ja => format!("{count} フォルダを自動監視に追加しました"),
            Language::En => format!("Added {count} folders to watch list"),
        }
    }

    pub fn fmt_moved_group(self, target: &str) -> String {
        match self {
            Language::Ja => format!("グループを「{target}」へ移動しました"),
            Language::En => format!("Moved group to \"{target}\""),
        }
    }

    pub fn fmt_assigned_images(self, count: usize, folder: &str) -> String {
        match self {
            Language::Ja => format!("{count} 件を「{folder}」に追加しました"),
            Language::En => format!("Added {count} items to \"{folder}\""),
        }
    }

    pub fn fmt_removed_images_from_folder(self, count: usize, folder: &str) -> String {
        match self {
            Language::Ja => format!("{count} 件を「{folder}」から削除しました"),
            Language::En => format!("Removed {count} items from \"{folder}\""),
        }
    }

    pub fn fmt_added_tag(self, name: &str) -> String {
        match self {
            Language::Ja => format!("タグ「{name}」を追加しました"),
            Language::En => format!("Added tag \"{name}\""),
        }
    }

    pub fn fmt_deleted_images(self, count: usize) -> String {
        match self {
            Language::Ja => format!("{count} 件を削除しました"),
            Language::En => format!("Removed {count} items"),
        }
    }

    pub fn fmt_copied(self, label: &str) -> String {
        match self {
            Language::Ja => format!("{label}をコピーしました"),
            Language::En => format!("Copied {label}"),
        }
    }

    pub fn fmt_err(self, ja_prefix: &str, en_prefix: &str, err: &dyn std::fmt::Display) -> String {
        match self {
            Language::Ja => format!("{ja_prefix}: {err}"),
            Language::En => format!("{en_prefix}: {err}"),
        }
    }

    pub fn fmt_menu_update_available(self, tag: &str) -> String {
        match self {
            Language::Ja => format!("アップデートあり ({tag})..."),
            Language::En => format!("Update Available ({tag})..."),
        }
    }

    pub fn fmt_upd_up_to_date(self, ver: &str) -> String {
        match self {
            Language::Ja => format!("最新バージョンです (v{ver})"),
            Language::En => format!("Up to date (v{ver})"),
        }
    }

    pub fn fmt_upd_available_status(self, tag: &str) -> String {
        match self {
            Language::Ja => format!("新しいバージョン {tag} が利用可能です"),
            Language::En => format!("New version {tag} is available"),
        }
    }

    pub fn fmt_upd_downloading(self, downloaded: u64, total: Option<u64>) -> String {
        let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
        match (self, total) {
            (Language::Ja, Some(t)) if t > 0 => {
                let tot_mb = t as f64 / (1024.0 * 1024.0);
                let pct = ((downloaded as f64 / t as f64) * 100.0).clamp(0.0, 100.0);
                format!("ダウンロード中... {dl_mb:.1} / {tot_mb:.1} MB ({pct:.0}%)")
            }
            (Language::En, Some(t)) if t > 0 => {
                let tot_mb = t as f64 / (1024.0 * 1024.0);
                let pct = ((downloaded as f64 / t as f64) * 100.0).clamp(0.0, 100.0);
                format!("Downloading... {dl_mb:.1} / {tot_mb:.1} MB ({pct:.0}%)")
            }
            (Language::Ja, _) => format!("ダウンロード中... {dl_mb:.1} MB"),
            (Language::En, _) => format!("Downloading... {dl_mb:.1} MB"),
        }
    }

    pub fn fmt_upd_check_failed(self, err: &str) -> String {
        match self {
            Language::Ja => format!("アップデート確認に失敗しました: {err}"),
            Language::En => format!("Update check failed: {err}"),
        }
    }

    pub fn fmt_upd_apply_failed(self, err: &str) -> String {
        match self {
            Language::Ja => format!("アップデートに失敗しました: {err}"),
            Language::En => format!("Update failed: {err}"),
        }
    }

    pub fn fmt_lic_tab_direct(self, count: usize) -> String {
        match self {
            Language::Ja => format!("主な依存 ({count})"),
            Language::En => format!("Direct ({count})"),
        }
    }

    pub fn fmt_lic_tab_all(self, count: usize) -> String {
        match self {
            Language::Ja => format!("すべて ({count})"),
            Language::En => format!("All ({count})"),
        }
    }
}

pub struct Strings {
    // Placeholders
    pub ph_search: &'static str,
    pub ph_filter_groups: &'static str,
    pub ph_filter_tags: &'static str,
    pub ph_new_group: &'static str,
    pub ph_add_tag: &'static str,
    pub ph_import_new_group: &'static str,
    pub ph_import_tag: &'static str,
    pub ph_new_tag_group: &'static str,
    pub ph_rename_group: &'static str,
    pub ph_filter_folders: &'static str,
    pub ph_title: &'static str,
    pub ph_note: &'static str,

    // Common buttons / words
    pub cancel: &'static str,
    pub delete: &'static str,
    pub create: &'static str,
    pub rename: &'static str,
    pub change: &'static str,
    pub clear: &'static str,
    pub all: &'static str,
    pub none: &'static str,
    pub uncategorized: &'static str,
    pub group_fallback: &'static str,
    pub tag_fallback: &'static str,
    pub root_level: &'static str,
    pub path_label: &'static str,

    // App / Toolbar / Filter strip
    pub filter_rating: &'static str,
    pub filter_format: &'static str,
    pub filter_color: &'static str,
    pub filter_tags: &'static str,
    pub filter_date: &'static str,
    pub df_condition: &'static str,
    pub df_op_after: &'static str,
    pub df_op_before: &'static str,
    pub df_op_exact: &'static str,
    pub df_op_between: &'static str,
    pub df_start: &'static str,
    pub df_end: &'static str,
    pub df_year: &'static str,
    pub df_month: &'static str,
    pub df_day: &'static str,
    pub df_any: &'static str,
    pub df_today: &'static str,
    pub df_this_month: &'static str,
    pub df_this_year: &'static str,
    pub df_apply: &'static str,
    pub filter_reset: &'static str,
    pub filter_reset_btn: &'static str,

    // Sidebar
    pub section_library: &'static str,
    pub section_groups: &'static str,
    pub smart_all: &'static str,
    pub smart_untagged: &'static str,
    pub smart_favorites: &'static str,
    pub smart_missing: &'static str,
    pub no_matching_groups: &'static str,
    pub no_groups_hint: &'static str,

    // Gallery / Empty state / Lightbox
    pub loading: &'static str,
    pub load_failed: &'static str,
    pub missing: &'static str,
    pub generating_thumb: &'static str,
    pub empty_filtered_title: &'static str,
    pub empty_welcome_title: &'static str,
    pub empty_filtered_desc: &'static str,
    pub empty_welcome_desc: &'static str,
    pub import_folder_btn: &'static str,
    pub import_files_btn: &'static str,
    pub lb_load_failed: &'static str,
    pub lb_loading_hi_res: &'static str,
    pub lb_loading: &'static str,
    pub lb_close: &'static str,

    // Inspector
    pub insp_empty_hint: &'static str,
    pub insp_batch_rating: &'static str,
    pub insp_batch_tag_add: &'static str,
    pub insp_batch_group_add: &'static str,
    pub insp_color_palette: &'static str,
    pub insp_rating: &'static str,
    pub insp_title: &'static str,
    pub insp_note: &'static str,
    pub insp_save_meta: &'static str,
    pub insp_tags: &'static str,
    pub insp_groups: &'static str,
    pub insp_file_info: &'static str,
    pub insp_resolution: &'static str,
    pub insp_size: &'static str,
    pub insp_format: &'static str,
    pub insp_taken_at: &'static str,
    pub insp_created_at: &'static str,
    pub insp_modified_at: &'static str,
    pub insp_imported_at: &'static str,
    pub insp_shooting_info: &'static str,
    pub insp_camera: &'static str,
    pub insp_lens: &'static str,
    pub insp_f_number: &'static str,
    pub insp_shutter: &'static str,
    pub insp_focal_length: &'static str,
    pub insp_exposure_bias: &'static str,
    pub insp_no_available_groups: &'static str,

    // Menus
    pub menu_import_folder: &'static str,
    pub menu_import_files: &'static str,
    pub menu_folder_manager: &'static str,
    pub menu_auto_import: &'static str,
    pub menu_verify_links: &'static str,
    pub menu_quit_app: &'static str,
    pub disp_view_mode: &'static str,
    pub disp_date_grouped: &'static str,
    pub disp_grid: &'static str,
    pub disp_thumb_size: &'static str,
    pub disp_sort: &'static str,
    pub disp_date_field: &'static str,
    pub disp_date_granularity: &'static str,
    pub disp_hide_subgroups: &'static str,
    pub disp_language: &'static str,
    pub ctx_open_lightbox: &'static str,
    pub ctx_open_with: &'static str,
    pub ctx_reveal: &'static str,
    pub ctx_copy_path: &'static str,
    pub ctx_remove_from_group: &'static str,

    // Tag picker
    pub tp_add_tag: &'static str,
    pub tp_batch_add_tag: &'static str,
    pub tp_tag_groups: &'static str,
    pub tp_show_all: &'static str,
    pub tp_clear_selection: &'static str,
    pub tp_no_matching_tags: &'static str,
    pub tp_no_tags: &'static str,
    pub tp_assign_group: &'static str,

    // Dialogs
    pub dlg_del_title: &'static str,
    pub dlg_del_note: &'static str,
    pub dlg_del_group_title: &'static str,
    pub dlg_del_group_note_children: &'static str,
    pub dlg_del_group_note: &'static str,
    pub dlg_import_folder_title: &'static str,
    pub dlg_import_use_dirname: &'static str,
    pub dlg_import_start: &'static str,
    pub dlg_del_tag_title: &'static str,
    pub dlg_del_tag_note: &'static str,
    pub dlg_rename_group_title: &'static str,
    pub dlg_mgr_del_folders_title: &'static str,
    pub dlg_mgr_del_folders_note: &'static str,
    pub dlg_mgr_del_missing_title: &'static str,
    pub dlg_mgr_del_missing_note: &'static str,
    pub dlg_mgr_del_groups_title: &'static str,
    pub dlg_mgr_del_groups_note: &'static str,

    // Folder Manager
    pub fm_title: &'static str,
    pub fm_select_all: &'static str,
    pub fm_select_clear: &'static str,
    pub fm_no_folders: &'static str,
    pub fm_auto_import_badge: &'static str,
    pub fm_open: &'static str,
    pub fm_rescan: &'static str,
    pub fm_add_watch: &'static str,
    pub fm_no_groups: &'static str,

    // Auto Import & Camera Sync
    pub ai_title: &'static str,
    pub ai_watch_section: &'static str,
    pub ai_add_watch: &'static str,
    pub ai_no_watch_hint: &'static str,
    pub ai_enabled: &'static str,
    pub ai_paused: &'static str,
    pub ai_camera_section: &'static str,
    pub ai_camera_desc: &'static str,
    pub ai_camera_dest_unset: &'static str,
    pub ai_pick_folder: &'static str,
    pub ai_organize_date: &'static str,
    pub ai_check_now: &'static str,
    pub ai_checking_status: &'static str,
    pub ai_target_group_title: &'static str,

    // Status messages & File dialogs
    pub st_title_saved: &'static str,
    pub st_url_saved: &'static str,
    pub st_note_saved: &'static str,
    pub st_meta_saved: &'static str,
    pub st_color_filter_cleared: &'static str,
    pub st_group_deleted: &'static str,
    pub st_tag_group_deleted: &'static str,
    pub st_scanning: &'static str,
    pub st_no_supported_images: &'static str,
    pub st_watch_added: &'static str,
    pub dlg_pick_import_folder: &'static str,
    pub dlg_pick_import_files: &'static str,
    pub dlg_image_files_filter: &'static str,
    pub dlg_pick_watch_folder: &'static str,
    pub dlg_pick_camera_dest: &'static str,

    // Updates
    pub menu_check_updates: &'static str,
    pub upd_title: &'static str,
    pub upd_current_version: &'static str,
    pub upd_new_version: &'static str,
    pub upd_release_notes: &'static str,
    pub upd_no_notes: &'static str,
    pub upd_now: &'static str,
    pub upd_open_release: &'static str,
    pub upd_later: &'static str,
    pub upd_checking: &'static str,
    pub upd_verifying: &'static str,
    pub upd_applying: &'static str,
    pub upd_installer_launched: &'static str,
    pub upd_restarting: &'static str,
    pub upd_no_asset: &'static str,
    pub upd_installer_hint: &'static str,
    pub upd_portable_hint: &'static str,

    // Licenses
    pub ph_filter_licenses: &'static str,
    pub menu_licenses: &'static str,
    pub lic_title: &'static str,
    pub lic_badge_app: &'static str,
    pub lic_badge_direct: &'static str,
    pub lic_open_repo: &'static str,
    pub lic_copy: &'static str,
    pub lic_copy_label: &'static str,
    pub lic_no_match: &'static str,
    pub lic_no_text_fallback: &'static str,
    pub lic_authors: &'static str,
}

const STRINGS_JA: Strings = Strings {
    ph_search: "キーワード・タグ・メモで検索...",
    ph_filter_groups: "グループを絞り込み...",
    ph_filter_tags: "タグを絞り込み...",
    ph_new_group: "新しいグループ名 (Enterで作成)",
    ph_add_tag: "タグを追加 (Enter)",
    ph_import_new_group: "新規グループ名（任意）",
    ph_import_tag: "タグを入力して Enter...",
    ph_new_tag_group: "タググループ名 (Enter)",
    ph_rename_group: "新しいグループ名",
    ph_filter_folders: "フォルダを絞り込み...",
    ph_title: "タイトル",
    ph_note: "メモを入力 (Enterで保存)",

    cancel: "キャンセル",
    delete: "削除",
    create: "作成",
    rename: "名前変更",
    change: "変更",
    clear: "解除",
    all: "すべて",
    none: "指定なし",
    uncategorized: "未分類",
    group_fallback: "グループ",
    tag_fallback: "タグ",
    root_level: "トップ階層",
    path_label: "パス",

    filter_rating: "評価:",
    filter_format: "形式:",
    filter_color: "色:",
    filter_tags: "タグ",
    filter_date: "日付",
    df_condition: "条件",
    df_op_after: "以降",
    df_op_before: "以前",
    df_op_exact: "一致",
    df_op_between: "期間",
    df_start: "開始",
    df_end: "終了",
    df_year: "年",
    df_month: "月",
    df_day: "日",
    df_any: "指定なし",
    df_today: "今日",
    df_this_month: "今月",
    df_this_year: "今年",
    df_apply: "適用",
    filter_reset: "フィルタ解除",
    filter_reset_btn: "フィルタを解除",

    section_library: "ライブラリ",
    section_groups: "グループ",
    smart_all: "すべての画像",
    smart_untagged: "タグなし",
    smart_favorites: "お気に入り (★4+)",
    smart_missing: "リンク切れ",
    no_matching_groups: "一致するグループなし",
    no_groups_hint: "グループなし（＋で作成）",

    loading: "読込中...",
    load_failed: "読込不可",
    missing: "リンク切れ",
    generating_thumb: "サムネイル生成中...",
    empty_filtered_title: "条件に一致する画像がありません",
    empty_welcome_title: "Mist Deck へようこそ",
    empty_filtered_desc: "検索条件やフィルタを緩めるかリセットしてください。",
    empty_welcome_desc: "画像やフォルダをここにドラッグ＆ドロップして取り込みます。元ファイルは一切移動しません。",
    import_folder_btn: "+ フォルダを取り込む",
    import_files_btn: "+ ファイルを取り込む",
    lb_load_failed: "画像を読み込めませんでした",
    lb_loading_hi_res: "高解像度読込中...",
    lb_loading: "画像を読み込み中...",
    lb_close: "閉じる (Esc)",

    insp_empty_hint: "画像を選択すると詳細を表示します",
    insp_batch_rating: "一括評価",
    insp_batch_tag_add: "一括タグ追加",
    insp_batch_group_add: "一括グループ追加",
    insp_color_palette: "カラーパレット",
    insp_rating: "評価",
    insp_title: "タイトル",
    insp_note: "メモ",
    insp_save_meta: "メタデータを保存",
    insp_tags: "タグ",
    insp_groups: "グループ",
    insp_file_info: "ファイル情報",
    insp_resolution: "解像度",
    insp_size: "サイズ",
    insp_format: "形式",
    insp_taken_at: "撮影日時",
    insp_created_at: "作成日時",
    insp_modified_at: "更新日時",
    insp_imported_at: "取込日時",
    insp_shooting_info: "撮影情報",
    insp_camera: "カメラ",
    insp_lens: "レンズ",
    insp_f_number: "F値",
    insp_shutter: "シャッター",
    insp_focal_length: "焦点距離",
    insp_exposure_bias: "露出補正",
    insp_no_available_groups: "追加できるグループがありません",

    menu_import_folder: "＋ フォルダを取り込む...",
    menu_import_files: "＋ ファイルを取り込む...",
    menu_folder_manager: "フォルダ管理...",
    menu_auto_import: "自動取り込み・カメラ連携...",
    menu_verify_links: "リンク切れを確認",
    menu_quit_app: "アプリを終了",
    disp_view_mode: "表示モード",
    disp_date_grouped: "日付別",
    disp_grid: "グリッド",
    disp_thumb_size: "サムネイルサイズ",
    disp_sort: "並び順",
    disp_date_field: "日付の基準",
    disp_date_granularity: "日付の区切り",
    disp_hide_subgroups: "サブグループを非表示",
    disp_language: "言語 / Language",
    ctx_open_lightbox: "拡大表示",
    ctx_open_with: "プログラムから開く...",
    ctx_reveal: "エクスプローラーで表示",
    ctx_copy_path: "元のファイルパスをコピー",
    ctx_remove_from_group: "グループから削除",

    tp_add_tag: "タグを追加",
    tp_batch_add_tag: "一括タグ追加",
    tp_tag_groups: "タググループ",
    tp_show_all: "すべて表示",
    tp_clear_selection: "選択解除",
    tp_no_matching_tags: "一致するタグなし",
    tp_no_tags: "タグなし",
    tp_assign_group: "分類",

    dlg_del_title: "削除の確認",
    dlg_del_note: "データベースからのみ削除され、元の画像ファイルは削除されません。",
    dlg_del_group_title: "グループの削除",
    dlg_del_group_note_children: "子グループも一緒に削除されます。元の画像ファイルやライブラリ内の画像は削除されません。",
    dlg_del_group_note: "元の画像ファイルやライブラリ内の画像は削除されません。",
    dlg_import_folder_title: "フォルダの取り込み",
    dlg_import_use_dirname: "フォルダ名",
    dlg_import_start: "取り込み開始",
    dlg_del_tag_title: "タグの削除",
    dlg_del_tag_note: "画像からこのタグの割り当てが解除されます。画像自体は削除されません。",
    dlg_rename_group_title: "グループ名の変更",
    dlg_mgr_del_folders_title: "フォルダの登録を削除",
    dlg_mgr_del_folders_note: "データベースからのみ削除され、ディスク上の元ファイルは削除されません。",
    dlg_mgr_del_missing_title: "リンク切れを一括削除",
    dlg_mgr_del_missing_note: "データベースの記録のみを削除します。",
    dlg_mgr_del_groups_title: "グループを一括削除",
    dlg_mgr_del_groups_note: "子グループも一緒に削除されます。画像自体は削除されません。",

    fm_title: "フォルダ管理",
    fm_select_all: "すべて選択",
    fm_select_clear: "選択解除",
    fm_no_folders: "該当するフォルダはありません",
    fm_auto_import_badge: "自動取込",
    fm_open: "開く",
    fm_rescan: "再スキャン",
    fm_add_watch: "自動監視に追加",
    fm_no_groups: "グループがありません",

    ai_title: "自動取り込み・カメラ連携",
    ai_watch_section: "指定フォルダの自動取り込み",
    ai_add_watch: "＋ 監視フォルダを追加...",
    ai_no_watch_hint: "監視フォルダはまだありません（追加すると新規画像を自動取り込みします）",
    ai_enabled: "有効",
    ai_paused: "停止",
    ai_camera_section: "カメラ自動移動・取り込み",
    ai_camera_desc: "リムーバブルドライブの DCIM フォルダを自動検出し、PCへ安全に移動して取り込みます",
    ai_camera_dest_unset: "PC側の移動先フォルダ未設定",
    ai_pick_folder: "フォルダ選択...",
    ai_organize_date: "日付フォルダに整理 (YYYY-MM-DD)",
    ai_check_now: "今すぐチェック",
    ai_checking_status: "監視フォルダとカメラをチェック中...",
    ai_target_group_title: "取り込み先グループ",

    st_title_saved: "タイトルを保存しました",
    st_url_saved: "URLを保存しました",
    st_note_saved: "メモを保存しました",
    st_meta_saved: "メタデータを保存しました",
    st_color_filter_cleared: "色フィルタを解除しました",
    st_group_deleted: "グループを削除しました（元ファイルは維持されます）",
    st_tag_group_deleted: "タググループを削除しました",
    st_scanning: "画像をスキャンして登録中...",
    st_no_supported_images: "対応する画像ファイルが見つかりませんでした",
    st_watch_added: "監視フォルダを追加しました",
    dlg_pick_import_folder: "取り込む画像フォルダを選択（ファイルは移動しません）",
    dlg_pick_import_files: "取り込む画像ファイルを選択（ファイルは移動しません）",
    dlg_image_files_filter: "画像ファイル (標準・RAW)",
    dlg_pick_watch_folder: "自動取り込みする監視フォルダを選択",
    dlg_pick_camera_dest: "カメラ画像のPC移動先フォルダを選択",

    menu_check_updates: "アップデートを確認...",
    upd_title: "アップデート",
    upd_current_version: "現在のバージョン",
    upd_new_version: "新しいバージョン",
    upd_release_notes: "リリースノート",
    upd_no_notes: "リリースノートはありません。",
    upd_now: "今すぐ更新",
    upd_open_release: "リリースページを開く",
    upd_later: "後で",
    upd_checking: "アップデートを確認中...",
    upd_verifying: "チェックサムを検証中...",
    upd_applying: "アップデートを適用中...",
    upd_installer_launched: "インストーラーを起動しました。画面の案内に従って更新を完了してください。",
    upd_restarting: "更新が完了しました。再起動しています...",
    upd_no_asset: "この環境向けの更新パッケージが見つかりません。リリースページから手動でダウンロードしてください。",
    upd_installer_hint: "ダウンロード後に SHA-256 を検証し、インストーラーを起動します。",
    upd_portable_hint: "ダウンロード後に SHA-256 を検証し、実行ファイルを入れ替えて自動で再起動します。",

    ph_filter_licenses: "ライブラリ名・ライセンスで検索...",
    menu_licenses: "ライセンス情報...",
    lic_title: "オープンソースライセンス",
    lic_badge_app: "アプリ本体",
    lic_badge_direct: "直接依存",
    lic_open_repo: "リポジトリを開く",
    lic_copy: "コピー",
    lic_copy_label: "ライセンス本文",
    lic_no_match: "該当するライブラリがありません",
    lic_no_text_fallback: "このクレートにはライセンス本文ファイルが同梱されていません。宣言された SPDX ライセンスを参照してください。",
    lic_authors: "作者",
};

const STRINGS_EN: Strings = Strings {
    ph_search: "Search keywords, tags, notes...",
    ph_filter_groups: "Filter groups...",
    ph_filter_tags: "Filter tags...",
    ph_new_group: "New group name (Enter)",
    ph_add_tag: "Add tag (Enter)",
    ph_import_new_group: "New group name (optional)",
    ph_import_tag: "Type tag and press Enter...",
    ph_new_tag_group: "Tag group name (Enter)",
    ph_rename_group: "New group name",
    ph_filter_folders: "Filter folders...",
    ph_title: "Title",
    ph_note: "Enter note (Enter to save)",

    cancel: "Cancel",
    delete: "Delete",
    create: "Create",
    rename: "Rename",
    change: "Save",
    clear: "Clear",
    all: "All",
    none: "None",
    uncategorized: "Uncategorized",
    group_fallback: "Group",
    tag_fallback: "Tag",
    root_level: "Top level",
    path_label: "Path",

    filter_rating: "Rating:",
    filter_format: "Format:",
    filter_color: "Color:",
    filter_tags: "Tags",
    filter_date: "Date",
    df_condition: "Condition",
    df_op_after: "On/After",
    df_op_before: "On/Before",
    df_op_exact: "Exact",
    df_op_between: "Between",
    df_start: "From",
    df_end: "To",
    df_year: "Year",
    df_month: "Month",
    df_day: "Day",
    df_any: "Any",
    df_today: "Today",
    df_this_month: "This Month",
    df_this_year: "This Year",
    df_apply: "Apply",
    filter_reset: "Reset Filters",
    filter_reset_btn: "Reset Filters",

    section_library: "Library",
    section_groups: "Groups",
    smart_all: "All Images",
    smart_untagged: "Untagged",
    smart_favorites: "Favorites (★4+)",
    smart_missing: "Missing Links",
    no_matching_groups: "No matching groups",
    no_groups_hint: "No groups (click + to create)",

    loading: "Loading...",
    load_failed: "Failed to load",
    missing: "Missing",
    generating_thumb: "Generating thumbnail...",
    empty_filtered_title: "No images match the current filter",
    empty_welcome_title: "Welcome to Mist Deck",
    empty_filtered_desc: "Try loosening or resetting your search and filters.",
    empty_welcome_desc: "Drag and drop images or folders here to import. Original files are never moved.",
    import_folder_btn: "+ Import Folder",
    import_files_btn: "+ Import Files",
    lb_load_failed: "Failed to load image",
    lb_loading_hi_res: "Loading full resolution...",
    lb_loading: "Loading image...",
    lb_close: "Close (Esc)",

    insp_empty_hint: "Select an image to view details",
    insp_batch_rating: "Batch Rating",
    insp_batch_tag_add: "Batch Add Tags",
    insp_batch_group_add: "Batch Add Groups",
    insp_color_palette: "Color Palette",
    insp_rating: "Rating",
    insp_title: "Title",
    insp_note: "Note",
    insp_save_meta: "Save Metadata",
    insp_tags: "Tags",
    insp_groups: "Groups",
    insp_file_info: "File Info",
    insp_resolution: "Resolution",
    insp_size: "Size",
    insp_format: "Format",
    insp_taken_at: "Taken",
    insp_created_at: "Created",
    insp_modified_at: "Modified",
    insp_imported_at: "Imported",
    insp_shooting_info: "Shooting Info",
    insp_camera: "Camera",
    insp_lens: "Lens",
    insp_f_number: "Aperture",
    insp_shutter: "Shutter",
    insp_focal_length: "Focal Length",
    insp_exposure_bias: "Exposure Bias",
    insp_no_available_groups: "No available groups",

    menu_import_folder: "+ Import Folder...",
    menu_import_files: "+ Import Files...",
    menu_folder_manager: "Folder Manager...",
    menu_auto_import: "Auto-Import & Camera Sync...",
    menu_verify_links: "Check Missing Links",
    menu_quit_app: "Quit App",
    disp_view_mode: "View Mode",
    disp_date_grouped: "By Date",
    disp_grid: "Grid",
    disp_thumb_size: "Thumbnail Size",
    disp_sort: "Sort By",
    disp_date_field: "Date Field",
    disp_date_granularity: "Group By",
    disp_hide_subgroups: "Hide Subgroups",
    disp_language: "Language / 言語",
    ctx_open_lightbox: "Open Preview",
    ctx_open_with: "Open With...",
    ctx_reveal: "Show in Explorer",
    ctx_copy_path: "Copy File Path",
    ctx_remove_from_group: "Remove from Group",

    tp_add_tag: "Add Tag",
    tp_batch_add_tag: "Batch Add Tags",
    tp_tag_groups: "Tag Groups",
    tp_show_all: "All Tags",
    tp_clear_selection: "Clear",
    tp_no_matching_tags: "No matching tags",
    tp_no_tags: "No tags",
    tp_assign_group: "Group",

    dlg_del_title: "Confirm Removal",
    dlg_del_note: "Only removed from the database. Original image files on disk are kept.",
    dlg_del_group_title: "Delete Group",
    dlg_del_group_note_children: "Child groups will also be deleted. Images and original files are kept.",
    dlg_del_group_note: "Images and original files are kept.",
    dlg_import_folder_title: "Import Folder",
    dlg_import_use_dirname: "Folder Name",
    dlg_import_start: "Start Import",
    dlg_del_tag_title: "Delete Tag",
    dlg_del_tag_note: "This tag will be unassigned from images. Images themselves are kept.",
    dlg_rename_group_title: "Rename Group",
    dlg_mgr_del_folders_title: "Remove Folders from DB",
    dlg_mgr_del_folders_note: "Only removed from the database. Original files on disk are kept.",
    dlg_mgr_del_missing_title: "Remove Missing Links",
    dlg_mgr_del_missing_note: "Only removes database records.",
    dlg_mgr_del_groups_title: "Delete Selected Groups",
    dlg_mgr_del_groups_note: "Child groups will also be deleted. Images are kept.",

    fm_title: "Folder Manager",
    fm_select_all: "Select All",
    fm_select_clear: "Clear",
    fm_no_folders: "No matching folders",
    fm_auto_import_badge: "Watch",
    fm_open: "Open",
    fm_rescan: "Rescan",
    fm_add_watch: "Add to Watch",
    fm_no_groups: "No groups",

    ai_title: "Auto-Import & Camera Sync",
    ai_watch_section: "Watch Folders",
    ai_add_watch: "+ Add Watch Folder...",
    ai_no_watch_hint: "No watch folders yet (new images in added folders are imported automatically)",
    ai_enabled: "On",
    ai_paused: "Paused",
    ai_camera_section: "Camera Auto-Move & Import",
    ai_camera_desc: "Detects DCIM folders on removable drives, safely moves photos to your PC, and imports them",
    ai_camera_dest_unset: "Destination folder not set",
    ai_pick_folder: "Choose Folder...",
    ai_organize_date: "Organize by date (YYYY-MM-DD)",
    ai_check_now: "Check Now",
    ai_checking_status: "Checking watch folders and camera drives...",
    ai_target_group_title: "Target Group",

    st_title_saved: "Saved title",
    st_url_saved: "Saved URL",
    st_note_saved: "Saved note",
    st_meta_saved: "Saved metadata",
    st_color_filter_cleared: "Cleared color filter",
    st_group_deleted: "Deleted group (original files kept)",
    st_tag_group_deleted: "Deleted tag group",
    st_scanning: "Scanning and registering images...",
    st_no_supported_images: "No supported image files found",
    st_watch_added: "Added watch folder",
    dlg_pick_import_folder: "Select image folder to import (files will not be moved)",
    dlg_pick_import_files: "Select image files to import (files will not be moved)",
    dlg_image_files_filter: "Image files (Standard & RAW)",
    dlg_pick_watch_folder: "Select folder to watch for auto-import",
    dlg_pick_camera_dest: "Select PC destination folder for camera imports",

    menu_check_updates: "Check for Updates...",
    upd_title: "Update Available",
    upd_current_version: "Current Version",
    upd_new_version: "New Version",
    upd_release_notes: "Release Notes",
    upd_no_notes: "No release notes provided.",
    upd_now: "Update Now",
    upd_open_release: "Open Release Page",
    upd_later: "Later",
    upd_checking: "Checking for updates...",
    upd_verifying: "Verifying checksum...",
    upd_applying: "Applying update...",
    upd_installer_launched: "Installer launched. Follow the on-screen instructions to complete the update.",
    upd_restarting: "Update complete. Restarting...",
    upd_no_asset: "No compatible package found for this platform. Please download manually from the release page.",
    upd_installer_hint: "Downloads and verifies SHA-256, then launches the installer.",
    upd_portable_hint: "Downloads and verifies SHA-256, replaces the executable, and restarts automatically.",

    ph_filter_licenses: "Search library or license...",
    menu_licenses: "Open Source Licenses...",
    lic_title: "Open Source Licenses",
    lic_badge_app: "App",
    lic_badge_direct: "Direct",
    lic_open_repo: "Open Repository",
    lic_copy: "Copy",
    lic_copy_label: "License text",
    lic_no_match: "No matching libraries",
    lic_no_text_fallback: "No license text file was bundled with this crate. Refer to its declared SPDX license.",
    lic_authors: "Authors",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_key_roundtrip() {
        for lang in Language::ALL {
            assert_eq!(Language::from_str_key(lang.as_str()), Some(lang));
        }
        assert_eq!(Language::from_str_key("unknown"), None);
    }

    #[test]
    fn format_helpers_localize_properly() {
        assert_eq!(Language::Ja.fmt_items_count(3), "3 件");
        assert_eq!(Language::En.fmt_items_count(1), "1 item");
        assert_eq!(Language::En.fmt_items_count(3), "3 items");
        assert_eq!(Language::Ja.fmt_move_images(2), "2 枚の画像を移動");
        assert_eq!(Language::En.fmt_move_images(1), "Move 1 image");
        assert_eq!(Language::En.fmt_move_images(2), "Move 2 images");
        assert_eq!(Language::Ja.s().menu_quit_app, "アプリを終了");
        assert_eq!(Language::En.s().menu_quit_app, "Quit App");
    }
}
