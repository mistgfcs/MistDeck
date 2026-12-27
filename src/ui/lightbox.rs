use std::path::{Path, PathBuf};

use gpui::{
    Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, Resource,
    ScrollEvent, Window, WindowControlArea, div, img, prelude::*, px, rgb, rgba,
};

use crate::model::{effective_timestamp, format_file_size, format_timestamp_full};

use super::{MistDeckApp, theme};

const LB_TOP_BAR_H: f32 = 44.0;
const LB_BOTTOM_BAR_H: f32 = 42.0;
const LB_STAGE_PAD: f32 = 16.0;
const MIN_ZOOM: f32 = 0.05;
const MAX_ZOOM: f32 = 25.0;

fn compute_native_zoom(fit_scale: f32, scale_factor: f32) -> f32 {
    (1.0 / (fit_scale * scale_factor).max(0.01)).clamp(MIN_ZOOM, MAX_ZOOM)
}

fn compute_stage_fit(window: &Window, img_w: f32, img_h: f32) -> (f32, f32, f32) {
    let vp = window.viewport_size();
    let stage_w = vp.width.as_f32().max(200.0);
    let stage_h = (vp.height.as_f32() - LB_TOP_BAR_H - LB_BOTTOM_BAR_H).max(200.0);
    let safe_w = img_w.max(1.0);
    let safe_h = img_h.max(1.0);
    let fit_scale = ((stage_w - LB_STAGE_PAD * 2.0).max(100.0) / safe_w)
        .min((stage_h - LB_STAGE_PAD * 2.0).max(100.0) / safe_h);
    (stage_w, stage_h, fit_scale)
}

impl MistDeckApp {
    fn zoom_lightbox_around(
        &mut self,
        new_zoom: f32,
        cursor_x: f32,
        cursor_y: f32,
        stage_w: f32,
        stage_h: f32,
        cx: &mut Context<Self>,
    ) {
        let clamped = new_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let old_zoom = self.lightbox_zoom.max(MIN_ZOOM);
        if (clamped - old_zoom).abs() < 0.0001 {
            return;
        }
        let ratio = clamped / old_zoom;
        let rel_x = cursor_x - stage_w * 0.5;
        let rel_y = cursor_y - (LB_TOP_BAR_H + stage_h * 0.5);
        self.lightbox_pan.0 = rel_x - (rel_x - self.lightbox_pan.0) * ratio;
        self.lightbox_pan.1 = rel_y - (rel_y - self.lightbox_pan.1) * ratio;
        self.lightbox_zoom = clamped;
        cx.notify();
    }

    pub fn render_lightbox(
        &self,
        image_id: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(pos) = self.images.iter().position(|i| i.id == image_id) else {
            return div().into_any_element();
        };
        let rec = &self.images[pos];
        let total = self.images.len();
        let zoom = self.lightbox_zoom;
        let (pan_x, pan_y) = self.lightbox_pan;
        let dragging = self.lightbox_dragging;

        let img_w = if rec.width > 0 { rec.width as f32 } else { 800.0 };
        let img_h = if rec.height > 0 { rec.height as f32 } else { 600.0 };
        let scale_factor = window.scale_factor().max(0.5);
        let (stage_w, stage_h, fit_scale) = compute_stage_fit(window, img_w, img_h);
        let draw_w = img_w * fit_scale * zoom;
        let draw_h = img_h * fit_scale * zoom;
        let left = (stage_w - draw_w) * 0.5 + pan_x;
        let top = (stage_h - draw_h) * 0.5 + pan_y;
        let native_zoom = compute_native_zoom(fit_scale, scale_factor);
        let display_pct = fit_scale * zoom * scale_factor * 100.0;

        let full_path = self.lightbox_image_path(rec);
        let full_resource = Resource::Path(full_path.clone().into());
        let full_ready = self.lightbox_cache.read(cx).is_loaded(&full_resource);
        let thumb_source = rec
            .thumb_path
            .as_deref()
            .filter(|p| Path::new(p).exists())
            .map(PathBuf::from);
        let title = rec.display_title().to_string();
        let path_str = rec.file_path.clone();
        let date_str = format_timestamp_full(
            effective_timestamp(rec, self.filter.date_field),
            self.language,
        );
        let meta = format!(
            "{} × {} px  |  {}  |  {}  |  {} / {}",
            rec.width,
            rec.height,
            format_file_size(rec.file_size),
            date_str,
            pos + 1,
            total
        );
        let exif_summary = rec.exif.summary_line();
        let rating = rec.rating;

        let full_img = img(full_path)
            .image_cache(&self.lightbox_cache)
            .id(("lb-full", image_id as usize))
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(draw_w))
            .h(px(draw_h))
            .object_fit(ObjectFit::Contain)
            .with_loading(|| div().into_any_element())
            .with_fallback({
                let msg = self.language.s().lb_load_failed;
                move || {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(msg)
                        .into_any_element()
                }
            });

