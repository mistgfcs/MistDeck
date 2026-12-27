use std::path::{Path, PathBuf};

use gpui::{
    Context, Entity, MouseButton, MouseDownEvent, ObjectFit, div, img, list, prelude::*, px, rgb,
    rgba,
};

use crate::model::{ViewMode, group_images_by_date};

use super::{DragImages, GalleryRow, LayoutKey, MistDeckApp, theme};

pub(super) const GALLERY_PADDING: f32 = 16.0;
pub(super) const CARD_GAP: f32 = 12.0;
pub(super) const CARD_META_HEIGHT: f32 = 46.0;
pub(super) const DATE_HEADER_HEIGHT: f32 = 42.0;

impl MistDeckApp {
    fn compute_columns(&self) -> usize {
        let vp_w = self.list_state.viewport_bounds().size.width.as_f32();
        if vp_w <= 10.0 {
            return 4;
        }
        let usable = (vp_w - GALLERY_PADDING * 2.0).max(self.tile_size);
        let cols = ((usable + CARD_GAP) / (self.tile_size + CARD_GAP)).floor() as usize;
        cols.max(1)
    }

    fn ensure_gallery_rows(&mut self) {
        let cols = self.compute_columns();
        let key = LayoutKey {
            data_rev: self.data_rev,
            collapsed_rev: self.collapsed_rev,
            view_mode: self.view_mode,
            date_field: self.filter.date_field,
            date_granularity: self.date_granularity,
            sort: self.filter.sort,
            cols,
            tile_size_px: self.tile_size.round() as i32,
            language: self.language,
        };

        if self.last_layout_key == Some(key) {
            return;
        }

        let mut rows = Vec::new();
        match self.view_mode {
            ViewMode::DateGrouped => {
                let groups = group_images_by_date(
                    &self.images,
                    self.filter.date_field,
                    self.date_granularity,
                    self.filter.sort.is_date_descending(),
                    self.language,
                );
                for g in groups {
                    let collapsed = self.collapsed_dates.contains(&g.key);
                    let count = g.image_indices.len();
                    let image_ids: Vec<i64> = g
                        .image_indices
                        .iter()
                        .filter_map(|&ix| self.images.get(ix).map(|img| img.id))
                        .collect();
                    rows.push(GalleryRow::DateHeader {
                        key: g.key,
                        label: g.label,
                        count,
                        collapsed,
                        image_ids,
                    });
                    if !collapsed {
                        for chunk in g.image_indices.chunks(cols) {
                            rows.push(GalleryRow::ImageRow {
                                indices: chunk.to_vec(),
                            });
                        }
                    }
                }
            }
            ViewMode::Grid => {
                let all_indices: Vec<usize> = (0..self.images.len()).collect();
                for chunk in all_indices.chunks(cols) {
                    rows.push(GalleryRow::ImageRow {
                        indices: chunk.to_vec(),
                    });
                }
            }
        }

        self.gallery_rows = rows;
        self.list_state.reset(self.gallery_rows.len());
        self.last_layout_key = Some(key);
    }

