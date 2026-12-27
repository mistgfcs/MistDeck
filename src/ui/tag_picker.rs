use std::collections::{HashMap, HashSet};

use gpui::{Context, Focusable, MouseButton, Window, div, prelude::*, px, rgb, rgba};

use crate::model::{Tag, TagGroupFilter};

use super::icons::{ICON_TRASH_SVG, icon_svg};
use super::widgets::{assign_chip, compute_popup_placement, popup_section_label, tg_nav_row};
use super::{DragTag, MistDeckApp, TagPickerMode, theme};

impl MistDeckApp {
    pub(super) fn render_tag_picker_menu(
        &self,
        mode: TagPickerMode,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_inspector = mode == TagPickerMode::Inspector;
        let selected_count = self.selected_ids.len();
        let checked_tags: HashSet<i64> = match mode {
            TagPickerMode::Filter => self.filter.tag_ids.iter().copied().collect(),
            TagPickerMode::Inspector => {
                if selected_count == 1 {
                    self.selected_image()
                        .map(|r| r.tag_ids.iter().copied().collect())
                        .unwrap_or_default()
                } else if selected_count > 1 {
                    let mut iter = self
                        .images
                        .iter()
                        .filter(|img| self.selected_ids.contains(&img.id));
                    if let Some(first) = iter.next() {
                        let mut common: HashSet<i64> = first.tag_ids.iter().copied().collect();
                        for img in iter {
                            common.retain(|tid| img.tag_ids.contains(tid));
                        }
                        common
                    } else {
                        HashSet::new()
                    }
                } else {
                    HashSet::new()
                }
            }
        };
        let s = self.language.s();
        let header_label = match mode {
            TagPickerMode::Filter => s.filter_tags,
            TagPickerMode::Inspector if selected_count > 1 => s.tp_batch_add_tag,
            TagPickerMode::Inspector => s.tp_add_tag,
        };
        let show_clear_btn = mode == TagPickerMode::Filter && !self.filter.tag_ids.is_empty();
        let group_filter = self.selected_tag_group_filter;
        let creating_tg = self.creating_tag_group;
        let assigning_tid = self.assigning_tag_group_id;
        let tag_q = self.tag_filter_query.trim().to_lowercase();
        let has_tag_q = !tag_q.is_empty();
        let ungrouped_count = self.tags.iter().filter(|t| t.group_id.is_none()).count();
        let filtered_tags: Vec<Tag> = self
            .tags
            .iter()
            .filter(|t| match group_filter {
                TagGroupFilter::All => true,
                TagGroupFilter::Ungrouped => t.group_id.is_none(),
                TagGroupFilter::Group(gid) => t.group_id == Some(gid),
            })
            .filter(|t| tag_q.is_empty() || t.name.to_lowercase().contains(&tag_q))
            .cloned()
            .collect();
        let tag_groups = self.tag_groups.clone();
        let tg_name_map: HashMap<i64, String> =
            tag_groups.iter().map(|g| (g.id, g.name.clone())).collect();

        let vp = window.viewport_size();
        let panel_w = 468.0_f32;
        let btn_bounds = match mode {
            TagPickerMode::Filter => self.tag_picker_btn_bounds.get(),
            TagPickerMode::Inspector => self.inspector_tag_btn_bounds.get(),
        };
        let placement = compute_popup_placement(
            window,
            btn_bounds,
            panel_w,
            is_inspector,
            is_inspector,
            300.0,
            88.0,
            100.0,
            280.0,
            if is_inspector { vp.width.as_f32() - panel_w - 16.0 } else { 320.0 },
            if is_inspector { 120.0 } else { 78.0 },
        );
        let x = placement.x;
        let list_max_h = placement.list_max_h;
        let selected_group_id = match group_filter {
            TagGroupFilter::Group(gid) => Some(gid),
            _ => None,
        };

        div()
            .id("tag-picker-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.tag_picker_mode = None;
                    this.assigning_tag_group_id = None;
                    this.creating_tag_group = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("tag-picker-panel")
                    .absolute()
                    .map(|el| {
                        if let Some(bottom_px) = placement.bottom {
                            el.bottom(px(bottom_px))
                        } else {
                            el.top(px(placement.top.unwrap_or(78.0)))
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
                    .flex_row()
                    .gap_2()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Left pane: Tag groups
                    .child(
                        div()
                            .w(px(164.0))
                            .flex_shrink_0()
                            .pr_2()
                            .border_r_1()
                            .border_color(rgb(theme::BORDER))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(popup_section_label(s.tp_tag_groups))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1()
                                            .child({
                                                let del_btn = div()
                                                    .id("btn-del-tag-group")
                                                    .w(px(18.0))
                                                    .h(px(18.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded_sm()
                                                    .child(icon_svg(
                                                        ICON_TRASH_SVG,
                                                        12.0,
                                                        if selected_group_id.is_some() {
                                                            theme::TEXT_SECONDARY
                                                        } else {
                                                            theme::TEXT_MUTED
                                                        },
                                                    ));
                                                if let Some(gid) = selected_group_id {
                                                    del_btn
                                                        .cursor_pointer()
                                                        .hover(|s| {
                                                            s.bg(rgb(theme::DANGER_BG))
                                                                .text_color(rgb(theme::DANGER))
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.delete_tag_group(gid, cx);
                                                            },
                                                        ))
                                                } else {
                                                    del_btn.opacity(0.35)
                                                }
                                            })
                                            .child(
                                                div()
                                                    .id("btn-new-tag-group")
                                                    .w(px(18.0))
                                                    .h(px(18.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded_sm()
                                                    .text_size(px(12.5))
                                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(rgb(theme::BG_CHIP_HOVER))
                                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                                    })
                                                    .child("＋")
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            this.creating_tag_group =
                                                                !this.creating_tag_group;
                                                            if this.creating_tag_group {
                                                                this.new_tag_group_input.update(
                                                                    cx,
                                                                    |inp, cx| {
                                                                        inp.set_text("", cx);
                                                                        window.focus(
                                                                            &inp.focus_handle(cx),
                                                                            cx,
                                                                        );
                                                                    },
                                                                );
                                                            }
                                                            cx.notify();
                                                        },
                                                    )),
                                            ),
                                    ),
                            )
                            .when(creating_tg, |el| {
                                el.child(self.new_tag_group_input.clone())
                            })
                            .child(
                                div()
                                    .id("tg-filter-list")
                                    .max_h(px(list_max_h))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        tg_nav_row(
                                            "tg-opt-all",
                                            s.tp_show_all,
                                            self.tags.len(),
                                            group_filter == TagGroupFilter::All,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.selected_tag_group_filter = TagGroupFilter::All;
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        tg_nav_row(
                                            "tg-opt-ungrouped",
                                            s.uncategorized,
                                            ungrouped_count,
                                            group_filter == TagGroupFilter::Ungrouped,
                                        )
                                        .border_1()
                                        .border_color(rgba(0x00000000))
                                        .drag_over::<DragTag>(|style, _, _, _| {
                                            style
                                                .bg(rgb(theme::BG_SELECTED))
                                                .border_color(rgb(theme::BORDER_ACTIVE))
                                        })
                                        .on_drop(cx.listener(|this, drag: &DragTag, _, cx| {
                                            this.set_tag_group(drag.id, None, cx);
                                        }))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.selected_tag_group_filter =
                                                TagGroupFilter::Ungrouped;
                                            cx.notify();
                                        })),
                                    )
                                    .children(tag_groups.iter().map(|tg| {
                                        let gid = tg.id;
                                        let active = group_filter == TagGroupFilter::Group(gid);
                                        div()
                                            .id(("tg-opt", gid as usize))
                                            .w_full()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_1()
                                            .px_2()
                                            .py_1()
                                            .rounded_sm()
                                            .border_1()
                                            .border_color(rgba(0x00000000))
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
                                            .drag_over::<DragTag>(|style, _, _, _| {
                                                style
                                                    .bg(rgb(theme::BG_SELECTED))
                                                    .border_color(rgb(theme::BORDER_ACTIVE))
                                            })
                                            .on_drop(cx.listener(
                                                move |this, drag: &DragTag, _, cx| {
                                                    this.set_tag_group(drag.id, Some(gid), cx);
                                                },
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.selected_tag_group_filter =
                                                    TagGroupFilter::Group(gid);
                                                cx.notify();
                                            }))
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
                                                    .child(tg.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(theme::TEXT_MUTED))
                                                    .child(tg.tag_count.to_string()),
                                            )
                                    })),
                            ),
                    )
                    // Right pane: Tags within selected group
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(popup_section_label(header_label))
                                    .when(show_clear_btn, |el| {
                                        el.child(
                                            div()
                                                .id("btn-tag-popup-clear")
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_size(px(11.0))
                                                .text_color(rgb(theme::ACCENT))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                                .child(s.tp_clear_selection)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.filter.tag_ids.clear();
                                                    this.reload_images(cx);
                                                })),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .child(div().flex_1().child(self.tag_filter_input.clone()))
                                    .when(has_tag_q, |el| {
                                        el.child(
                                            div()
                                                .id("btn-clear-tag-filter")
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .text_size(px(11.5))
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .hover(|s| s.text_color(rgb(theme::TEXT_PRIMARY)))
                                                .child("×")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.tag_filter_input
                                                        .update(cx, |inp, cx| inp.clear(cx));
                                                })),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id("tag-picker-list")
                                    .w_full()
                                    .max_h(px(list_max_h))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .when(filtered_tags.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .px_2()
                                                .py_2()
                                                .text_size(px(11.5))
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .child(if has_tag_q {
                                                    s.tp_no_matching_tags
                                                } else {
                                                    s.tp_no_tags
                                                }),
                                        )
                                    })
                                    .children(filtered_tags.into_iter().map(|tag| {
                                        let tid = tag.id;
                                        let tag_name = tag.name.clone();
                                        let active = checked_tags.contains(&tid);
                                        let cur_gid = tag.group_id;
                                        let cur_group_label = cur_gid
                                            .and_then(|gid| tg_name_map.get(&gid).cloned())
                                            .unwrap_or_else(|| s.tp_assign_group.to_string());
                                        let is_assigning = assigning_tid == Some(tid);
                                        let groups_for_assign = tag_groups.clone();
                                        let drag_name = tag.name.clone();
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .id(("tag-popup-row", tid as usize))
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_1()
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
                                                    .on_drag(
                                                        DragTag::new(tid, drag_name),
                                                        |info: &DragTag, position, _, cx| {
                                                            cx.new(|_| {
                                                                info.clone().with_position(position)
                                                            })
                                                        },
                                                    )
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        match mode {
                                                            TagPickerMode::Filter => {
                                                                if let Some(pos) = this
                                                                    .filter
                                                                    .tag_ids
                                                                    .iter()
                                                                    .position(|&x| x == tid)
                                                                {
                                                                    this.filter.tag_ids.remove(pos);
                                                                } else {
                                                                    this.filter.tag_ids.push(tid);
                                                                }
                                                                this.reload_images(cx);
                                                            }
                                                            TagPickerMode::Inspector => {
                                                                if this.selected_ids.len() == 1
                                                                    && active
                                                                {
                                                                    let img_id =
                                                                        this.selected_ids[0];
                                                                    this.remove_tag_from_image(
                                                                        img_id, tid, cx,
                                                                    );
                                                                } else {
                                                                    this.add_tag_to_selected(
                                                                        &tag_name, cx,
                                                                    );
                                                                }
                                                            }
                                                        }
                                                    }))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_1()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(
                                                                div()
                                                                    .w(px(12.0))
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(theme::ACCENT))
                                                                    .child(if active {
                                                                        "✓"
                                                                    } else {
                                                                        ""
                                                                    }),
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
                                                                    .child(format!(
                                                                        "# {}",
                                                                        tag.name
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_1()
                                                            .flex_shrink_0()
                                                            .when(!tag_groups.is_empty(), |el| {
                                                                el.child(
                                                                    div()
                                                                        .id((
                                                                            "tag-assign-btn",
                                                                            tid as usize,
                                                                        ))
                                                                        .px_1p5()
                                                                        .py_0p5()
                                                                        .rounded_sm()
                                                                        .bg(rgb(theme::BG_CHIP))
                                                                        .text_size(px(9.5))
                                                                        .text_color(rgb(
                                                                            theme::TEXT_MUTED,
                                                                        ))
                                                                        .hover(|s| {
                                                                            s.bg(rgb(
                                                                                theme::BG_CHIP_HOVER,
                                                                            ))
                                                                            .text_color(rgb(
                                                                                theme::TEXT_PRIMARY,
                                                                            ))
                                                                        })
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            |_, _, cx| {
                                                                                cx.stop_propagation()
                                                                            },
                                                                        )
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.assigning_tag_group_id =
                                                                                    if this.assigning_tag_group_id == Some(tid) {
                                                                                        None
                                                                                    } else {
                                                                                        Some(tid)
                                                                                    };
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                        .child(cur_group_label),
                                                                )
                                                            })
                                                            .child(
                                                                div()
                                                                    .text_size(px(10.5))
                                                                    .text_color(rgb(
                                                                        theme::TEXT_MUTED,
                                                                    ))
                                                                    .child(
                                                                        tag.image_count.to_string(),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id((
                                                                        "tag-popup-del",
                                                                        tid as usize,
                                                                    ))
                                                                    .w(px(18.0))
                                                                    .h(px(18.0))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .rounded_sm()
                                                                    .text_size(px(12.0))
                                                                    .text_color(rgb(
                                                                        theme::TEXT_MUTED,
                                                                    ))
                                                                    .hover(|s| {
                                                                        s.bg(rgb(theme::DANGER_BG))
                                                                            .text_color(rgb(
                                                                                theme::DANGER,
                                                                            ))
                                                                    })
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        |_, _, cx| {
                                                                            cx.stop_propagation()
                                                                        },
                                                                    )
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.request_delete_tag(
                                                                                tid, cx,
                                                                            );
                                                                        },
                                                                    ))
                                                                    .child("×"),
                                                            ),
                                                    ),
                                            )
                                            .when(is_assigning, |el| {
                                                el.child(
                                                    div()
                                                        .pl_5()
                                                        .pr_1()
                                                        .pb_1()
                                                        .flex()
                                                        .flex_row()
                                                        .flex_wrap()
                                                        .gap_1()
                                                        .child(
                                                            assign_chip(
                                                                ("tg-asg-none", tid as usize),
                                                                s.uncategorized,
                                                                cur_gid.is_none(),
                                                            )
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.set_tag_group(
                                                                        tid, None, cx,
                                                                    );
                                                                },
                                                            )),
                                                        )
                                                        .children(groups_for_assign.into_iter().map(
                                                            |tg| {
                                                                let target_gid = tg.id;
                                                                assign_chip(
                                                                    (
                                                                        "tg-asg",
                                                                        (tid as usize) * 1000
                                                                            + (target_gid as usize),
                                                                    ),
                                                                    tg.name,
                                                                    cur_gid == Some(target_gid),
                                                                )
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.set_tag_group(
                                                                            tid,
                                                                            Some(target_gid),
                                                                            cx,
                                                                        );
                                                                    },
                                                                ))
                                                            },
                                                        )),
                                                )
                                            })
                                    })),
                            ),
                    ),
            )
    }
}
