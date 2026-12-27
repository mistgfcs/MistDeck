use std::collections::HashSet;
use std::path::PathBuf;

use gpui::{Context, MouseButton, div, prelude::*, px, rgb, rgba};

use crate::model::{ManageViewTab, format_file_size};

use super::widgets::{badge, checkbox_box, flatten_folders_tree, small_btn, tab_btn};
use super::{DragFolder, ManageDeleteKind, MistDeckApp, theme};

impl MistDeckApp {
    pub fn render_folder_manager_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = self.folder_manager_tab;
        let query = self.folder_manager_query.trim().to_lowercase();
        let watch_keys: HashSet<String> = self
            .watch_folders
            .iter()
            .map(|w| w.path.trim_end_matches(['\\', '/']).to_lowercase())
            .collect();
        let filtered_disk: Vec<_> = self
            .disk_folders
            .iter()
            .filter(|d| {
                query.is_empty()
                    || d.display_name.to_lowercase().contains(&query)
                    || d.dir_path.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        let total_missing: usize = self.disk_folders.iter().map(|d| d.missing_count).sum();
        let sel_disk_count = self.selected_disk_folders.len();
        let sel_group_count = self.selected_manage_group_ids.len();
        let mut flat_groups = Vec::new();
        flatten_folders_tree(&self.folders, None, 0, &mut flat_groups);

        div()
            .id("folder-mgr-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.folder_manager_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("folder-mgr-panel")
                    .w(px(640.0))
                    .max_h(px(560.0))
                    .p_4()
                    .rounded_lg()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child("フォルダ管理"),
                            )
                            .child(
                                div()
                                    .id("btn-fm-close")
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .text_size(px(14.0))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgb(theme::BG_CHIP_HOVER))
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                    })
                                    .child("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.folder_manager_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Tabs
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1p5()
                            .child(
                                tab_btn(
                                    "fm-tab-disk",
                                    format!("取り込みフォルダ ({})", self.disk_folders.len()),
                                    tab == ManageViewTab::DiskFolders,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.folder_manager_tab = ManageViewTab::DiskFolders;
                                    this.disk_folders =
                                        this.db.list_disk_folders().unwrap_or_default();
                                    cx.notify();
                                })),
                            )
                            .child(
                                tab_btn(
                                    "fm-tab-groups",
                                    format!("グループ ({})", self.folders.len()),
                                    tab == ManageViewTab::Groups,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.folder_manager_tab = ManageViewTab::Groups;
                                    cx.notify();
                                })),
                            ),
                    )
                    .when(tab == ManageViewTab::DiskFolders, |el| {
                        let visible_paths: Vec<String> =
                            filtered_disk.iter().map(|d| d.dir_path.clone()).collect();
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .child(self.folder_manager_search_input.clone()),
                                )
                                .child(
                                    small_btn("btn-fm-disk-sel-all", "すべて選択").on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.selected_disk_folders = visible_paths.clone();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    small_btn("btn-fm-disk-sel-clear", "選択解除").on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.selected_disk_folders.clear();
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .id("fm-disk-list")
                                .w_full()
                                .h(px(330.0))
                                .overflow_y_scroll()
                                .p_1p5()
                                .rounded_md()
                                .bg(rgb(theme::BG_INPUT))
                                .border_1()
                                .border_color(rgb(theme::BORDER))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .when(filtered_disk.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .p_4()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .text_center()
                                            .child("該当するフォルダはありません"),
                                    )
                                })
                                .children(filtered_disk.into_iter().enumerate().map(|(ix, entry)| {
                                    let dir_path = entry.dir_path.clone();
                                    let dir_toggle = dir_path.clone();
                                    let dir_reveal = dir_path.clone();
                                    let dir_rescan = dir_path.clone();
                                    let selected =
                                        self.selected_disk_folders.iter().any(|p| p == &dir_path);
                                    let is_watched = watch_keys.contains(
                                        &dir_path.trim_end_matches(['\\', '/']).to_lowercase(),
                                    );
                                    div()
                                        .id(("fm-disk-row", ix))
                                        .w_full()
                                        .px_2()
                                        .py_1p5()
                                        .rounded_sm()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .bg(if selected {
                                            rgb(theme::BG_SELECTED)
                                        } else {
                                            rgb(theme::BG_CARD)
                                        })
                                        .border_1()
                                        .border_color(if selected {
                                            rgb(theme::BORDER_ACTIVE)
                                        } else {
                                            rgb(theme::BORDER_SUBTLE)
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(pos) = this
                                                .selected_disk_folders
                                                .iter()
                                                .position(|p| p == &dir_toggle)
                                            {
                                                this.selected_disk_folders.remove(pos);
                                            } else {
                                                this.selected_disk_folders.push(dir_toggle.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(checkbox_box(selected))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .child(
                                                            div()
                                                                .text_size(px(12.5))
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(rgb(
                                                                    theme::TEXT_PRIMARY,
                                                                ))
                                                                .child(entry.display_name),
                                                        )
                                                        .when(is_watched, |el| {
                                                            el.child(badge(
                                                                "自動取込",
                                                                theme::ACCENT,
                                                            ))
                                                        })
                                                        .when(entry.missing_count > 0, |el| {
                                                            el.child(badge(
                                                                format!(
                                                                    "リンク切れ {}",
                                                                    entry.missing_count
                                                                ),
                                                                theme::DANGER,
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(rgb(theme::TEXT_MUTED))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .child(dir_path),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .flex()
                                                .flex_col()
                                                .items_end()
                                                .text_size(px(11.0))
                                                .text_color(rgb(theme::TEXT_SECONDARY))
                                                .child(format!("{} 件", entry.image_count))
                                                .child(
                                                    div()
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(theme::TEXT_MUTED))
                                                        .child(format_file_size(entry.total_size)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .flex()
                                                .flex_row()
                                                .gap_1()
                                                .child(
                                                    small_btn(
                                                        ("fm-disk-open", ix),
                                                        "開く",
                                                    )
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        |_, _, cx| cx.stop_propagation(),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, _, _, _| {
                                                            this.reveal_folder_in_explorer(
                                                                &dir_reveal,
                                                            );
                                                        },
                                                    )),
                                                )
                                                .child(
                                                    small_btn(
                                                        ("fm-disk-rescan", ix),
                                                        "再スキャン",
                                                    )
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        |_, _, cx| cx.stop_propagation(),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.start_import(
                                                                vec![PathBuf::from(&dir_rescan)],
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                                ),
                                        )
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id("btn-fm-disk-del")
                                                .px_3()
                                                .py_1p5()
                                                .rounded_md()
                                                .text_size(px(12.0))
                                                .cursor_pointer()
                                                .bg(if sel_disk_count > 0 {
                                                    rgb(theme::DANGER)
                                                } else {
                                                    rgb(theme::BG_CHIP)
                                                })
                                                .text_color(if sel_disk_count > 0 {
                                                    rgb(0xFFFFFF)
                                                } else {
                                                    rgb(theme::TEXT_MUTED)
                                                })
                                                .child(if sel_disk_count > 0 {
                                                    format!("選択 ({sel_disk_count}) をDBから削除")
                                                } else {
                                                    "選択フォルダをDBから削除".to_string()
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if !this.selected_disk_folders.is_empty() {
                                                        this.manage_delete_confirm =
                                                            Some(ManageDeleteKind::DiskFolders(
                                                                this.selected_disk_folders.clone(),
                                                            ));
                                                        cx.notify();
                                                    }
                                                })),
                                        )
                                        .when(sel_disk_count > 0, |el| {
                                            el.child(
                                                small_btn(
                                                    "btn-fm-disk-watch",
                                                    "自動監視に追加",
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let paths =
                                                        this.selected_disk_folders.clone();
                                                    this.add_watch_folders_batch(&paths, cx);
                                                })),
                                            )
                                        }),
                                )
                                .when(total_missing > 0, |el| {
                                    el.child(
                                        div()
                                            .id("btn-fm-rm-missing")
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_md()
                                            .bg(rgb(theme::DANGER_BG))
                                            .border_1()
                                            .border_color(rgb(theme::DANGER))
                                            .text_size(px(11.5))
                                            .text_color(rgb(theme::DANGER))
                                            .cursor_pointer()
                                            .child(format!(
                                                "リンク切れ ({total_missing}) を削除"
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.manage_delete_confirm =
                                                    Some(ManageDeleteKind::MissingImages(
                                                        total_missing,
                                                    ));
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                    })
                    .when(tab == ManageViewTab::Groups, |el| {
                        let all_group_ids: Vec<i64> =
                            flat_groups.iter().map(|(f, _)| f.id).collect();
                        let mut group_elements = Vec::new();
                        if !flat_groups.is_empty() {
                            let first_id = flat_groups[0].0.id;
                            group_elements.push(
                                fm_group_drop_bar(
                                    ("fm-grp-bar-top", 0usize),
                                    8.0,
                                    6.0,
                                    None,
                                    Some(first_id),
                                    cx,
                                )
                                .into_any_element(),
                            );
                        }
                        let len = flat_groups.len();
                        let next_meta: Vec<Option<(Option<i64>, i64, usize)>> = (0..len)
                            .map(|idx| {
                                flat_groups
                                    .get(idx + 1)
                                    .map(|(nf, nd)| (nf.parent_id, nf.id, *nd))
                            })
                            .collect();
                        for (idx, (f, depth)) in flat_groups.into_iter().enumerate() {
                            let fid = f.id;
                            let fname = f.name.clone();
                            let selected = self.selected_manage_group_ids.contains(&fid);
                            let indent = px((depth as f32) * 16.0 + 8.0);
                            group_elements.push(
                                div()
                                    .id(("fm-grp-row", fid as usize))
                                    .w_full()
                                    .pl(indent)
                                    .pr_2()
                                    .py_1p5()
                                    .rounded_sm()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .bg(if selected {
                                        rgb(theme::BG_SELECTED)
                                    } else {
                                        rgb(theme::BG_CARD)
                                    })
                                    .border_1()
                                    .border_color(if selected {
                                        rgb(theme::BORDER_ACTIVE)
                                    } else {
                                        rgb(theme::BORDER_SUBTLE)
                                    })
                                    .cursor_pointer()
                                    .drag_over::<DragFolder>(|style, _, _, _| {
                                        style
                                            .bg(rgb(theme::BG_SELECTED))
                                            .border_color(rgb(theme::BORDER_ACTIVE))
                                    })
                                    .on_drag(
                                        DragFolder::new(fid, fname),
                                        |info: &DragFolder, position, _, cx| {
                                            cx.new(|_| info.clone().with_position(position))
                                        },
                                    )
                                    .on_drop(cx.listener(move |this, drag: &DragFolder, _, cx| {
                                        this.move_folder_at(drag.id, Some(fid), None, cx);
                                    }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(pos) = this
                                            .selected_manage_group_ids
                                            .iter()
                                            .position(|&id| id == fid)
                                        {
                                            this.selected_manage_group_ids.remove(pos);
                                        } else {
                                            this.selected_manage_group_ids.push(fid);
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(theme::TEXT_MUTED))
                                                    .child("⋮⋮"),
                                            )
                                            .child(checkbox_box(selected))
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .child(f.name),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(theme::TEXT_MUTED))
                                                    .child(format!("{} 件", f.image_count)),
                                            )
                                            .child(
                                                small_btn(
                                                    ("fm-grp-rename", fid as usize),
                                                    "名前変更",
                                                )
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.open_rename_group_dialog(
                                                            fid, window, cx,
                                                        );
                                                    },
                                                )),
                                            ),
                                    )
                                    .into_any_element(),
                            );

                            let is_last = idx + 1 == len;
                            let (bar_parent, bar_before, bar_indent) =
                                if let Some((next_parent, next_id, next_d)) = next_meta[idx] {
                                    if next_d > 0 {
                                        (
                                            next_parent,
                                            Some(next_id),
                                            (next_d as f32) * 16.0 + 8.0,
                                        )
                                    } else {
                                        (None, Some(next_id), 8.0)
                                    }
                                } else {
                                    (None, None, 8.0)
                                };

                            group_elements.push(
                                fm_group_drop_bar(
                                    ("fm-grp-bar-after", idx),
                                    bar_indent,
                                    if is_last { 14.0 } else { 6.0 },
                                    bar_parent,
                                    bar_before,
                                    cx,
                                )
                                .into_any_element(),
                            );
                        }
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .child(
                                    small_btn("btn-fm-grp-sel-all", "すべて選択").on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.selected_manage_group_ids = all_group_ids.clone();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    small_btn("btn-fm-grp-sel-clear", "選択解除").on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.selected_manage_group_ids.clear();
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .id("fm-group-list")
                                .w_full()
                                .h(px(330.0))
                                .overflow_y_scroll()
                                .p_1p5()
                                .rounded_md()
                                .bg(rgb(theme::BG_INPUT))
                                .border_1()
                                .border_color(rgb(theme::BORDER))
                                .flex()
                                .flex_col()
                                .when(len == 0, |el| {
                                    el.child(
                                        div()
                                            .p_4()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .text_center()
                                            .child("グループがありません"),
                                    )
                                })
                                .children(group_elements),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_start()
                                .child(
                                    div()
                                        .id("btn-fm-grp-del")
                                        .px_3()
                                        .py_1p5()
                                        .rounded_md()
                                        .text_size(px(12.0))
                                        .cursor_pointer()
                                        .bg(if sel_group_count > 0 {
                                            rgb(theme::DANGER)
                                        } else {
                                            rgb(theme::BG_CHIP)
                                        })
                                        .text_color(if sel_group_count > 0 {
                                            rgb(0xFFFFFF)
                                        } else {
                                            rgb(theme::TEXT_MUTED)
                                        })
                                        .child(if sel_group_count > 0 {
                                            format!("選択グループ ({sel_group_count}) を一括削除")
                                        } else {
                                            "選択グループを一括削除".to_string()
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.selected_manage_group_ids.is_empty() {
                                                this.manage_delete_confirm =
                                                    Some(ManageDeleteKind::Groups(
                                                        this.selected_manage_group_ids.clone(),
                                                    ));
                                                cx.notify();
                                            }
                                        })),
                                ),
                        )
                    }),
            )
    }
}

fn fm_group_drop_bar(
    id: impl Into<gpui::ElementId>,
    indent_px: f32,
    height_px: f32,
    parent_id: Option<i64>,
    before_id: Option<i64>,
    cx: &mut Context<MistDeckApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .ml(px(indent_px))
        .mr_1()
        .h(px(height_px))
        .bg(rgba(0x00000001))
        .border_t_2()
        .border_color(rgba(0x00000000))
        .drag_over::<DragFolder>(|style, _, _, _| style.border_color(rgb(theme::ACCENT)))
        .on_drop(cx.listener(move |this, drag: &DragFolder, _, cx| {
            this.move_folder_at(drag.id, parent_id, before_id, cx);
        }))
}
