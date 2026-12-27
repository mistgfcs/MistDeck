use std::collections::{HashMap, HashSet};

use gpui::{Context, Focusable, MouseButton, MouseDownEvent, div, prelude::*, px, rgb, rgba};

use crate::model::{Folder, SmartFilter};

use super::icons::{ICON_GROUP_SVG, icon_svg};
use super::{DragFolder, DragImages, MistDeckApp, theme};

fn flatten_folders(
    folders: &[Folder],
    parent_id: Option<i64>,
    depth: usize,
    visible: Option<&HashSet<i64>>,
    collapsed: &HashSet<i64>,
    out: &mut Vec<(Folder, usize)>,
) {
    for f in folders {
        if f.parent_id == parent_id {
            if visible.is_some_and(|v| !v.contains(&f.id)) {
                continue;
            }
            out.push((f.clone(), depth));
            if visible.is_some() || !collapsed.contains(&f.id) {
                flatten_folders(folders, Some(f.id), depth + 1, visible, collapsed, out);
            }
        }
    }
}

fn compute_visible_folder_ids(folders: &[Folder], query: &str) -> Option<HashSet<i64>> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    let parent_map: HashMap<i64, Option<i64>> = folders.iter().map(|f| (f.id, f.parent_id)).collect();
    let mut visible = HashSet::new();
    for f in folders {
        if f.name.to_lowercase().contains(&q) {
            let mut cur = Some(f.id);
            while let Some(id) = cur {
                if !visible.insert(id) {
                    break;
                }
                cur = parent_map.get(&id).copied().flatten();
            }
        }
    }
    Some(visible)
}

impl MistDeckApp {
    pub fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let stats = self.stats;
        let smart = self.filter.smart;
        let creating_folder = self.creating_folder_parent.is_some();

        let folder_q = self.folder_filter_query.clone();
        let visible_folders = compute_visible_folder_ids(&self.folders, &folder_q);
        let has_children: HashSet<i64> = self
            .folders
            .iter()
            .filter_map(|f| f.parent_id)
            .collect();
        let mut flat_folders = Vec::new();
        flatten_folders(
            &self.folders,
            None,
            0,
            visible_folders.as_ref(),
            &self.collapsed_groups,
            &mut flat_folders,
        );
        let has_folder_q = !folder_q.trim().is_empty();

        let smart_items = [
            ("smart-all", SmartFilter::All, s.smart_all, stats.total),
            ("smart-uncat", SmartFilter::Uncategorized, s.uncategorized, stats.uncategorized),
            ("smart-untag", SmartFilter::Untagged, s.smart_untagged, stats.untagged),
            ("smart-fav", SmartFilter::Favorites, s.smart_favorites, stats.favorites),
            ("smart-missing", SmartFilter::Missing, s.smart_missing, stats.missing),
        ];

        let mut group_elements = Vec::new();
        if !flat_folders.is_empty() {
            let first_id = flat_folders[0].0.id;
            group_elements.push(
                group_drop_bar(
                    ("group-bar-top", 0usize),
                    6.0,
                    6.0,
                    None,
                    Some(first_id),
                    cx,
                )
                .into_any_element(),
            );
        }