        let stage_content = if full_ready {
            div()
                .relative()
                .size_full()
                .child(full_img)
                .into_any_element()
        } else if let Some(tp) = thumb_source {
            // Instant cached thumbnail while full-res decodes in background.
            div()
                .relative()
                .size_full()
                .child(
                    img(tp)
                        .image_cache(&self.thumb_cache)
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(draw_w))
                        .h(px(draw_h))
                        .object_fit(ObjectFit::Contain),
                )
                .child(full_img)
                .child(
                    div()
                        .absolute()
                        .bottom_3()
                        .right_4()
                        .px_2p5()
                        .py_1()
                        .rounded_md()
                        .bg(rgba(0x16171ACC))
                        .border_1()
                        .border_color(rgb(theme::BORDER))
                        .text_size(px(11.0))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(self.language.s().lb_loading_hi_res),
                )
                .into_any_element()
        } else {
            div()
                .relative()
                .size_full()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(theme::BG_CARD))
                                .border_1()
                                .border_color(rgb(theme::BORDER))
                                .text_size(px(12.5))
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child(self.language.s().lb_loading),
                        ),
                )
                .child(full_img)
                .into_any_element()
        };

        div()
            .id("lightbox-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x0B0C0FF5))
            .flex()
            .flex_col()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.lightbox_dragging {
                    if let Some(last) = this.lightbox_drag_last_pos {
                        let dx = (event.position.x - last.x).as_f32();
                        let dy = (event.position.y - last.y).as_f32();
                        this.lightbox_pan.0 += dx;
                        this.lightbox_pan.1 += dy;
                    }
                    this.lightbox_drag_last_pos = Some(event.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.lightbox_dragging {
                    this.lightbox_dragging = false;
                    this.lightbox_drag_last_pos = None;
                    cx.notify();
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.lightbox_dragging {
                    this.lightbox_dragging = false;
                    this.lightbox_drag_last_pos = None;
                    cx.notify();
                }
            }))
            // Top bar
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(px(LB_TOP_BAR_H))
                    .px_4()
                    .bg(rgba(0x16171AE6))
                    .child(
                        // Draggable title/spacer region so the window can be moved during Lightbox
                        div()
                            .flex_1()
                            .h_full()
                            .min_w(px(32.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .pr_2()
                            .overflow_hidden()
                            .window_control_area(WindowControlArea::Drag)
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .whitespace_nowrap()
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                lb_btn("lb-zoom-out", "−")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lightbox_zoom =
                                            (this.lightbox_zoom / 1.25).max(MIN_ZOOM);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                lb_btn("lb-zoom-fit", "Fit")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lightbox_zoom = 1.0;
                                        this.lightbox_pan = (0.0, 0.0);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                lb_btn("lb-zoom-1to1", "1:1")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.lightbox_zoom = native_zoom;
                                        this.lightbox_pan = (0.0, 0.0);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                lb_btn("lb-zoom-in", "＋")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lightbox_zoom =
                                            (this.lightbox_zoom * 1.25).min(MAX_ZOOM);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .w(px(52.0))
                                    .text_center()
                                    .child(format!("{display_pct:.0}%")),
                            )
                            .child(
                                lb_btn("lb-close", self.language.s().lb_close)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_lightbox(cx);
                                    })),
                            ),
                    ),
            )
            // Center interactive stage (wheel zoom + drag pan + double click toggle)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("lb-stage")
                            .size_full()
                            .relative()
                            .overflow_hidden()
                            .cursor(if dragging {
                                CursorStyle::ClosedHand
                            } else {
                                CursorStyle::OpenHand
                            })
                            .on_scroll(cx.listener(
                                move |this, event: &ScrollEvent, window, cx| {
                                    let dy = event.delta.pixel_delta(px(24.0)).y.as_f32();
                                    if dy.abs() < 0.01 {
                                        return;
                                    }
                                    let factor = if dy > 0.0 { 1.15 } else { 1.0 / 1.15 };
                                    let (sw, sh, _) = compute_stage_fit(window, img_w, img_h);
                                    this.zoom_lightbox_around(
                                        this.lightbox_zoom * factor,
                                        event.position.x.as_f32(),
                                        event.position.y.as_f32(),
                                        sw,
                                        sh,
                                        cx,
                                    );
                                    cx.stop_propagation();
                                },
                            ))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    if event.click_count >= 2 {
                                        if (this.lightbox_zoom - 1.0).abs() < 0.05 {
                                            let (sw, sh, _) =
                                                compute_stage_fit(window, img_w, img_h);
                                            this.zoom_lightbox_around(
                                                2.5,
                                                event.position.x.as_f32(),
                                                event.position.y.as_f32(),
                                                sw,
                                                sh,
                                                cx,
                                            );
                                        } else {
                                            this.lightbox_zoom = 1.0;
                                            this.lightbox_pan = (0.0, 0.0);
                                            cx.notify();
                                        }
                                    } else {
                                        this.lightbox_dragging = true;
                                        this.lightbox_drag_last_pos = Some(event.position);
                                        cx.notify();
                                    }
                                    cx.stop_propagation();
                                }),
                            )
                            .child(stage_content),
                    )
                    .child(
                        div()
                            .id("lb-prev")
                            .absolute()
                            .left_4()
                            .top(px((stage_h - 56.0) * 0.5))
                            .px_3()
                            .py_4()
                            .rounded_md()
                            .bg(rgba(0x22252CCC))
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .text_size(px(20.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::BG_CARD_HOVER)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child("‹")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate_lightbox(-1, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("lb-next")
                            .absolute()
                            .right_4()
                            .top(px((stage_h - 56.0) * 0.5))
                            .px_3()
                            .py_4()
                            .rounded_md()
                            .bg(rgba(0x22252CCC))
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .text_size(px(20.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::BG_CARD_HOVER)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child("›")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate_lightbox(1, cx);
                            })),
                    ),
            )
            // Bottom HUD
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .h(px(LB_BOTTOM_BAR_H))
                    .px_4()
                    .bg(rgba(0x16171AE6))
                    .text_size(px(11.5))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(meta)
                            .when(!exif_summary.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(rgb(theme::BG_CHIP))
                                        .border_1()
                                        .border_color(rgb(theme::BORDER))
                                        .text_color(rgb(theme::TEXT_PRIMARY))
                                        .child(exif_summary),
                                )
                            })
                            .when(rating > 0, |el| {
                                el.child(
                                    div()
                                        .text_color(rgb(theme::STAR_ACTIVE))
                                        .child("★".repeat(rating as usize)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(path_str),
                    ),
            )
            .into_any_element()
    }
}

fn lb_btn(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_md()
        .bg(rgb(theme::BG_CHIP))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .text_size(px(12.0))
        .text_color(rgb(theme::TEXT_PRIMARY))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_native_zoom_accounts_for_hidpi_scale_factor() {
        let img_w = 4000.0_f32;
        let fit_scale = 0.25_f32;
        for sf in [1.0_f32, 1.25, 1.5, 2.0] {
            let nz = compute_native_zoom(fit_scale, sf);
            let physical_w = img_w * fit_scale * nz * sf;
            assert!(
                (physical_w - img_w).abs() < 0.5,
                "expected physical width {img_w} at scale_factor={sf}, got {physical_w}"
            );
            let pct = fit_scale * nz * sf * 100.0;
            assert!(
                (pct - 100.0).abs() < 0.1,
                "expected 100% at scale_factor={sf}, got {pct}"
            );
        }
    }
}
