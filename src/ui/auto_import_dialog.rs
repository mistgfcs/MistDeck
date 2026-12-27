use gpui::{Context, MouseButton, Window, canvas, div, prelude::*, px, rgb, rgba};

use super::icons::{ICON_GROUP_SVG, icon_svg};
use super::widgets::{compute_popup_placement, flatten_folders_tree, small_btn, toggle_switch};
use super::{MistDeckApp, theme};

impl MistDeckApp {
    pub fn render_auto_import_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let folder_map = self.folder_name_map();
        let cam = self.camera_sync.clone();
        let cam_target_label = cam
            .target_folder_id
            .and_then(|id| folder_map.get(&id).cloned())
            .unwrap_or_else(|| s.none.to_string());
        let folder_ids: Vec<i64> = self.folders.iter().map(|f| f.id).collect();
        let watches = self.watch_folders.clone();
        let cam_grp_btn_bounds = self.camera_group_btn_bounds.clone();
        let cam_grp_active = self.camera_group_picker_open || cam.target_folder_id.is_some();

        div()
            .id("auto-import-backdrop")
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
                    this.auto_import_dialog_open = false;
                    this.camera_group_picker_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("auto-import-panel")
                    .w(px(560.0))
                    .p_4()
                    .rounded_lg()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_4()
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
                                    .child(s.ai_title),
                            )
                            .child(
                                div()
                                    .id("btn-ai-close")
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
                                        this.auto_import_dialog_open = false;
                                        this.camera_group_picker_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Watch folders section
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                            .child(s.ai_watch_section),
                                    )
                                    .child(
                                        div()
                                            .id("btn-add-watch-folder")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_sm()
                                            .bg(rgb(theme::ACCENT))
                                            .text_size(px(11.5))
                                            .text_color(rgb(0xFFFFFF))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                                            .child(s.ai_add_watch)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_add_watch_folder_dialog(cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("watch-folder-list")
                                    .w_full()
                                    .max_h(px(170.0))
                                    .overflow_y_scroll()
                                    .p_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .when(watches.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .p_3()
                                                .text_size(px(11.5))
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .text_center()
                                                .child(
                                                    s.ai_no_watch_hint,
                                                ),
                                        )
                                    })
                                    .children(watches.into_iter().map(|wf| {
                                        let wid = wf.id;
                                        let enabled = wf.enabled;
                                        let target_label = wf
                                            .target_folder_id
                                            .and_then(|id| folder_map.get(&id).cloned())
                                            .unwrap_or_else(|| s.none.to_string());
                                        let cycle_ids = folder_ids.clone();
                                        let cur_target = wf.target_folder_id;
                                        div()
                                            .id(("wf-row", wid as usize))
                                            .px_2()
                                            .py_1p5()
                                            .rounded_sm()
                                            .bg(rgb(theme::BG_CARD))
                                            .border_1()
                                            .border_color(rgb(theme::BORDER_SUBTLE))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id(("wf-toggle", wid as usize))
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .text_size(px(10.5))
                                                    .cursor_pointer()
                                                    .bg(if enabled {
                                                        rgb(theme::ACCENT)
                                                    } else {
                                                        rgb(theme::BG_CHIP)
                                                    })
                                                    .text_color(if enabled {
                                                        rgb(0xFFFFFF)
                                                    } else {
                                                        rgb(theme::TEXT_MUTED)
                                                    })
                                                    .child(if enabled { s.ai_enabled } else { s.ai_paused })
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.toggle_watch_folder(
                                                                wid, !enabled, cx,
                                                            );
                                                        },
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_size(px(11.5))
                                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                                    .child(wf.path),
                                            )
                                            .child(
                                                small_btn(
                                                    ("wf-target", wid as usize),
                                                    lang.fmt_watch_target(&target_label),
                                                )
                                                .on_click(cx.listener(
                                                    move |this, _, _, cx| {
                                                        let next = cycle_optional_id(
                                                            cur_target,
                                                            &cycle_ids,
                                                        );
                                                        this.set_watch_folder_target(wid, next, cx);
                                                    },
                                                )),
                                            )
                                            .child(
                                                div()
                                                    .id(("wf-del", wid as usize))
                                                    .w(px(20.0))
                                                    .h(px(20.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded_sm()
                                                    .text_size(px(12.5))
                                                    .text_color(rgb(theme::TEXT_MUTED))
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(rgb(theme::DANGER_BG))
                                                            .text_color(rgb(theme::DANGER))
                                                    })
                                                    .child("×")
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.remove_watch_folder(wid, cx);
                                                        },
                                                    )),
                                            )
                                    })),
                            ),
                    )
                    // Camera sync section
                    .child(
                        div()
                            .pt_3()
                            .border_t_1()
                            .border_color(rgb(theme::BORDER))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                            .child(s.ai_camera_section),
                                    )
                                    .child(
                                        toggle_switch("btn-cam-toggle", cam.enabled).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.camera_sync.enabled =
                                                    !this.camera_sync.enabled;
                                                this.persist_camera_sync_settings();
                                                this.wake_auto_import_monitor();
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(
                                        s.ai_camera_desc,
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .px_2()
                                            .py_1()
                                            .rounded_sm()
                                            .bg(rgb(theme::BG_INPUT))
                                            .border_1()
                                            .border_color(rgb(theme::BORDER))
                                            .text_size(px(11.5))
                                            .text_color(if cam.dest_dir.is_empty() {
                                                rgb(theme::TEXT_MUTED)
                                            } else {
                                                rgb(theme::TEXT_PRIMARY)
                                            })
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(if cam.dest_dir.is_empty() {
                                                s.ai_camera_dest_unset.to_string()
                                            } else {
                                                cam.dest_dir.clone()
                                            }),
                                    )
                                    .child(
                                        small_btn("btn-cam-pick-dest", s.ai_pick_folder)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_camera_dest_dialog(cx);
                                            })),
                                    ),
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
                                                    .id("btn-cam-date-org")
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_sm()
                                                    .text_size(px(11.0))
                                                    .cursor_pointer()
                                                    .bg(if cam.organize_by_date {
                                                        rgb(theme::BG_SELECTED)
                                                    } else {
                                                        rgb(theme::BG_CHIP)
                                                    })
                                                    .border_1()
                                                    .border_color(if cam.organize_by_date {
                                                        rgb(theme::BORDER_ACTIVE)
                                                    } else {
                                                        rgb(theme::BORDER)
                                                    })
                                                    .text_color(if cam.organize_by_date {
                                                        rgb(theme::TEXT_PRIMARY)
                                                    } else {
                                                        rgb(theme::TEXT_SECONDARY)
                                                    })
                                                    .child(s.ai_organize_date)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.camera_sync.organize_by_date =
                                                            !this.camera_sync.organize_by_date;
                                                        this.persist_camera_sync_settings();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-cam-target-grp")
                                                    .relative()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_sm()
                                                    .cursor_pointer()
                                                    .whitespace_nowrap()
                                                    .text_size(px(11.0))
                                                    .bg(if cam_grp_active {
                                                        rgb(theme::BG_SELECTED)
                                                    } else {
                                                        rgb(theme::BG_CHIP)
                                                    })
                                                    .border_1()
                                                    .border_color(if cam_grp_active {
                                                        rgb(theme::BORDER_ACTIVE)
                                                    } else {
                                                        rgb(theme::BORDER)
                                                    })
                                                    .text_color(if cam_grp_active {
                                                        rgb(theme::TEXT_PRIMARY)
                                                    } else {
                                                        rgb(theme::TEXT_SECONDARY)
                                                    })
                                                    .hover(|s| {
                                                        if cam_grp_active {
                                                            s
                                                        } else {
                                                            s.bg(rgb(theme::BG_CHIP_HOVER))
                                                                .text_color(rgb(theme::TEXT_PRIMARY))
                                                        }
                                                    })
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation();
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.camera_group_picker_open =
                                                            !this.camera_group_picker_open;
                                                        if this.camera_group_picker_open {
                                                            this.camera_group_picker_query.clear();
                                                            this.camera_group_search_input.update(
                                                                cx,
                                                                |inp, cx| inp.clear(cx),
                                                            );
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        canvas(
                                                            move |bounds, _, _| {
                                                                cam_grp_btn_bounds.set(bounds)
                                                            },
                                                            |_, _, _, _| {},
                                                        )
                                                        .absolute()
                                                        .inset_0(),
                                                    )
                                                    .child(icon_svg(
                                                        ICON_GROUP_SVG,
                                                        12.0,
                                                        if cam_grp_active {
                                                            theme::TEXT_PRIMARY
                                                        } else {
                                                            theme::TEXT_SECONDARY
                                                        },
                                                    ))
                                                    .child(lang.fmt_cam_group_btn(&cam_target_label)),
                                            ),
                                    )
                                    .child(
                                        small_btn("btn-cam-check-now", s.ai_check_now).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.wake_auto_import_monitor();
                                                this.set_status(
                                                    this.language.s().ai_checking_status,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ),
                            ),
                    ),
            )
    }

    pub fn render_camera_group_picker_menu(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.language.s();
        let selected_gid = self.camera_sync.target_folder_id;
        let query = self.camera_group_picker_query.trim().to_lowercase();
        let has_query = !query.is_empty();
        let has_children: std::collections::HashSet<i64> = self
            .folders
            .iter()
            .filter_map(|f| f.parent_id)
            .collect();
        let mut flat = Vec::new();
        flatten_folders_tree(&self.folders, None, 0, &mut flat);
        let filtered: Vec<_> = flat
            .into_iter()
            .filter(|(f, _)| !has_query || f.name.to_lowercase().contains(&query))
            .collect();

        let vp = window.viewport_size();
        let panel_w = 280.0_f32;
        let btn_bounds = self.camera_group_btn_bounds.get();
        let placement = compute_popup_placement(
            window,
            btn_bounds,
            panel_w,
            false,
            true,
            260.0,
            84.0,
            100.0,
            260.0,
            (vp.width.as_f32() - panel_w) * 0.5,
            180.0,
        );
        let x = placement.x;
        let list_max_h = placement.list_max_h;

        div()
            .id("cam-grp-picker-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.camera_group_picker_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("cam-grp-picker-panel")
                    .absolute()
                    .map(|el| {
                        if let Some(bottom_px) = placement.bottom {
                            el.bottom(px(bottom_px))
                        } else {
                            el.top(px(placement.top.unwrap_or(180.0)))
                        }
                    })
                    .left(px(x))
                    .w(px(panel_w))
                    .p_2()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_1p5()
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
                                    .px_1()
                                    .text_size(px(10.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(s.ai_target_group_title),
                            )
                            .when(selected_gid.is_some(), |el| {
                                el.child(
                                    div()
                                        .id("btn-cam-grp-clear")
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .text_size(px(11.0))
                                        .text_color(rgb(theme::ACCENT))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                        .child(s.clear)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.camera_sync.target_folder_id = None;
                                            this.persist_camera_sync_settings();
                                            this.camera_group_picker_open = false;
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    // Search
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(div().flex_1().child(self.camera_group_search_input.clone()))
                            .when(has_query, |el| {
                                el.child(
                                    div()
                                        .id("btn-cam-grp-search-clear")
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .text_size(px(11.5))
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .hover(|s| s.text_color(rgb(theme::TEXT_PRIMARY)))
                                        .child("×")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.camera_group_search_input
                                                .update(cx, |inp, cx| inp.clear(cx));
                                        })),
                                )
                            }),
                    )
                    // Group list
                    .child(
                        div()
                            .id("cam-grp-picker-list")
                            .w_full()
                            .max_h(px(list_max_h))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child({
                                let active = selected_gid.is_none();
                                div()
                                    .id("cam-grp-opt-none")
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(if active {
                                        rgb(theme::BG_SELECTED)
                                    } else {
                                        rgb(theme::BG_CARD)
                                    })
                                    .hover(|s| {
                                        if active {
                                            s
                                        } else {
                                            s.bg(rgb(theme::BG_CARD_HOVER))
                                        }
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.camera_sync.target_folder_id = None;
                                        this.persist_camera_sync_settings();
                                        this.camera_group_picker_open = false;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(12.0))
                                            .flex_shrink_0()
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme::ACCENT))
                                            .child(if active { "✓" } else { "" }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(if active {
                                                rgb(theme::TEXT_PRIMARY)
                                            } else {
                                                rgb(theme::TEXT_SECONDARY)
                                            })
                                            .child(s.none),
                                    )
                            })
                            .when(filtered.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px_2()
                                        .py_2()
                                        .text_size(px(11.5))
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .child(if has_query {
                                            s.no_matching_groups
                                        } else {
                                            s.fm_no_groups
                                        }),
                                )
                            })
                            .children(filtered.into_iter().map(|(f, depth)| {
                                let fid = f.id;
                                let active = selected_gid == Some(fid);
                                let count_label = f.format_count(has_children.contains(&fid));
                                let indent = px(if has_query {
                                    8.0
                                } else {
                                    (depth as f32) * 14.0 + 8.0
                                });
                                div()
                                    .id(("cam-grp-opt", fid as usize))
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_1()
                                    .pl(indent)
                                    .pr_2()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(if active {
                                        rgb(theme::BG_SELECTED)
                                    } else {
                                        rgb(theme::BG_CARD)
                                    })
                                    .hover(|s| {
                                        if active {
                                            s
                                        } else {
                                            s.bg(rgb(theme::BG_CARD_HOVER))
                                        }
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.camera_sync.target_folder_id = Some(fid);
                                        this.persist_camera_sync_settings();
                                        this.camera_group_picker_open = false;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(
                                                div()
                                                    .w(px(12.0))
                                                    .flex_shrink_0()
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(theme::ACCENT))
                                                    .child(if active { "✓" } else { "" }),
                                            )
                                            .child(
                                                div().flex_shrink_0().child(icon_svg(
                                                    ICON_GROUP_SVG,
                                                    12.0,
                                                    if active {
                                                        theme::TEXT_PRIMARY
                                                    } else {
                                                        theme::TEXT_SECONDARY
                                                    },
                                                )),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_size(px(12.0))
                                                    .text_color(if active {
                                                        rgb(theme::TEXT_PRIMARY)
                                                    } else {
                                                        rgb(theme::TEXT_SECONDARY)
                                                    })
                                                    .child(f.name),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .whitespace_nowrap()
                                            .text_size(px(10.5))
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .child(count_label),
                                    )
                            })),
                    ),
            )
    }
}

fn cycle_optional_id(current: Option<i64>, ids: &[i64]) -> Option<i64> {
    if ids.is_empty() {
        return None;
    }
    match current {
        None => Some(ids[0]),
        Some(cur) => match ids.iter().position(|&id| id == cur) {
            Some(ix) if ix + 1 < ids.len() => Some(ids[ix + 1]),
            _ => None,
        },
    }
}
