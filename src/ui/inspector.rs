use std::path::{Path, PathBuf};

use gpui::{Context, MouseButton, ObjectFit, canvas, div, img, prelude::*, px, rgb};

use crate::model::{Folder, SmartFilter, Tag, format_file_size, format_timestamp_full};

use super::{MistDeckApp, TagPickerMode, theme};

fn flatten_folders_all(
    folders: &[Folder],
    parent_id: Option<i64>,
    depth: usize,
    out: &mut Vec<(Folder, usize)>,
) {
    for f in folders {
        if f.parent_id == parent_id {
            out.push((f.clone(), depth));
            flatten_folders_all(folders, Some(f.id), depth + 1, out);
        }
    }
}

fn picker_toggle_btn(id: &'static str, open: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(20.0))
        .h(px(20.0))
        .rounded_sm()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.0))
        .cursor_pointer()
        .bg(if open {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BG_CHIP)
        })
        .border_1()
        .border_color(if open {
            rgb(theme::ACCENT)
        } else {
            rgb(theme::BORDER)
        })
        .text_color(if open {
            rgb(0xFFFFFF)
        } else {
            rgb(theme::TEXT_SECONDARY)
        })
        .hover(|s| {
            if open {
                s
            } else {
                s.bg(rgb(theme::BG_CHIP_HOVER))
                    .text_color(rgb(theme::TEXT_PRIMARY))
            }
        })
        .child(if open { "×" } else { "＋" })
}

