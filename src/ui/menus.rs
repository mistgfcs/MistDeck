use gpui::{
    Context, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window, canvas, div,
    prelude::*, px, rgb, rgba,
};

use crate::i18n::Language;
use crate::model::{DateField, DateGranularity, SmartFilter, SortBy, ViewMode, hsv_to_rgb};

use super::widgets::{checkbox_box, menu_item, popup_option, popup_section_label, popup_seg_btn};
use super::{MAX_TILE_SIZE, MIN_TILE_SIZE, MistDeckApp, theme};

impl MistDeckApp {
    pub(super) fn render_card_context_menu(
        &self,
        image_id: i64,
        pos: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(rec) = self.images.iter().find(|i| i.id == image_id) else {
            return div().into_any_element();
        };
        let path_open_with = rec.file_path.clone();
        let path_explorer = rec.file_path.clone();
        let path_copy = rec.file_path.clone();
        let active_folder_id = match self.filter.smart {
            SmartFilter::Folder(fid) => Some(fid),
            _ => None,
        };
        let s = self.language.s();
        let delete_label = s.delete;

        let vp = window.viewport_size();
        let menu_w = 240.0_f32;
        let menu_h = if active_folder_id.is_some() {
            220.0_f32
        } else {
            188.0_f32
        };
        let x = pos.x.as_f32().min((vp.width.as_f32() - menu_w - 8.0).max(8.0));
        let y = pos.y.as_f32().min((vp.height.as_f32() - menu_h - 8.0).max(8.0));

        div()
            .id("card-ctx-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.card_context_menu = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.card_context_menu = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("card-ctx-panel")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(menu_w))
                    .p_1()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        menu_item("ctx-open-lb", s.ctx_open_lightbox).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.card_context_menu = None;
                                this.open_lightbox(image_id, cx);
                            },
                        )),
                    )
                    .child(
                        menu_item("ctx-open-with", s.ctx_open_with).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.card_context_menu = None;
                                this.open_with_program(&path_open_with);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        menu_item("ctx-reveal", s.ctx_reveal).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.card_context_menu = None;
                                this.reveal_in_explorer(&path_explorer);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        menu_item("ctx-copy-path", s.ctx_copy_path).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.card_context_menu = None;
                                let label = this.language.s().path_label;
                                this.copy_text_to_clipboard(path_copy.clone(), label, cx);
                            }),
                        ),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .when_some(active_folder_id, |el, fid| {
                        el.child(
                            menu_item("ctx-remove-from-folder", s.ctx_remove_from_group).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.card_context_menu = None;
                                    this.remove_selected_from_folder(fid, cx);
                                }),
                            ),
                        )
                    })
                    .child(
                        div()
                            .id("ctx-delete-db")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_sm()
                            .text_size(px(12.5))
                            .text_color(rgb(theme::DANGER))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::DANGER_BG)))
                            .child(delete_label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.card_context_menu = None;
                                this.request_delete_selected(cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_group_context_menu(
        &self,
        group_id: i64,
        pos: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vp = window.viewport_size();
        let menu_w = 160.0_f32;
        let menu_h = 78.0_f32;
        let x = pos
            .x
            .as_f32()
            .min((vp.width.as_f32() - menu_w - 8.0).max(8.0));
        let y = pos
            .y
            .as_f32()
            .min((vp.height.as_f32() - menu_h - 8.0).max(8.0));

        div()
            .id("group-ctx-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.group_context_menu = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.group_context_menu = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("group-ctx-panel")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(menu_w))
                    .p_1()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        menu_item("ctx-group-rename", self.language.s().rename).on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.group_context_menu = None;
                                this.open_rename_group_dialog(group_id, window, cx);
                            },
                        )),
                    )
                    .child(
                        div()
                            .id("ctx-group-delete")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_sm()
                            .text_size(px(12.5))
                            .text_color(rgb(theme::DANGER))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::DANGER_BG)))
                            .child(self.language.s().delete)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.group_context_menu = None;
                                this.confirm_delete_group_id = Some(group_id);
                                cx.notify();
                            })),
                    ),
            )
    }

    pub(super) fn render_color_picker_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const SV_W: f32 = 196.0;
        const SV_H: f32 = 140.0;
        const SV_COLS: usize = 16;
        const SV_ROWS: usize = 12;
        const HUE_STEPS: usize = 36;

        let hue = self.picker_hue;
        let sat = self.picker_sat;
        let val = self.picker_val;
        let cur_rgb = hsv_to_rgb(hue, sat, val);
        let sv_bounds = self.picker_sv_bounds.clone();
        let hue_bounds = self.picker_hue_bounds.clone();

        let cell_w = SV_W / SV_COLS as f32;
        let cell_h = SV_H / SV_ROWS as f32;
        let mut sv_rows = Vec::with_capacity(SV_ROWS);
        for ry in 0..SV_ROWS {
            let v = 1.0 - (ry as f32 + 0.5) / SV_ROWS as f32;
            let mut cols = Vec::with_capacity(SV_COLS);
            for cx_ix in 0..SV_COLS {
                let s = (cx_ix as f32 + 0.5) / SV_COLS as f32;
                let c = hsv_to_rgb(hue, s, v);
                cols.push(
                    div()
                        .w(px(cell_w + 0.5))
                        .h(px(cell_h + 0.5))
                        .bg(rgb(theme::rgb_to_hex_u32(c))),
                );
            }
            sv_rows.push(div().flex().flex_row().h(px(cell_h)).children(cols));
        }

        let hue_slice_w = SV_W / HUE_STEPS as f32;
        let hue_slices: Vec<_> = (0..HUE_STEPS)
            .map(|i| {
                let h = (i as f32 + 0.5) / HUE_STEPS as f32 * 360.0;
                let c = hsv_to_rgb(h, 1.0, 1.0);
                div()
                    .w(px(hue_slice_w + 0.5))
                    .h_full()
                    .bg(rgb(theme::rgb_to_hex_u32(c)))
            })
            .collect();

        let indicator_x = (sat * SV_W - 6.0).clamp(0.0, SV_W - 12.0);
        let indicator_y = ((1.0 - val) * SV_H - 6.0).clamp(0.0, SV_H - 12.0);
        let hue_thumb_x = ((hue / 360.0) * SV_W - 6.0).clamp(0.0, SV_W - 12.0);

        div()
            .id("color-picker-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.color_picker_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.dragging_picker_sv {
                    this.update_picker_sv_from_pos(event.position, cx);
                } else if this.dragging_picker_hue {
                    this.update_picker_hue_from_x(event.position.x, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging_picker_sv || this.dragging_picker_hue {
                        this.dragging_picker_sv = false;
                        this.dragging_picker_hue = false;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging_picker_sv || this.dragging_picker_hue {
                        this.dragging_picker_sv = false;
                        this.dragging_picker_hue = false;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("color-picker-panel")
                    .absolute()
                    .top(px(78.0))
                    .left(px(300.0))
                    .w(px(SV_W + 24.0))
                    .p_3()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // 2D Saturation / Value plane
                    .child(
                        div()
                            .id("picker-sv-plane")
                            .relative()
                            .w(px(SV_W))
                            .h(px(SV_H))
                            .rounded_sm()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(theme::BORDER))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                    this.dragging_picker_sv = true;
                                    this.update_picker_sv_from_pos(event.position, cx);
                                    cx.stop_propagation();
                                }),
                            )
                            .child(
                                canvas(
                                    move |bounds, _, _| sv_bounds.set(bounds),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(div().flex().flex_col().size_full().children(sv_rows))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(indicator_x))
                                    .top(px(indicator_y))
                                    .size(px(12.0))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(rgb(0xFFFFFF))
                                    .shadow_md(),
                            ),
                    )
                    // Hue slider
                    .child(
                        div()
                            .id("picker-hue-bar")
                            .relative()
                            .w(px(SV_W))
                            .h(px(14.0))
                            .rounded_full()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(theme::BORDER))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                    this.dragging_picker_hue = true;
                                    this.update_picker_hue_from_x(event.position.x, cx);
                                    cx.stop_propagation();
                                }),
                            )
                            .child(
                                canvas(
                                    move |bounds, _, _| hue_bounds.set(bounds),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(div().flex().flex_row().size_full().children(hue_slices))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(hue_thumb_x))
                                    .top(px(0.0))
                                    .size(px(12.0))
                                    .rounded_full()
                                    .bg(rgb(0xFFFFFF))
                                    .border_1()
                                    .border_color(rgb(0x000000)),
                            ),
                    )
                    // Preview swatch + hex input + clear
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .size(px(26.0))
                                    .flex_shrink_0()
                                    .rounded_sm()
                                    .bg(rgb(theme::rgb_to_hex_u32(cur_rgb)))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER)),
                            )
                            .child(div().flex_1().child(self.picker_hex_input.clone()))
                            .child(
                                div()
                                    .id("btn-picker-clear")
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(rgb(theme::BG_CHIP))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                    .child(self.language.s().clear)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.filter.color_filter = None;
                                        this.color_picker_open = false;
                                        this.reload_images(cx);
                                    })),
                            ),
                    ),
            )
    }

    pub(super) fn render_display_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const SLIDER_WIDTH: f32 = 204.0;
        const SLIDER_THUMB_SIZE: f32 = 12.0;

        let lang = self.language;
        let s = lang.s();
        let view_mode = self.view_mode;
        let current_sort = self.filter.sort;
        let current_field = self.filter.date_field;
        let current_gran = self.date_granularity;
        let hide_subgroups = self.filter.hide_subgroups;
        let slider_ratio =
            ((self.tile_size - MIN_TILE_SIZE) / (MAX_TILE_SIZE - MIN_TILE_SIZE)).clamp(0.0, 1.0);
        let slider_bounds = self.tile_slider_bounds.clone();
        let fill_w = px(slider_ratio * SLIDER_WIDTH);
        let thumb_left = px(slider_ratio * (SLIDER_WIDTH - SLIDER_THUMB_SIZE));
        let tile_px_label = format!("{}px", self.tile_size.round() as i32);

        let sorts = [
            SortBy::DateDesc,
            SortBy::DateAsc,
            SortBy::NameAsc,
            SortBy::NameDesc,
            SortBy::SizeDesc,
            SortBy::RatingDesc,
            SortBy::ImportedDesc,
        ];
        let fields = [DateField::Effective, DateField::Imported, DateField::Modified];
        let grans = [
            DateGranularity::Day,
            DateGranularity::Month,
            DateGranularity::Year,
        ];

        div()
            .id("display-menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.display_menu_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.dragging_tile_slider {
                    this.set_tile_size_from_x(event.position.x, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging_tile_slider {
                        this.dragging_tile_slider = false;
                        this.persist_display_settings();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging_tile_slider {
                        this.dragging_tile_slider = false;
                        this.persist_display_settings();
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("display-menu-panel")
                    .absolute()
                    .top(px(44.0))
                    .right(px(176.0))
                    .w(px(236.0))
                    .p_1p5()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(popup_section_label(s.disp_view_mode))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .px_1()
                            .py_0p5()
                            .child(
                                popup_seg_btn(
                                    "disp-mode-date",
                                    s.disp_date_grouped,
                                    view_mode == ViewMode::DateGrouped,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.view_mode = ViewMode::DateGrouped;
                                    this.persist_display_settings();
                                    cx.notify();
                                })),
                            )
                            .child(
                                popup_seg_btn(
                                    "disp-mode-grid",
                                    s.disp_grid,
                                    view_mode == ViewMode::Grid,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.view_mode = ViewMode::Grid;
                                    this.persist_display_settings();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(popup_section_label(s.disp_thumb_size))
                            .child(
                                div()
                                    .pr_2()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .child(tile_px_label),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .child(
                                div()
                                    .id("tile-size-slider")
                                    .relative()
                                    .w(px(SLIDER_WIDTH))
                                    .h(px(22.0))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                            this.dragging_tile_slider = true;
                                            this.set_tile_size_from_x(event.position.x, cx);
                                            cx.stop_propagation();
                                        }),
                                    )
                                    .child(
                                        canvas(
                                            move |bounds, _, _| slider_bounds.set(bounds),
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(3.0))
                                            .rounded_full()
                                            .bg(rgb(theme::BORDER))
                                            .child(
                                                div()
                                                    .w(fill_w)
                                                    .h_full()
                                                    .rounded_full()
                                                    .bg(rgb(theme::ACCENT)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(thumb_left)
                                            .top(px((22.0 - SLIDER_THUMB_SIZE) * 0.5))
                                            .size(px(SLIDER_THUMB_SIZE))
                                            .rounded_full()
                                            .bg(rgb(0xFFFFFF))
                                            .border_2()
                                            .border_color(rgb(theme::ACCENT)),
                                    ),
                            ),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(popup_section_label(s.disp_sort))
                    .children(sorts.into_iter().enumerate().map(|(ix, sort)| {
                        let active = sort == current_sort;
                        popup_option(("sort-opt", ix), sort.label(lang), active).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.filter.sort = sort;
                                this.persist_display_settings();
                                this.reload_images(cx);
                            },
                        ))
                    }))
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(popup_section_label(s.disp_date_field))
                    .children(fields.into_iter().enumerate().map(|(ix, field)| {
                        let active = field == current_field;
                        popup_option(("date-field-opt", ix), field.label(lang), active).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.filter.date_field = field;
                                this.persist_display_settings();
                                this.reload_images(cx);
                            }),
                        )
                    }))
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(popup_section_label(s.disp_date_granularity))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .px_1()
                            .py_0p5()
                            .children(grans.into_iter().enumerate().map(|(ix, gran)| {
                                let active = gran == current_gran;
                                popup_seg_btn(("gran-opt", ix), gran.label(lang), active).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.date_granularity = gran;
                                        this.persist_display_settings();
                                        cx.notify();
                                    }),
                                )
                            })),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(
                        div()
                            .id("disp-hide-subgroups")
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(if hide_subgroups {
                                rgb(theme::TEXT_PRIMARY)
                            } else {
                                rgb(theme::TEXT_SECONDARY)
                            })
                            .hover(|s| {
                                s.bg(rgb(theme::BG_CARD_HOVER))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                            })
                            .child(checkbox_box(hide_subgroups))
                            .child(s.disp_hide_subgroups)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filter.hide_subgroups = !this.filter.hide_subgroups;
                                this.persist_display_settings();
                                this.reload_images(cx);
                            })),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(popup_section_label(s.disp_language))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .px_1()
                            .py_0p5()
                            .children(Language::ALL.into_iter().enumerate().map(|(ix, opt_lang)| {
                                let active = opt_lang == lang;
                                popup_seg_btn(("lang-opt", ix), opt_lang.display_name(), active)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_language(opt_lang, cx);
                                    }))
                            })),
                    ),
            )
    }

    pub(super) fn render_app_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.language.s();
        div()
            .id("app-menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.menu_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("app-menu-panel")
                    .absolute()
                    .top(px(44.0))
                    .left(px(10.0))
                    .w(px(230.0))
                    .p_1()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        menu_item("menu-import-folder", s.menu_import_folder).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.menu_open = false;
                                this.open_folder_import_dialog(cx);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        menu_item("menu-import-files", s.menu_import_files).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.menu_open = false;
                                this.open_files_import_dialog(cx);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(
                        menu_item("menu-folder-mgr", s.menu_folder_manager).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.menu_open = false;
                                this.open_folder_manager(cx);
                            },
                        )),
                    )
                    .child(
                        menu_item("menu-auto-import", s.menu_auto_import).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.menu_open = false;
                                this.open_auto_import_dialog(cx);
                            }),
                        ),
                    )
                    .child(
                        menu_item("menu-verify-links", s.menu_verify_links).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.menu_open = false;
                                this.verify_missing_files(cx);
                            }),
                        ),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(if let Some(info) = self.update_available.clone() {
                        div()
                            .id("menu-check-update")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_sm()
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::ACCENT))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::BG_SELECTED)))
                            .child(self.language.fmt_menu_update_available(&info.tag))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.menu_open = false;
                                this.update_dialog_open = true;
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        let label = if self.update_checking {
                            s.upd_checking
                        } else {
                            s.menu_check_updates
                        };
                        menu_item("menu-check-update", label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.menu_open = false;
                                this.check_for_updates(false, cx);
                            }))
                            .into_any_element()
                    })
                    .child(
                        menu_item("menu-licenses", s.menu_licenses).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.menu_open = false;
                                this.licenses_dialog_open = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(div().h(px(1.0)).my_1().bg(rgb(theme::BORDER)))
                    .child(
                        div()
                            .id("menu-quit-app")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_sm()
                            .text_size(px(12.5))
                            .text_color(rgb(theme::DANGER))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::DANGER_BG)))
                            .child(s.menu_quit_app)
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.quit();
                            })),
                    ),
            )
    }
}
