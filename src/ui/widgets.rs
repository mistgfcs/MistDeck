use gpui::{Bounds, Pixels, Window, div, prelude::*, px, rgb};

use crate::model::Folder;

use super::theme;

pub struct PopupPlacement {
    pub x: f32,
    pub top: Option<f32>,
    pub bottom: Option<f32>,
    pub list_max_h: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn compute_popup_placement(
    window: &Window,
    btn_bounds: Bounds<Pixels>,
    panel_w: f32,
    align_right: bool,
    allow_above: bool,
    above_threshold: f32,
    chrome_h: f32,
    min_list_h: f32,
    max_list_h: f32,
    fallback_x: f32,
    fallback_top: f32,
) -> PopupPlacement {
    let vp = window.viewport_size();
    let vp_w = vp.width.as_f32();
    let vp_h = vp.height.as_f32();
    let has_bounds = btn_bounds.size.width > px(1.0);
    let space_below = if has_bounds {
        (vp_h - btn_bounds.bottom().as_f32() - 12.0).max(0.0)
    } else {
        0.0
    };
    let space_above = if has_bounds {
        (btn_bounds.top().as_f32() - 12.0).max(0.0)
    } else {
        0.0
    };
    let place_above =
        allow_above && has_bounds && space_below < above_threshold && space_above > space_below;
    let x = if has_bounds {
        let raw_x = if align_right {
            btn_bounds.right().as_f32() - panel_w
        } else {
            btn_bounds.left().as_f32()
        };
        raw_x.clamp(8.0, (vp_w - panel_w - 8.0).max(8.0))
    } else {
        fallback_x.clamp(8.0, (vp_w - panel_w - 8.0).max(8.0))
    };
    let list_max_h = if !has_bounds {
        max_list_h
    } else if place_above {
        (space_above - chrome_h).clamp(min_list_h, max_list_h)
    } else {
        (space_below - chrome_h).clamp(min_list_h, max_list_h)
    };
    let (top, bottom) = if place_above {
        let bottom_px = (vp_h - btn_bounds.top().as_f32() + 4.0)
            .clamp(8.0, (vp_h - 140.0).max(8.0));
        (None, Some(bottom_px))
    } else {
        let top_px = if has_bounds {
            (btn_bounds.bottom().as_f32() + 4.0).clamp(8.0, (vp_h - 140.0).max(8.0))
        } else {
            fallback_top
        };
        (Some(top_px), None)
    };
    PopupPlacement {
        x,
        top,
        bottom,
        list_max_h,
    }
}

pub(super) fn flatten_folders_tree(
    folders: &[Folder],
    parent_id: Option<i64>,
    depth: usize,
    out: &mut Vec<(Folder, usize)>,
) {
    for f in folders {
        if f.parent_id == parent_id {
            out.push((f.clone(), depth));
            flatten_folders_tree(folders, Some(f.id), depth + 1, out);
        }
    }
}
pub(super) fn popup_seg_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .py_1()
        .rounded_sm()
        .text_center()
        .text_size(px(12.0))
        .cursor_pointer()
        .bg(if active {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BG_CHIP)
        })
        .text_color(if active {
            rgb(0xFFFFFF)
        } else {
            rgb(theme::TEXT_SECONDARY)
        })
        .hover(|s| {
            if active {
                s
            } else {
                s.bg(rgb(theme::BG_CHIP_HOVER))
                    .text_color(rgb(theme::TEXT_PRIMARY))
            }
        })
        .child(label)
}

pub(super) fn popup_section_label(label: &'static str) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .text_size(px(10.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_MUTED))
        .child(label)
}

pub(super) fn popup_option(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_2()
        .py_1()
        .rounded_sm()
        .text_size(px(12.0))
        .cursor_pointer()
        .bg(if active {
            rgb(theme::BG_SELECTED)
        } else {
            rgb(theme::BG_CARD)
        })
        .text_color(if active {
            rgb(theme::TEXT_PRIMARY)
        } else {
            rgb(theme::TEXT_SECONDARY)
        })
        .hover(|s| {
            s.bg(rgb(theme::BG_SELECTED))
                .text_color(rgb(theme::TEXT_PRIMARY))
        })
        .child(label)
        .when(active, |el| {
            el.child(div().text_color(rgb(theme::ACCENT)).child("✓"))
        })
}

pub(super) fn menu_item(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w_full()
        .px_3()
        .py_1p5()
        .rounded_sm()
        .text_size(px(12.5))
        .text_color(rgb(theme::TEXT_PRIMARY))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::BG_SELECTED)))
        .child(label)
}

pub(super) fn tg_nav_row(
    id: &'static str,
    label: &'static str,
    count: usize,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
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
        .child(
            div()
                .text_size(px(12.0))
                .text_color(if active {
                    rgb(theme::TEXT_PRIMARY)
                } else {
                    rgb(theme::TEXT_SECONDARY)
                })
                .child(label),
        )
        .child(
            div()
                .text_size(px(10.0))
                .text_color(rgb(theme::TEXT_MUTED))
                .child(count.to_string()),
        )
}

pub(super) fn assign_chip(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .text_size(px(10.0))
        .cursor_pointer()
        .bg(if active {
            rgb(theme::BG_SELECTED)
        } else {
            rgb(theme::BG_CHIP)
        })
        .border_1()
        .border_color(if active {
            rgb(theme::BORDER_ACTIVE)
        } else {
            rgb(theme::BORDER_SUBTLE)
        })
        .text_color(if active {
            rgb(theme::TEXT_PRIMARY)
        } else {
            rgb(theme::TEXT_SECONDARY)
        })
        .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
        .child(label.into())
}

pub(super) fn checkbox_box(checked: bool) -> impl IntoElement {
    div()
        .size(px(15.0))
        .flex_shrink_0()
        .rounded_sm()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.0))
        .font_weight(gpui::FontWeight::BOLD)
        .border_1()
        .bg(if checked {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BG_INPUT)
        })
        .border_color(if checked {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BORDER)
        })
        .text_color(rgb(0xFFFFFF))
        .child(if checked { "✓" } else { "" })
}

pub(super) fn tab_btn(
    id: &'static str,
    label: String,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_sm()
        .text_size(px(12.0))
        .cursor_pointer()
        .bg(if active {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BG_CHIP)
        })
        .text_color(if active {
            rgb(0xFFFFFF)
        } else {
            rgb(theme::TEXT_SECONDARY)
        })
        .hover(|s| {
            if active {
                s
            } else {
                s.bg(rgb(theme::BG_CHIP_HOVER))
                    .text_color(rgb(theme::TEXT_PRIMARY))
            }
        })
        .child(label)
}

pub(super) fn small_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(rgb(theme::BG_CHIP))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .text_size(px(11.0))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(|s| {
            s.bg(rgb(theme::BG_CHIP_HOVER))
                .text_color(rgb(theme::TEXT_PRIMARY))
        })
        .child(label.into())
}

pub(super) fn badge(label: impl Into<gpui::SharedString>, color: u32) -> impl IntoElement {
    div()
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .bg(rgb(color))
        .text_size(px(9.5))
        .text_color(rgb(0xFFFFFF))
        .child(label.into())
}

pub(super) fn toggle_switch(id: impl Into<gpui::ElementId>, checked: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .relative()
        .w(px(40.0))
        .h(px(22.0))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .bg(if checked {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BORDER)
        })
        .hover(|s| s.opacity(0.9))
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(px(if checked { 21.0 } else { 3.0 }))
                .size(px(16.0))
                .rounded_full()
                .bg(rgb(0xFFFFFF))
                .shadow_sm(),
        )
}