    pub fn update_marquee_selection(&mut self, cx: &mut Context<Self>) {
        let vp = self.list_state.viewport_bounds();
        let Some(drag) = self.marquee_drag.as_ref() else {
            return;
        };
        if !drag.active {
            return;
        }
        let start_x = (vp.origin.x + drag.start_rel.x).as_f32();
        let start_y = (vp.origin.y + drag.start_rel.y).as_f32();
        let cur_x = drag.current.x.as_f32();
        let cur_y = drag.current.y.as_f32();
        let sel_l = start_x.min(cur_x);
        let sel_r = start_x.max(cur_x);
        let sel_t = start_y.min(cur_y);
        let sel_b = start_y.max(cur_y);

        let cols = self.compute_columns();
        let card_h = self.tile_size + CARD_META_HEIGHT;
        let mut hit_ids = Vec::new();

        for (row_ix, row) in self.gallery_rows.iter().enumerate() {
            let GalleryRow::ImageRow { indices } = row else {
                continue;
            };
            let Some(row_b) = self.list_state.bounds_for_item(row_ix) else {
                continue;
            };
            let card_t = row_b.top().as_f32() + CARD_GAP;
            let card_b = card_t + card_h;
            if card_b < sel_t || card_t > sel_b {
                continue;
            }
            let usable_w = (row_b.size.width.as_f32() - GALLERY_PADDING * 2.0).max(1.0);
            let card_w = (usable_w - CARD_GAP * (cols.saturating_sub(1) as f32)) / cols as f32;
            for (col_ix, &img_ix) in indices.iter().enumerate() {
                let card_l = row_b.left().as_f32()
                    + GALLERY_PADDING
                    + (col_ix as f32) * (card_w + CARD_GAP);
                let card_r = card_l + card_w;
                if card_r >= sel_l && card_l <= sel_r
                    && let Some(img) = self.images.get(img_ix)
                {
                    hit_ids.push(img.id);
                }
            }
        }

        let next_selected = if drag.additive {
            let mut merged = drag.base_selected.clone();
            for id in hit_ids {
                if !merged.contains(&id) {
                    merged.push(id);
                }
            }
            merged
        } else {
            hit_ids
        };

        if self.selected_ids != next_selected {
            self.selected_ids = next_selected;
            self.sync_inspector_inputs_if_needed(cx);
        }
        cx.notify();
    }

