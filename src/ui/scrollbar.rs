use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, ListOffset, MouseButton, MouseDownEvent, Pixels, canvas, div, point,
    prelude::*, px, rgb, rgba,
};

use super::gallery::{CARD_GAP, CARD_META_HEIGHT, DATE_HEADER_HEIGHT, GALLERY_PADDING};
use super::{GalleryRow, MistDeckApp, theme};

pub(super) const SCROLLBAR_TRACK_W: f32 = 12.0;
pub(super) const SCROLLBAR_THUMB_W: f32 = 6.0;
pub(super) const SCROLLBAR_TRACK_PAD: f32 = 4.0;
pub(super) const SCROLLBAR_MIN_THUMB_H: f32 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarTarget {
    Gallery,
    Groups,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollbarDrag {
    pub target: ScrollbarTarget,
    pub grab_offset_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarMetrics {
    pub track_h: f32,
    pub thumb_top: f32,
    pub thumb_h: f32,
    pub max_scroll: f32,
}

pub fn compute_scrollbar_metrics(
    viewport_h: f32,
    content_h: f32,
    scroll_top: f32,
    track_pad: f32,
    min_thumb_h: f32,
) -> Option<ScrollbarMetrics> {
    if viewport_h <= 1.0 || content_h <= viewport_h + 1.0 {
        return None;
    }
    let max_scroll = (content_h - viewport_h).max(0.0);
    let track_h = (viewport_h - track_pad * 2.0).max(min_thumb_h);
    let thumb_h = ((viewport_h / content_h) * track_h).clamp(min_thumb_h, track_h);
    let scrollable_track = (track_h - thumb_h).max(0.0);
    let ratio = (scroll_top / max_scroll).clamp(0.0, 1.0);
    let thumb_top = track_pad + ratio * scrollable_track;
    Some(ScrollbarMetrics {
        track_h,
        thumb_top,
        thumb_h,
        max_scroll,
    })
}

pub fn scroll_top_from_pointer_y(
    rel_y: f32,
    grab_offset_y: f32,
    track_pad: f32,
    metrics: &ScrollbarMetrics,
) -> f32 {
    let scrollable_track = (metrics.track_h - metrics.thumb_h).max(0.0);
    if scrollable_track <= 0.0 {
        return 0.0;
    }
    let ratio = ((rel_y - grab_offset_y - track_pad) / scrollable_track).clamp(0.0, 1.0);
    ratio * metrics.max_scroll
}

pub fn gallery_row_height(row: &GalleryRow, tile_size: f32, is_last: bool) -> f32 {
    match row {
        GalleryRow::DateHeader { .. } => DATE_HEADER_HEIGHT,
        GalleryRow::ImageRow { .. } => {
            tile_size + CARD_META_HEIGHT + CARD_GAP + if is_last { GALLERY_PADDING } else { 0.0 }
        }
    }
}

pub fn gallery_total_and_scroll(
    rows: &[GalleryRow],
    tile_size: f32,
    scroll_top: ListOffset,
) -> (f32, f32) {
    let mut total_h = 0.0_f32;
    let mut scroll_y = 0.0_f32;
    let len = rows.len();
    for (ix, row) in rows.iter().enumerate() {
        let h = gallery_row_height(row, tile_size, ix + 1 == len);
        if ix < scroll_top.item_ix {
            scroll_y += h;
        } else if ix == scroll_top.item_ix {
            scroll_y += scroll_top.offset_in_item.as_f32().clamp(0.0, h);
        }
        total_h += h;
    }
    (total_h, scroll_y)
}

pub fn gallery_list_offset_for_y(
    rows: &[GalleryRow],
    tile_size: f32,
    target_y: f32,
) -> ListOffset {
    if rows.is_empty() {
        return ListOffset {
            item_ix: 0,
            offset_in_item: px(0.0),
        };
    }
    let clamped_y = target_y.max(0.0);
    let mut acc = 0.0_f32;
    let len = rows.len();
    for (ix, row) in rows.iter().enumerate() {
        let h = gallery_row_height(row, tile_size, ix + 1 == len);
        if clamped_y < acc + h || ix + 1 == len {
            return ListOffset {
                item_ix: ix,
                offset_in_item: px((clamped_y - acc).clamp(0.0, h)),
            };
        }
        acc += h;
    }
    ListOffset {
        item_ix: len - 1,
        offset_in_item: px(0.0),
    }
}

impl MistDeckApp {
    pub(super) fn gallery_scrollbar_metrics(&self) -> Option<ScrollbarMetrics> {
        let viewport_h = self.list_state.viewport_bounds().size.height.as_f32();
        let (content_h, scroll_top) = gallery_total_and_scroll(
            &self.gallery_rows,
            self.tile_size,
            self.list_state.logical_scroll_top(),
        );
        compute_scrollbar_metrics(
            viewport_h,
            content_h,
            scroll_top,
            SCROLLBAR_TRACK_PAD,
            SCROLLBAR_MIN_THUMB_H,
        )
    }

    pub(super) fn group_scrollbar_metrics(&self) -> Option<ScrollbarMetrics> {
        let viewport_h = self.group_scroll_handle.bounds().size.height.as_f32();
        let max_y = self.group_scroll_handle.max_offset().y.as_f32().max(0.0);
        let content_h = viewport_h + max_y;
        let scroll_top = (-self.group_scroll_handle.offset().y.as_f32()).clamp(0.0, max_y);
        compute_scrollbar_metrics(
            viewport_h,
            content_h,
            scroll_top,
            SCROLLBAR_TRACK_PAD,
            SCROLLBAR_MIN_THUMB_H,
        )
    }

    pub(super) fn update_scrollbar_drag(
        &mut self,
        drag: ScrollbarDrag,
        pointer_y: Pixels,
        cx: &mut Context<Self>,
    ) {
        match drag.target {
            ScrollbarTarget::Gallery => {
                let Some(metrics) = self.gallery_scrollbar_metrics() else {
                    return;
                };
                let track_top = self.gallery_scrollbar_bounds.get().origin.y.as_f32();
                let rel_y = pointer_y.as_f32() - track_top;
                let target_y = scroll_top_from_pointer_y(
                    rel_y,
                    drag.grab_offset_y,
                    SCROLLBAR_TRACK_PAD,
                    &metrics,
                );
                let offset = gallery_list_offset_for_y(&self.gallery_rows, self.tile_size, target_y);
                self.list_state.scroll_to(offset);
                cx.notify();
            }
            ScrollbarTarget::Groups => {
                let Some(metrics) = self.group_scrollbar_metrics() else {
                    return;
                };
                let track_top = self.group_scrollbar_bounds.get().origin.y.as_f32();
                let rel_y = pointer_y.as_f32() - track_top;
                let target_y = scroll_top_from_pointer_y(
                    rel_y,
                    drag.grab_offset_y,
                    SCROLLBAR_TRACK_PAD,
                    &metrics,
                );
                self.group_scroll_handle
                    .set_offset(point(px(0.0), px(-target_y)));
                cx.notify();
            }
        }
    }

    pub(super) fn render_gallery_scrollbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_vertical_scrollbar(
            "gallery-scrollbar",
            ScrollbarTarget::Gallery,
            self.gallery_scrollbar_metrics(),
            self.gallery_scrollbar_bounds.clone(),
            cx,
        )
    }

    pub(super) fn render_group_scrollbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_vertical_scrollbar(
            "group-scrollbar",
            ScrollbarTarget::Groups,
            self.group_scrollbar_metrics(),
            self.group_scrollbar_bounds.clone(),
            cx,
        )
    }

    pub(super) fn render_vertical_scrollbar(
        &self,
        id: &'static str,
        target: ScrollbarTarget,
        metrics: Option<ScrollbarMetrics>,
        bounds_cell: Rc<Cell<Bounds<Pixels>>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(m) = metrics else {
            return div().into_any_element();
        };
        let is_dragging = self
            .scrollbar_drag
            .is_some_and(|d| d.target == target);
        let bounds_for_canvas = bounds_cell.clone();

        div()
            .id(id)
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(SCROLLBAR_TRACK_W))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xFFFFFF0A)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.suppress_next_marquee = true;
                    let track_top = bounds_cell.get().origin.y.as_f32();
                    let rel_y = event.position.y.as_f32() - track_top;
                    if rel_y >= m.thumb_top && rel_y <= m.thumb_top + m.thumb_h {
                        this.scrollbar_drag = Some(ScrollbarDrag {
                            target,
                            grab_offset_y: rel_y - m.thumb_top,
                        });
                        cx.notify();
                    } else {
                        let drag = ScrollbarDrag {
                            target,
                            grab_offset_y: m.thumb_h * 0.5,
                        };
                        this.scrollbar_drag = Some(drag);
                        this.update_scrollbar_drag(drag, event.position.y, cx);
                    }
                }),
            )
            .child(
                canvas(
                    move |bounds, _, _| bounds_for_canvas.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .left(px((SCROLLBAR_TRACK_W - SCROLLBAR_THUMB_W) * 0.5))
                    .top(px(m.thumb_top))
                    .w(px(SCROLLBAR_THUMB_W))
                    .h(px(m.thumb_h))
                    .rounded_full()
                    .bg(if is_dragging {
                        rgb(theme::ACCENT)
                    } else {
                        rgba(0x9BA3B066)
                    })
                    .hover(|s| {
                        if is_dragging {
                            s
                        } else {
                            s.bg(rgba(0x9BA3B0AA))
                        }
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_none_when_content_fits_and_proportional_when_overflowing() {
        assert!(compute_scrollbar_metrics(400.0, 400.0, 0.0, 4.0, 28.0).is_none());
        assert!(compute_scrollbar_metrics(400.0, 300.0, 0.0, 4.0, 28.0).is_none());
        assert!(compute_scrollbar_metrics(0.0, 1000.0, 0.0, 4.0, 28.0).is_none());

        let m = compute_scrollbar_metrics(500.0, 1000.0, 250.0, 4.0, 28.0).unwrap();
        assert!((m.max_scroll - 500.0).abs() < 0.01);
        assert!((m.track_h - 492.0).abs() < 0.01);
        assert!((m.thumb_h - 246.0).abs() < 0.01);
        assert!((m.thumb_top - (4.0 + 123.0)).abs() < 0.01);
    }

    #[test]
    fn scroll_top_mapping_roundtrips_at_bounds_and_midpoint() {
        let m = compute_scrollbar_metrics(400.0, 1200.0, 0.0, 4.0, 28.0).unwrap();
        assert_eq!(scroll_top_from_pointer_y(0.0, 0.0, 4.0, &m), 0.0);
        let bottom = scroll_top_from_pointer_y(1000.0, 0.0, 4.0, &m);
        assert!((bottom - m.max_scroll).abs() < 0.01);

        let mid_y = 4.0 + (m.track_h - m.thumb_h) * 0.5 + m.thumb_h * 0.5;
        let mid_scroll = scroll_top_from_pointer_y(mid_y, m.thumb_h * 0.5, 4.0, &m);
        assert!((mid_scroll - m.max_scroll * 0.5).abs() < 0.01);
    }

    #[test]
    fn gallery_offset_mapping_handles_headers_and_image_rows() {
        let rows = vec![
            GalleryRow::DateHeader {
                key: "2026-12-27".to_string(),
                label: "2026-12-27".to_string(),
                count: 2,
                collapsed: false,
                image_ids: vec![1, 2],
            },
            GalleryRow::ImageRow {
                indices: vec![0, 1],
            },
            GalleryRow::ImageRow {
                indices: vec![2],
            },
        ];
        let tile = 150.0;
        let row_h = tile + CARD_META_HEIGHT + CARD_GAP;
        let last_h = row_h + GALLERY_PADDING;
        let (total, y0) = gallery_total_and_scroll(
            &rows,
            tile,
            ListOffset {
                item_ix: 0,
                offset_in_item: px(0.0),
            },
        );
        assert!((total - (DATE_HEADER_HEIGHT + row_h + last_h)).abs() < 0.01);
        assert!((y0 - 0.0).abs() < 0.01);

        let off = gallery_list_offset_for_y(&rows, tile, DATE_HEADER_HEIGHT + row_h + 25.0);
        assert_eq!(off.item_ix, 2);
        assert!((off.offset_in_item.as_f32() - 25.0).abs() < 0.01);

        let (_, roundtrip_y) = gallery_total_and_scroll(&rows, tile, off);
        assert!((roundtrip_y - (DATE_HEADER_HEIGHT + row_h + 25.0)).abs() < 0.01);
    }
}