impl MistDeckApp {
    pub fn render_inspector(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.selected_ids.len();

        let s = self.language.s();
        let body = if count == 0 {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .text_size(px(12.5))
                .text_color(rgb(theme::TEXT_MUTED))
                .child(s.insp_empty_hint)
                .into_any_element()
        } else if count > 1 {
            self.render_multi_inspector(count, cx).into_any_element()
        } else if let Some(rec) = self.selected_image().cloned() {
            self.render_single_inspector(rec, cx).into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .id("inspector")
            .w(px(290.0))
            .flex_shrink_0()
            .h_full()
            .overflow_y_scroll()
            .bg(rgb(theme::BG_SIDEBAR))
            .border_l_1()
            .border_color(rgb(theme::BORDER))
            .flex()
            .flex_col()
            .child(body)
    }

    fn render_multi_inspector(&self, count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let selected_ids = self.selected_ids.clone();
        let group_picker_open = self.inspector_group_picker_open;
        let tag_picker_open = self.tag_picker_mode == Some(TagPickerMode::Inspector);
        let tag_btn_bounds = self.inspector_tag_btn_bounds.clone();
        let tag_query = self.add_tag_query.trim().to_lowercase();

        div()
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(lang.fmt_selected_images(count)),
            )
            // Batch rating
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(s.insp_batch_rating))
                    .child(self.render_star_row(0, cx)),
            )
            // Batch tag add
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(field_label(s.insp_batch_tag_add))
                            .child(
                                picker_toggle_btn("btn-insp-tag-picker", tag_picker_open)
                                    .relative()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let next = if this.tag_picker_mode
                                            == Some(TagPickerMode::Inspector)
                                        {
                                            None
                                        } else {
                                            Some(TagPickerMode::Inspector)
                                        };
                                        this.tag_picker_mode = next;
                                        if next.is_some() {
                                            this.inspector_group_picker_open = false;
                                            this.menu_open = false;
                                            this.display_menu_open = false;
                                            this.color_picker_open = false;
                                            this.card_context_menu = None;
                                            this.group_context_menu = None;
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        canvas(
                                            move |bounds, _, _| tag_btn_bounds.set(bounds),
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .inset_0(),
                                    ),
                            ),
                    )
                    .child(self.add_tag_input.clone())
                    .when(!tag_query.is_empty(), |el| {
                        el.child(self.render_tag_picker_list(&[], &tag_query, cx))
                    }),
            )
            // Batch folder assign
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(field_label(s.insp_batch_group_add))
                            .child(
                                picker_toggle_btn("btn-insp-group-picker", group_picker_open)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.inspector_group_picker_open =
                                            !this.inspector_group_picker_open;
                                        if this.inspector_group_picker_open
                                            && this.tag_picker_mode == Some(TagPickerMode::Inspector)
                                        {
                                            this.tag_picker_mode = None;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(group_picker_open, |el| {
                        el.child(self.render_group_picker_list(&selected_ids, &[], cx))
                    }),
            )
    }

    fn render_single_inspector(
        &self,
        rec: crate::model::ImageRecord,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let img_id = rec.id;
        let thumb_source = rec
            .thumb_path
            .as_deref()
            .filter(|p| Path::new(p).exists())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&rec.file_path));
        let tag_map = self.tag_name_map();
        let folder_map = self.folder_name_map();
        let group_picker_open = self.inspector_group_picker_open;
        let tag_picker_open = self.tag_picker_mode == Some(TagPickerMode::Inspector);
        let tag_btn_bounds = self.inspector_tag_btn_bounds.clone();
        let tag_query = self.add_tag_query.trim().to_lowercase();

        div()
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            // Preview
            .child(
                div()
                    .id("inspector-preview")
                    .w_full()
                    .h(px(180.0))
                    .bg(rgb(theme::BG_INPUT))
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_lightbox(img_id, cx);
                    }))
                    .child(img(thumb_source).size_full().object_fit(ObjectFit::Contain)),
            )
            // Dominant colors
            .when(!rec.colors.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label(s.insp_color_palette))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .children(rec.colors.iter().enumerate().map(|(ix, swatch)| {
                                    let rgb_val = swatch.rgb();
                                    let hex = swatch.hex.clone();
                                    let is_active = self.filter.color_filter == Some(rgb_val);
                                    div()
                                        .id(("palette-swatch", ix))
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_0p5()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.filter.color_filter == Some(rgb_val) {
                                                this.filter.color_filter = None;
                                                this.status_message =
                                                    Some(this.language.s().st_color_filter_cleared.to_string());
                                            } else {
                                                this.filter.color_filter = Some(rgb_val);
                                                this.copy_text_to_clipboard(hex.clone(), &hex, cx);
                                            }
                                            this.reload_images(cx);
                                        }))
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(22.0))
                                                .rounded_sm()
                                                .bg(rgb(theme::rgb_to_hex_u32(rgb_val)))
                                                .border_2()
                                                .border_color(if is_active {
                                                    rgb(0xFFFFFF)
                                                } else {
                                                    rgb(theme::BORDER)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(9.5))
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .child(swatch.hex.clone()),
                                        )
                                })),
                        ),
                )
            })
            // Rating
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(s.insp_rating))
                    .child(self.render_star_row(rec.rating, cx)),
            )
            // Editable metadata
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(s.insp_title))
                    .child(self.title_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label("URL"))
                    .child(self.url_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(s.insp_note))
                    .child(self.note_input.clone()),
            )
            .child(
                div()
                    .id("btn-save-meta")
                    .px_2p5()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(theme::ACCENT))
                    .text_color(rgb(0xFFFFFF))
                    .text_size(px(12.0))
                    .text_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                    .child(s.insp_save_meta)
                    .on_click(cx.listener(|this, _, _, cx| this.save_inspector_fields(cx))),
            )
            // Tags
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(field_label(s.insp_tags))
                            .child(
                                picker_toggle_btn("btn-insp-tag-picker", tag_picker_open)
                                    .relative()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let next = if this.tag_picker_mode
                                            == Some(TagPickerMode::Inspector)
                                        {
                                            None
                                        } else {
                                            Some(TagPickerMode::Inspector)
                                        };
                                        this.tag_picker_mode = next;
                                        if next.is_some() {
                                            this.inspector_group_picker_open = false;
                                            this.menu_open = false;
                                            this.display_menu_open = false;
                                            this.color_picker_open = false;
                                            this.card_context_menu = None;
                                            this.group_context_menu = None;
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        canvas(
                                            move |bounds, _, _| tag_btn_bounds.set(bounds),
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .inset_0(),
                                    ),
                            ),
                    )
                    .when(!rec.tag_ids.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .children(rec.tag_ids.iter().map(|&tid| {
                                    let name = tag_map
                                        .get(&tid)
                                        .cloned()
                                        .unwrap_or_else(|| "?".to_string());
                                    let is_active = self.filter.tag_ids.contains(&tid);
                                    div()
                                        .id(("insp-tag-filter", tid as usize))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .pl_2()
                                        .pr_1()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(if is_active {
                                            rgb(theme::BG_SELECTED)
                                        } else {
                                            rgb(theme::BG_CHIP)
                                        })
                                        .border_1()
                                        .border_color(if is_active {
                                            rgb(theme::BORDER_ACTIVE)
                                        } else {
                                            rgb(theme::BORDER)
                                        })
                                        .text_size(px(11.5))
                                        .text_color(rgb(theme::TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .hover(|s| {
                                            if is_active {
                                                s
                                            } else {
                                                s.bg(rgb(theme::BG_CHIP_HOVER))
                                            }
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(pos) =
                                                this.filter.tag_ids.iter().position(|&x| x == tid)
                                            {
                                                this.filter.tag_ids.remove(pos);
                                            } else {
                                                this.filter.tag_ids.push(tid);
                                            }
                                            this.reload_images(cx);
                                        }))
                                        .child(format!("# {name}"))
                                        .child(
                                            div()
                                                .id(("insp-tag-rm", tid as usize))
                                                .px_1()
                                                .rounded_sm()
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .hover(|s| {
                                                    s.bg(rgb(theme::DANGER_BG))
                                                        .text_color(rgb(theme::DANGER))
                                                })
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.remove_tag_from_image(img_id, tid, cx);
                                                }))
                                                .child("×"),
                                        )
                                })),
                        )
                    })
                    .child(self.add_tag_input.clone())
                    .when(!tag_query.is_empty(), |el| {
                        el.child(self.render_tag_picker_list(&rec.tag_ids, &tag_query, cx))
                    }),
            )
            // Folders
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(field_label(s.insp_groups))
                            .child(
                                picker_toggle_btn("btn-insp-group-picker", group_picker_open)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.inspector_group_picker_open =
                                            !this.inspector_group_picker_open;
                                        if this.inspector_group_picker_open
                                            && this.tag_picker_mode == Some(TagPickerMode::Inspector)
                                        {
                                            this.tag_picker_mode = None;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(!rec.folder_ids.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .children(rec.folder_ids.iter().map(|&fid| {
                                    let name = folder_map
                                        .get(&fid)
                                        .cloned()
                                        .unwrap_or_else(|| "?".to_string());
                                    let is_active = self.filter.smart == SmartFilter::Folder(fid);
                                    div()
                                        .id(("insp-folder-filter", fid as usize))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .pl_2()
                                        .pr_1()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(if is_active {
                                            rgb(theme::BG_SELECTED)
                                        } else {
                                            rgb(theme::BG_CHIP)
                                        })
                                        .border_1()
                                        .border_color(if is_active {
                                            rgb(theme::BORDER_ACTIVE)
                                        } else {
                                            rgb(theme::BORDER)
                                        })
                                        .text_size(px(11.5))
                                        .text_color(rgb(theme::TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .hover(|s| {
                                            if is_active {
                                                s
                                            } else {
                                                s.bg(rgb(theme::BG_CHIP_HOVER))
                                            }
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let next =
                                                if this.filter.smart == SmartFilter::Folder(fid) {
                                                    SmartFilter::All
                                                } else {
                                                    SmartFilter::Folder(fid)
                                                };
                                            this.set_smart_filter(next, cx);
                                        }))
                                        .child(name)
                                        .child(
                                            div()
                                                .id(("insp-folder-rm", fid as usize))
                                                .px_1()
                                                .rounded_sm()
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .hover(|s| {
                                                    s.bg(rgb(theme::DANGER_BG))
                                                        .text_color(rgb(theme::DANGER))
                                                })
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.remove_image_from_folder(img_id, fid, cx);
                                                }))
                                                .child("×"),
                                        )
                                })),
                        )
                    })
                    .when(group_picker_open, |el| {
                        el.child(self.render_group_picker_list(&[img_id], &rec.folder_ids, cx))
                    }),
            )
            // File metadata (read-only)
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(s.insp_file_info))
                    .child(info_row(s.insp_resolution, format!("{} × {} px", rec.width, rec.height)))
                    .child(info_row(s.insp_size, format_file_size(rec.file_size)))
                    .child(info_row(s.insp_format, rec.ext.to_ascii_uppercase()))
                    .when_some(rec.taken_at, |el, ts| {
                        el.child(info_row(s.insp_taken_at, format_timestamp_full(ts, lang)))
                    })
                    .child(info_row(s.insp_created_at, format_timestamp_full(rec.created_at, lang)))
                    .child(info_row(s.insp_modified_at, format_timestamp_full(rec.modified_at, lang)))
                    .child(info_row(s.insp_imported_at, format_timestamp_full(rec.imported_at, lang)))
                    .child(
                        div()
                            .mt_1()
                            .p_1p5()
                            .rounded_sm()
                            .bg(rgb(theme::BG_INPUT))
                            .text_size(px(10.5))
                            .text_color(if rec.is_missing {
                                rgb(theme::DANGER)
                            } else {
                                rgb(theme::TEXT_MUTED)
                            })
                            .child(rec.file_path.clone()),
                    ),
            )
            // Shooting metadata (EXIF)
            .when(!rec.exif.is_empty(), |el| {
                let chips = rec.exif.shooting_chips();
                el.child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(rgb(theme::BORDER))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label(s.insp_shooting_info))
                        .when(!chips.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_1()
                                    .pb_1()
                                    .children(chips.into_iter().map(|c| {
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(rgb(theme::BG_CHIP))
                                            .border_1()
                                            .border_color(rgb(theme::BORDER))
                                            .text_size(px(11.0))
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                            .child(c.to_string())
                                    })),
                            )
                        })
                        .when(!rec.exif.camera_model.is_empty(), |el| {
                            el.child(info_row(s.insp_camera, rec.exif.camera_model.clone()))
                        })
                        .when(!rec.exif.lens_model.is_empty(), |el| {
                            el.child(info_row(s.insp_lens, rec.exif.lens_model.clone()))
                        })
                        .when(!rec.exif.f_number.is_empty(), |el| {
                            el.child(info_row(s.insp_f_number, rec.exif.f_number.clone()))
                        })
                        .when(!rec.exif.exposure_time.is_empty(), |el| {
                            el.child(info_row(s.insp_shutter, rec.exif.exposure_time.clone()))
                        })
                        .when(!rec.exif.iso.is_empty(), |el| {
                            el.child(info_row("ISO", rec.exif.iso.clone()))
                        })
                        .when(!rec.exif.focal_length.is_empty(), |el| {
                            el.child(info_row(s.insp_focal_length, rec.exif.focal_length.clone()))
                        })
                        .when(!rec.exif.exposure_bias.is_empty(), |el| {
                            el.child(info_row(s.insp_exposure_bias, rec.exif.exposure_bias.clone()))
                        }),
                )
            })
    }

    fn render_group_picker_list(
        &self,
        target_image_ids: &[i64],
        exclude_folder_ids: &[i64],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut flat = Vec::new();
        flatten_folders_all(&self.folders, None, 0, &mut flat);
        let candidates: Vec<(Folder, usize)> = flat
            .into_iter()
            .filter(|(f, _)| !exclude_folder_ids.contains(&f.id))
            .collect();
        let target_ids = target_image_ids.to_vec();
        let has_children: std::collections::HashSet<i64> = self
            .folders
            .iter()
            .filter_map(|f| f.parent_id)
            .collect();

        div()
            .id("insp-group-picker-list")
            .w_full()
            .max_h(px(180.0))
            .overflow_y_scroll()
            .p_1()
            .rounded_md()
            .bg(rgb(theme::BG_INPUT))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .flex()
            .flex_col()
            .gap_0p5()
            .when(candidates.is_empty(), |el| {
                el.child(
                    div()
                        .px_2()
                        .py_1p5()
                        .text_size(px(11.5))
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(self.language.s().insp_no_available_groups),
                )
            })
            .children(candidates.into_iter().map(|(f, depth)| {
                let fid = f.id;
                let ids = target_ids.clone();
                let count_label = f.format_count(has_children.contains(&fid));
                let indent = px((depth as f32) * 12.0 + 8.0);
                div()
                    .id(("insp-group-opt", fid as usize))
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .pl(indent)
                    .pr_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(theme::BG_SELECTED))
                            .text_color(rgb(theme::TEXT_PRIMARY))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.inspector_group_picker_open = false;
                        this.assign_images_to_folder(&ids, fid, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(12.0))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(f.name),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_size(px(10.5))
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(count_label),
                    )
            }))
    }

    fn render_tag_picker_list(
        &self,
        exclude_tag_ids: &[i64],
        query: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let candidates: Vec<Tag> = self
            .tags
            .iter()
            .filter(|t| !exclude_tag_ids.contains(&t.id))
            .filter(|t| t.name.to_lowercase().contains(query))
            .cloned()
            .collect();

        if candidates.is_empty() {
            return div().into_any_element();
        }

        div()
            .id("insp-tag-picker-list")
            .w_full()
            .max_h(px(190.0))
            .overflow_y_scroll()
            .p_1()
            .rounded_md()
            .bg(rgb(theme::BG_INPUT))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .flex()
            .flex_col()
            .gap_0p5()
            .children(candidates.into_iter().map(|t| {
                let tid = t.id;
                let name = t.name.clone();
                let count = t.image_count;
                div()
                    .id(("insp-tag-opt", tid as usize))
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(theme::BG_SELECTED))
                            .text_color(rgb(theme::TEXT_PRIMARY))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.add_tag_to_selected(&name, cx);
                        this.add_tag_query.clear();
                        this.add_tag_input.update(cx, |inp, cx| inp.set_text("", cx));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(12.0))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(format!("# {}", t.name)),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(count.to_string()),
                    )
            }))
            .into_any_element()
    }

    fn render_star_row(&self, current: u8, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .children((1u8..=5u8).map(|r| {
                let filled = r <= current;
                div()
                    .id(("star-set", r as usize))
                    .text_size(px(18.0))
                    .cursor_pointer()
                    .text_color(if filled {
                        rgb(theme::STAR_ACTIVE)
                    } else {
                        rgb(theme::TEXT_MUTED)
                    })
                    .child("★")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = if current == r { 0 } else { r };
                        this.set_selected_rating(next, cx);
                    }))
            }))
            .when(current > 0, |el| {
                el.child(
                    div()
                        .id("star-clear")
                        .ml_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(theme::BG_CHIP))
                        .text_size(px(10.5))
                        .text_color(rgb(theme::TEXT_MUTED))
                        .cursor_pointer()
                        .child(self.language.s().clear)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_selected_rating(0, cx);
                        })),
                )
            })
    }
}

fn field_label(label: &'static str) -> impl IntoElement {
    div()
        .text_size(px(11.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_MUTED))
        .child(label)
}

fn info_row(label: &'static str, value: String) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .justify_between()
        .text_size(px(11.5))
        .child(div().text_color(rgb(theme::TEXT_MUTED)).child(label))
        .child(div().text_color(rgb(theme::TEXT_SECONDARY)).child(value))
}