    pub fn render_gallery(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.images.is_empty() {
            return self.render_empty_state(cx).into_any_element();
        }

        self.ensure_gallery_rows();

        let view: Entity<MistDeckApp> = cx.entity().clone();
        let lang = self.language;
        let s = lang.s();
        let rows = self.gallery_rows.clone();
        let tile_size = self.tile_size;
        let cols = self.compute_columns();
        let marquee_rect = self.marquee_drag.as_ref().filter(|d| d.active).map(|drag| {
            let vp = self.list_state.viewport_bounds();
            let start_x = drag.start_rel.x.as_f32();
            let start_y = drag.start_rel.y.as_f32();
            let cur_x = (drag.current.x - vp.origin.x).as_f32();
            let cur_y = (drag.current.y - vp.origin.y).as_f32();
            let max_w = vp.size.width.as_f32().max(0.0);
            let max_h = vp.size.height.as_f32().max(0.0);
            let x1 = start_x.min(cur_x).clamp(0.0, max_w);
            let y1 = start_y.min(cur_y).clamp(0.0, max_h);
            let x2 = start_x.max(cur_x).clamp(0.0, max_w);
            let y2 = start_y.max(cur_y).clamp(0.0, max_h);
            (x1, y1, (x2 - x1).max(0.0), (y2 - y1).max(0.0))
        });

        div()
            .flex_1()
            .h_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(rgb(theme::BG_APP))
            .image_cache(self.thumb_cache.clone())
            .child(
                div()
                    .id("gallery-list-wrap")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            if this.suppress_next_marquee {
                                this.suppress_next_marquee = false;
                                return;
                            }
                            window.focus(&this.focus_handle, cx);
                            this.menu_open = false;
                            this.display_menu_open = false;
                            this.color_picker_open = false;
                            this.tag_picker_mode = None;
                            this.card_context_menu = None;
                            this.group_context_menu = None;
                            let vp = this.list_state.viewport_bounds();
                            let start_rel = event.position - vp.origin;
                            let additive = event.modifiers.control
                                || event.modifiers.platform
                                || event.modifiers.shift;
                            this.marquee_drag = Some(super::MarqueeDrag {
                                start_rel,
                                current: event.position,
                                additive,
                                base_selected: if additive {
                                    this.selected_ids.clone()
                                } else {
                                    Vec::new()
                                },
                                active: false,
                            });
                            cx.notify();
                        }),
                    )
                    .child(
                        list(self.list_state.clone(), move |row_ix, _window, cx| {
                        let Some(row) = rows.get(row_ix) else {
                            return div().into_any_element();
                        };
                        let is_last_row = row_ix + 1 == rows.len();
                        match row {
                            GalleryRow::DateHeader {
                                key,
                                label,
                                count,
                                collapsed,
                                image_ids,
                            } => {
                                let key_owned = key.clone();
                                let chevron = if *collapsed { "▸" } else { "▾" };
                                let view_click = view.clone();
                                let view_hdr_md = view.clone();
                                let view_cnt = view.clone();
                                let ids_for_btn = image_ids.clone();
                                let all_selected = !image_ids.is_empty() && {
                                    let app = view.read(cx);
                                    image_ids.iter().all(|id| app.selected_ids.contains(id))
                                };
                                div()
                                    .id(("date-header", row_ix))
                                    .w_full()
                                    .h(px(DATE_HEADER_HEIGHT))
                                    .px(px(GALLERY_PADDING))
                                    .pt_3()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        view_hdr_md.update(cx, |app, _| {
                                            app.suppress_next_marquee = true;
                                        });
                                    })
                                    .on_click(move |_, _, cx| {
                                        view_click.update(cx, |app, cx| {
                                            app.toggle_date_collapse(&key_owned, cx);
                                        });
                                    })
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(rgb(theme::TEXT_SECONDARY))
                                            .child(chevron),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                            .child(label.clone()),
                                    )
                                    .child(
                                        div()
                                            .id(("date-count-btn", row_ix))
                                            .px_2()
                                            .py_0p5()
                                            .rounded_full()
                                            .border_1()
                                            .bg(if all_selected {
                                                rgb(theme::BG_SELECTED)
                                            } else {
                                                rgb(theme::BG_CHIP)
                                            })
                                            .border_color(if all_selected {
                                                rgb(theme::BORDER_ACTIVE)
                                            } else {
                                                rgb(theme::BORDER_SUBTLE)
                                            })
                                            .text_size(px(11.0))
                                            .text_color(if all_selected {
                                                rgb(theme::TEXT_PRIMARY)
                                            } else {
                                                rgb(theme::TEXT_SECONDARY)
                                            })
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(theme::BG_CHIP_HOVER))
                                                    .border_color(rgb(theme::BORDER_ACTIVE))
                                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                            })
                                            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                                let ctrl = event.modifiers.control
                                                    || event.modifiers.platform
                                                    || event.modifiers.shift;
                                                view_cnt.update(cx, |app, cx| {
                                                    window.focus(&app.focus_handle, cx);
                                                    app.select_images_batch(&ids_for_btn, ctrl, cx);
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child(lang.fmt_items_count(*count)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .h(px(1.0))
                                            .ml_2()
                                            .bg(rgb(theme::BORDER)),
                                    )
                                    .into_any_element()
                            }
                            GalleryRow::ImageRow { indices } => {
                                let app = view.read(cx);
                                let mut cards = Vec::with_capacity(indices.len());
                                for &img_ix in indices {
                                    let Some(record) = app.images.get(img_ix) else {
                                        continue;
                                    };
                                    let id = record.id;
                                    let selected = app.selected_ids.contains(&id);
                                    let drag_ids = if selected && app.selected_ids.len() > 1 {
                                        app.selected_ids.clone()
                                    } else {
                                        vec![id]
                                    };
                                    let thumb_source = record
                                        .thumb_path
                                        .as_deref()
                                        .filter(|p| Path::new(p).exists())
                                        .map(PathBuf::from);
                                    let ext_upper = record.ext.to_ascii_uppercase();
                                    let title = record.display_title().to_string();
                                    let meta = if record.width > 0 && record.height > 0 {
                                        format!("{}×{}  {}", record.width, record.height, ext_upper)
                                    } else {
                                        ext_upper.clone()
                                    };
                                    let rating = record.rating;
                                    let is_missing = record.is_missing;
                                    let view_md = view.clone();
                                    let view_rc = view.clone();
                                    let view_drag = view.clone();
                                    let view_clk = view.clone();
                                    let thumb_el = if let Some(tp) = thumb_source {
                                        let ext_loading = ext_upper.clone();
                                        let ext_err = ext_upper;
                                        img(tp)
                                            .id(("thumb-img", id as usize))
                                            .size_full()
                                            .object_fit(ObjectFit::Contain)
                                            .with_loading(move || {
                                                thumb_placeholder(&ext_loading, s.loading)
                                                    .into_any_element()
                                            })
                                            .with_fallback(move || {
                                                thumb_placeholder(&ext_err, s.load_failed)
                                                    .into_any_element()
                                            })
                                            .into_any_element()
                                    } else if is_missing {
                                        thumb_placeholder(&ext_upper, s.missing)
                                            .into_any_element()
                                    } else {
                                        thumb_placeholder(&ext_upper, s.generating_thumb)
                                            .into_any_element()
                                    };

                                    let card = div()
                                        .id(("img-card", id as usize))
                                        .flex_1()
                                        .min_w_0()
                                        .h(px(tile_size + CARD_META_HEIGHT))
                                        .bg(if selected {
                                            rgb(theme::BG_SELECTED)
                                        } else {
                                            rgb(theme::BG_CARD)
                                        })
                                        .rounded_md()
                                        .border_2()
                                        .border_color(if selected {
                                            rgb(theme::BORDER_ACTIVE)
                                        } else {
                                            rgb(theme::BORDER_SUBTLE)
                                        })
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .hover(|s| {
                                            if selected {
                                                s
                                            } else {
                                                s.bg(rgb(theme::BG_CARD_HOVER))
                                                    .border_color(rgb(theme::BORDER))
                                            }
                                        })
                                        .on_drag(
                                            DragImages::new(drag_ids, lang),
                                            move |info: &DragImages, position, _, cx| {
                                                let live_ids = view_drag.update(cx, |app, _| {
                                                    app.pending_card_click = None;
                                                    if info.ids.len() == 1
                                                        && app.selected_ids.len() > 1
                                                        && app.selected_ids.contains(&info.ids[0])
                                                    {
                                                        app.selected_ids.clone()
                                                    } else {
                                                        info.ids.clone()
                                                    }
                                                });
                                                cx.new(|_| {
                                                    DragImages::new(live_ids, info.lang)
                                                        .with_position(position)
                                                })
                                            },
                                        )
                                        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                            let ctrl = event.modifiers.control
                                                || event.modifiers.platform;
                                            let shift = event.modifiers.shift;
                                            let is_double = event.click_count >= 2;
                                            view_md.update(cx, |app, cx| {
                                                app.suppress_next_marquee = true;
                                                app.pending_card_click = None;
                                                window.focus(&app.focus_handle, cx);
                                                if is_double {
                                                    app.open_lightbox(id, cx);
                                                } else if !ctrl
                                                    && !shift
                                                    && app.selected_ids.len() > 1
                                                    && app.selected_ids.contains(&id)
                                                {
                                                    // Defer collapsing multi-selection so dragging moves all selected cards
                                                    app.pending_card_click = Some((id, false));
                                                } else if ctrl && app.selected_ids.contains(&id) {
                                                    // Defer Ctrl-deselect so Ctrl+drag keeps the whole selection
                                                    app.pending_card_click = Some((id, true));
                                                } else {
                                                    app.select_image(id, ctrl, shift, cx);
                                                }
                                            });
                                        })
                                        .on_click(move |_, _, cx| {
                                            view_clk.update(cx, |app, cx| {
                                                if let Some((pending_id, was_ctrl)) =
                                                    app.pending_card_click
                                                    && pending_id == id
                                                {
                                                    app.pending_card_click = None;
                                                    app.select_image(id, was_ctrl, false, cx);
                                                }
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                                            let pos = event.position;
                                            view_rc.update(cx, |app, cx| {
                                                window.focus(&app.focus_handle, cx);
                                                if !app.selected_ids.contains(&id) {
                                                    app.select_image(id, false, false, cx);
                                                }
                                                app.menu_open = false;
                                                app.display_menu_open = false;
                                                app.color_picker_open = false;
                                                app.tag_picker_mode = None;
                                                app.card_context_menu = Some((id, pos));
                                                cx.notify();
                                            });
                                            cx.stop_propagation();
                                        })
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .relative()
                                                .w_full()
                                                .h(px(tile_size))
                                                .bg(rgb(theme::BG_INPUT))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .overflow_hidden()
                                                .child(thumb_el)
                                                .when(is_missing, |el| {
                                                    el.child(
                                                        div()
                                                            .absolute()
                                                            .top_1()
                                                            .right_1()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded_sm()
                                                            .bg(rgb(theme::DANGER))
                                                            .text_color(rgb(0xFFFFFF))
                                                            .text_size(px(10.0))
                                                            .child(s.missing),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .h(px(CARD_META_HEIGHT))
                                                .px_2()
                                                .py_1()
                                                .flex()
                                                .flex_col()
                                                .justify_between()
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_size(px(11.5))
                                                        .text_color(rgb(theme::TEXT_PRIMARY))
                                                        .child(title),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .text_size(px(10.5))
                                                        .text_color(rgb(theme::TEXT_MUTED))
                                                        .child(meta)
                                                        .when(rating > 0, |el| {
                                                            el.child(
                                                                div()
                                                                    .text_color(rgb(theme::STAR_ACTIVE))
                                                                    .child("★".repeat(rating as usize)),
                                                            )
                                                        }),
                                                ),
                                        );
                                    cards.push(card.into_any_element());
                                }

                                // Pad trailing slots so cards keep uniform width on the last row
                                let missing_slots = cols.saturating_sub(cards.len());
                                for _ in 0..missing_slots {
                                    cards.push(div().flex_1().min_w_0().into_any_element());
                                }

                                div()
                                    .w_full()
                                    .px(px(GALLERY_PADDING))
                                    .pt(px(CARD_GAP))
                                    .when(is_last_row, |el| el.pb(px(GALLERY_PADDING)))
                                    .flex()
                                    .flex_row()
                                    .gap(px(CARD_GAP))
                                    .children(cards)
                                    .into_any_element()
                            }
                        }
                    })
                    .size_full(),
                    )
                    .when_some(marquee_rect, |el, (x, y, w, h)| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(x))
                                .top(px(y))
                                .w(px(w))
                                .h(px(h))
                                .bg(rgba(0x4C8BF533))
                                .border_1()
                                .border_color(rgb(theme::ACCENT)),
                        )
                    })
                    .child(self.render_gallery_scrollbar(cx)),
            )
            .into_any_element()
    }

    fn render_empty_state(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_filtered = self.stats.total > 0;
        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .bg(rgb(theme::BG_APP))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT_PRIMARY))
                    .child(if is_filtered {
                        self.language.s().empty_filtered_title
                    } else {
                        self.language.s().empty_welcome_title
                    }),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(if is_filtered {
                        self.language.s().empty_filtered_desc
                    } else {
                        self.language.s().empty_welcome_desc
                    }),
            )
            .when(!is_filtered, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .pt_2()
                        .child(
                            div()
                                .id("empty-import-folder")
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(theme::ACCENT))
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                                .child(self.language.s().import_folder_btn)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_folder_import_dialog(cx);
                                })),
                        )
                        .child(
                            div()
                                .id("empty-import-files")
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(theme::BG_CHIP))
                                .border_1()
                                .border_color(rgb(theme::BORDER))
                                .text_color(rgb(theme::TEXT_PRIMARY))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                .child(self.language.s().import_files_btn)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_files_import_dialog(cx);
                                })),
                        ),
                )
            })
            .when(is_filtered, |el| {
                el.child(
                    div()
                        .id("empty-reset-filter")
                        .px_4()
                        .py_1p5()
                        .rounded_md()
                        .bg(rgb(theme::BG_CHIP))
                        .border_1()
                        .border_color(rgb(theme::BORDER))
                        .text_color(rgb(theme::TEXT_PRIMARY))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                        .child(self.language.s().filter_reset_btn)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.filter.clear_refinements();
                            this.search_input.update(cx, |inp, cx| inp.set_text("", cx));
                            this.set_smart_filter(crate::model::SmartFilter::All, cx);
                        })),
                )
            })
    }
}

fn thumb_placeholder(ext: &str, label: &'static str) -> impl IntoElement {
    div()
        .size_full()
        .p_2()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size_full()
                .rounded_sm()
                .bg(rgb(theme::BG_CARD))
                .border_1()
                .border_color(rgb(theme::BORDER_SUBTLE))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .when(!ext.is_empty(), |el| {
                    el.child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(rgb(theme::BG_CHIP))
                            .text_size(px(10.0))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(ext.to_string()),
                    )
                })
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(label),
                ),
        )
}