        let len = flat_folders.len();
        for (idx, (folder, depth)) in flat_folders.iter().enumerate() {
            let fid = folder.id;
            let fname = folder.name.clone();
            let active = smart == SmartFilter::Folder(fid);
            let is_parent = has_children.contains(&fid);
            let indent = px((*depth as f32) * 16.0 + 6.0);
            group_elements.push(
                div()
                    .id(("folder-row", fid as usize))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .pl(indent)
                    .pr_1()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if active {
                        rgb(theme::BG_SELECTED)
                    } else {
                        rgb(theme::BG_SIDEBAR)
                    })
                    .border_1()
                    .border_color(if active {
                        rgb(theme::BORDER_ACTIVE)
                    } else {
                        rgb(theme::BG_SIDEBAR)
                    })
                    .hover(|s| {
                        if active {
                            s
                        } else {
                            s.bg(rgb(theme::BG_CARD_HOVER))
                        }
                    })
                    .drag_over::<DragImages>(|style, _, _, _| {
                        style
                            .bg(rgb(theme::BG_SELECTED))
                            .border_color(rgb(theme::BORDER_ACTIVE))
                    })
                    .drag_over::<DragFolder>(|style, _, _, _| {
                        style
                            .bg(rgb(theme::BG_SELECTED))
                            .border_color(rgb(theme::BORDER_ACTIVE))
                    })
                    .on_drag(
                        DragFolder::new(fid, fname, lang),
                        |info: &DragFolder, position, _, cx| {
                            cx.new(|_| info.clone().with_position(position))
                        },
                    )
                    .on_drop(cx.listener(move |this, drag: &DragImages, _, cx| {
                        let ids = if drag.ids.len() == 1
                            && this.selected_ids.len() > 1
                            && this.selected_ids.contains(&drag.ids[0])
                        {
                            this.selected_ids.clone()
                        } else {
                            drag.ids.clone()
                        };
                        this.assign_images_to_folder(&ids, fid, cx);
                    }))
                    .on_drop(cx.listener(move |this, drag: &DragFolder, _, cx| {
                        this.move_folder_at(drag.id, Some(fid), None, cx);
                    }))
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                        if is_parent && event.click_count() >= 2 {
                            this.toggle_group_collapse(fid, cx);
                        } else {
                            this.set_smart_filter(SmartFilter::Folder(fid), cx);
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.menu_open = false;
                            this.display_menu_open = false;
                            this.color_picker_open = false;
                            this.tag_picker_mode = None;
                            this.card_context_menu = None;
                            this.group_context_menu = Some((fid, event.position));
                            cx.notify();
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .gap_1()
                            .child(if is_parent {
                                let is_collapsed = self.collapsed_groups.contains(&fid);
                                div()
                                    .id(("group-toggle", fid as usize))
                                    .w(px(14.0))
                                    .h(px(16.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_sm()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .hover(|s| {
                                        s.bg(rgb(theme::BG_CHIP_HOVER))
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                    })
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_group_collapse(fid, cx);
                                    }))
                                    .child(if is_collapsed { "▸" } else { "▾" })
                                    .into_any_element()
                            } else {
                                div()
                                    .w(px(14.0))
                                    .h(px(16.0))
                                    .flex_shrink_0()
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon_svg(
                                        ICON_GROUP_SVG,
                                        13.0,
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
                                    .text_size(px(12.5))
                                    .text_color(if active {
                                        rgb(theme::TEXT_PRIMARY)
                                    } else {
                                        rgb(theme::TEXT_SECONDARY)
                                    })
                                    .child(folder.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .pr_1()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(folder.format_count(is_parent)),
                    )
                    .into_any_element(),
            );

            let is_last = idx + 1 == len;
            let (bar_parent, bar_before, bar_indent) = if let Some((next_f, next_d)) =
                flat_folders.get(idx + 1)
            {
                if *next_d > 0 {
                    (
                        next_f.parent_id,
                        Some(next_f.id),
                        (*next_d as f32) * 16.0 + 6.0,
                    )
                } else {
                    (None, Some(next_f.id), 6.0)
                }
            } else {
                (None, None, 6.0)
            };

            group_elements.push(
                group_drop_bar(
                    ("group-bar-after", idx),
                    bar_indent,
                    if is_last { 14.0 } else { 6.0 },
                    bar_parent,
                    bar_before,
                    cx,
                )
                .into_any_element(),
            );
        }

        let first_root_id = flat_folders.first().map(|(f, _)| f.id);

        div()
            .id("sidebar")
            .w(px(self.sidebar_width))
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .bg(rgb(theme::BG_SIDEBAR))
            .p_2()
            .flex()
            .flex_col()
            .gap_3()
            // Smart views
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(section_label(s.section_library))
                    .children(smart_items.into_iter().map(|(id, sf, label, count)| {
                        let active = smart == sf;
                        let is_missing_warn = matches!(sf, SmartFilter::Missing) && count > 0;
                        div()
                            .id(id)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if active {
                                rgb(theme::BG_SELECTED)
                            } else {
                                rgb(theme::BG_SIDEBAR)
                            })
                            .hover(|s| {
                                if active {
                                    s
                                } else {
                                    s.bg(rgb(theme::BG_CARD_HOVER))
                                }
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_smart_filter(sf, cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(if is_missing_warn {
                                        rgb(theme::DANGER)
                                    } else if active {
                                        rgb(theme::TEXT_PRIMARY)
                                    } else {
                                        rgb(theme::TEXT_SECONDARY)
                                    })
                                    .child(label),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(if is_missing_warn {
                                        rgb(theme::DANGER)
                                    } else {
                                        rgb(theme::TEXT_MUTED)
                                    })
                                    .child(count.to_string()),
                            )
                    })),
            )
            // Virtual folders (supports D&D for images and folder nesting)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .id("folder-root-drop")
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(theme::BG_SIDEBAR))
                            .drag_over::<DragFolder>(|style, _, _, _| {
                                style
                                    .bg(rgb(theme::BG_SELECTED))
                                    .border_color(rgb(theme::BORDER_ACTIVE))
                            })
                            .on_drop(cx.listener(move |this, drag: &DragFolder, _, cx| {
                                this.move_folder_at(drag.id, None, first_root_id, cx);
                            }))
                            .child(section_label(s.section_groups))
                            .child(
                                div()
                                    .id("btn-new-root-folder")
                                    .px_1p5()
                                    .rounded_sm()
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgb(theme::BG_CHIP_HOVER))
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                    })
                                    .child("＋")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.creating_folder_parent = Some(None);
                                        this.new_folder_input.update(cx, |inp, cx| {
                                            inp.set_text("", cx);
                                            window.focus(&inp.focus_handle(cx), cx);
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Folder filter box
                    .when(!self.folders.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .px_1()
                                .child(div().flex_1().child(self.folder_filter_input.clone()))
                                .when(has_folder_q, |el| {
                                    el.child(
                                        div()
                                            .id("btn-clear-folder-filter")
                                            .px_1()
                                            .py_0p5()
                                            .rounded_sm()
                                            .cursor_pointer()
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .hover(|s| s.text_color(rgb(theme::TEXT_PRIMARY)))
                                            .child("×")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.folder_filter_input
                                                    .update(cx, |inp, cx| inp.clear(cx));
                                            })),
                                    )
                                }),
                        )
                    })
                    .when(creating_folder, |el| {
                        el.child(
                            div()
                                .px_1()
                                .py_1()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(self.new_folder_input.clone())
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .justify_end()
                                        .child(
                                            div()
                                                .id("btn-folder-cancel")
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_size(px(11.0))
                                                .bg(rgb(theme::BG_CHIP))
                                                .text_color(rgb(theme::TEXT_SECONDARY))
                                                .cursor_pointer()
                                                .child(s.cancel)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.creating_folder_parent = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("btn-folder-create")
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_size(px(11.0))
                                                .bg(rgb(theme::ACCENT))
                                                .text_color(rgb(0xFFFFFF))
                                                .cursor_pointer()
                                                .child(s.create)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let name = this
                                                        .new_folder_input
                                                        .read(cx)
                                                        .text()
                                                        .to_string();
                                                    if let Some(pid) = this.creating_folder_parent {
                                                        this.create_folder(&name, pid, cx);
                                                    }
                                                })),
                                        ),
                                ),
                        )
                    })
                    .when(flat_folders.is_empty() && !creating_folder, |el| {
                        el.child(
                            div()
                                .px_2()
                                .py_1()
                                .text_size(px(11.5))
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(if has_folder_q {
                                    s.no_matching_groups
                                } else {
                                    s.no_groups_hint
                                }),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .id("group-list-scroll")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.group_scroll_handle)
                                    .pr_3()
                                    .flex()
                                    .flex_col()
                                    .children(group_elements),
                            )
                            .child(self.render_group_scrollbar(cx)),
                    ),
            )
    }
}

fn section_label(label: &'static str) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .text_size(px(11.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_MUTED))
        .child(label)
}

fn group_drop_bar(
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
