use gpui::{
    Context, MouseButton, ObjectFit, Window, WindowControlArea, canvas, div, img, prelude::*, px,
    rgb,
};

use super::icons::{
    ICON_CALENDAR_SVG, ICON_DISPLAY_SVG, ICON_EYEDROPPER_SVG, ICON_FILTER_SVG, ICON_INSPECTOR_SVG,
    ICON_TAG_SVG, app_icon_image, icon_svg,
};
use super::{MistDeckApp, TagPickerMode, theme};

impl MistDeckApp {
    pub fn render_toolbar(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_search = !self.search_input.read(cx).text().is_empty();
        let show_filter = self.show_filter_bar;
        let has_refinement = self.filter.has_active_refinement();
        let show_inspector = self.show_inspector;
        let is_maximized = window.is_maximized();
        let lightbox_open = self.lightbox_image_id.is_some();
        let menu_open = self.menu_open;
        let display_menu_open = self.display_menu_open;
        let has_update = self.update_available.is_some();

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .h(px(42.0))
            .pl_2()
            .pr_0()
            .bg(rgb(theme::BG_TOOLBAR))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                // Left: App icon menu button
                div()
                    .id("btn-app-menu")
                    .relative()
                    .w(px(28.0))
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if menu_open {
                        rgb(theme::BG_SELECTED)
                    } else {
                        rgb(theme::BG_TOOLBAR)
                    })
                    .border_1()
                    .border_color(if menu_open {
                        rgb(theme::BORDER_ACTIVE)
                    } else {
                        rgb(theme::BG_TOOLBAR)
                    })
                    .hover(|s| {
                        if menu_open {
                            s
                        } else {
                            s.bg(rgb(theme::BG_CHIP))
                                .border_color(rgb(theme::BORDER))
                        }
                    })
                    .child(
                        img(app_icon_image())
                            .size(px(20.0))
                            .rounded(px(4.5))
                            .object_fit(ObjectFit::Cover),
                    )
                    .when(has_update, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top(px(3.0))
                                .right(px(3.0))
                                .size(px(6.0))
                                .rounded_full()
                                .bg(rgb(theme::ACCENT)),
                        )
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.menu_open = !this.menu_open;
                        if this.menu_open {
                            this.display_menu_open = false;
                            this.date_filter_open = false;
                            this.tag_picker_mode = None;
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w(px(24.0))
                    .when(!lightbox_open, |el| {
                        el.window_control_area(WindowControlArea::Drag)
                    }),
            )
            .child(
                // Right: Search, Tile size slider, Display settings icon, Filter icon, Inspector icon
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .w(px(210.0))
                            .child(div().flex_1().child(self.search_input.clone()))
                            .when(has_search, |el| {
                                el.child(
                                    div()
                                        .id("btn-clear-search")
                                        .px_1p5()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .hover(|s| s.text_color(rgb(theme::TEXT_PRIMARY)))
                                        .child("×")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.search_input.update(cx, |inp, cx| inp.clear(cx));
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
                            .child(
                                icon_btn(
                                    "btn-display-menu",
                                    display_menu_open,
                                    ICON_DISPLAY_SVG,
                                    15.0,
                                )
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.display_menu_open = !this.display_menu_open;
                                    if this.display_menu_open {
                                        this.menu_open = false;
                                        this.date_filter_open = false;
                                        this.tag_picker_mode = None;
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(
                                icon_btn("btn-toggle-filter", show_filter, ICON_FILTER_SVG, 15.0)
                                    .relative()
                                    .when(!show_filter && has_refinement, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .top(px(4.0))
                                                .right(px(4.0))
                                                .size(px(6.0))
                                                .rounded_full()
                                                .bg(rgb(theme::ACCENT)),
                                        )
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_filter_bar = !this.show_filter_bar;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                icon_btn(
                                    "btn-toggle-inspector",
                                    show_inspector,
                                    ICON_INSPECTOR_SVG,
                                    15.0,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_inspector = !this.show_inspector;
                                    this.persist_display_settings();
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .child(
                // Integrated OS window controls (no native titlebar)
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .h_full()
                    .ml_1()
                    .child(
                        div()
                            .id("win-ctrl-min")
                            .w(px(38.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .hover(|s| {
                                s.bg(rgb(theme::BG_CARD_HOVER))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                            })
                            .when(!lightbox_open, |el| {
                                el.window_control_area(WindowControlArea::Min)
                            })
                            .child("─"),
                    )
                    .child(
                        div()
                            .id("win-ctrl-max")
                            .w(px(38.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .hover(|s| {
                                s.bg(rgb(theme::BG_CARD_HOVER))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                            })
                            .when(!lightbox_open, |el| {
                                el.window_control_area(WindowControlArea::Max)
                            })
                            .child(if is_maximized { "❐" } else { "□" }),
                    )
                    .child(
                        div()
                            .id("win-ctrl-close")
                            .w(px(40.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .hover(|s| s.bg(rgb(0xC42B1C)).text_color(rgb(0xFFFFFF)))
                            .when(!lightbox_open, |el| {
                                el.window_control_area(WindowControlArea::Close)
                            })
                            .child("×"),
                    ),
            )
    }

    pub fn render_filter_strip(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let min_rating = self.filter.min_rating;
        let ext_filter = self.filter.ext_filter.clone();
        let color_filter = self.filter.color_filter;
        let exts = self.extensions.clone();
        let has_refinement = self.filter.has_active_refinement();
        let active_tags = self.filter.tag_ids.clone();
        let tag_btn_bounds = self.tag_picker_btn_bounds.clone();
        let tag_btn_active =
            self.tag_picker_mode == Some(TagPickerMode::Filter) || !active_tags.is_empty();
        let tag_btn_label = if active_tags.is_empty() {
            s.filter_tags.to_string()
        } else {
            lang.fmt_tag_btn_count(active_tags.len())
        };
        let active_date_filter = self.filter.date_filter;
        let date_btn_bounds = self.date_filter_btn_bounds.clone();
        let date_btn_active = self.date_filter_open || active_date_filter.is_some();
        let date_btn_label = active_date_filter
            .map(|df| df.label(lang))
            .unwrap_or_else(|| s.filter_date.to_string());

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .min_h(px(34.0))
            .px_3()
            .py_1()
            .bg(rgb(theme::BG_SIDEBAR))
            .border_b_1()
            .border_color(rgb(theme::BORDER_SUBTLE))
            .text_size(px(11.5))
            .overflow_hidden()
            .child(
                // Rating chips
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(rgb(theme::TEXT_MUTED)).mr_1().child(s.filter_rating))
                    .children((0u8..=5u8).map(|r| {
                        let label = if r == 0 {
                            s.all.to_string()
                        } else if r == 5 {
                            "★5".to_string()
                        } else {
                            format!("★{r}+")
                        };
                        let active = min_rating == r;
                        filter_chip(("filter-rate", r as usize), label, active).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.filter.min_rating = r;
                                this.reload_images(cx);
                            }),
                        )
                    })),
            )
            .when(!exts.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(div().text_color(rgb(theme::TEXT_MUTED)).mr_1().child(s.filter_format))
                        .child(
                            filter_chip("filter-ext-all", s.all, ext_filter.is_none()).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.filter.ext_filter = None;
                                    this.reload_images(cx);
                                }),
                            ),
                        )
                        .children(exts.into_iter().take(8).enumerate().map(|(idx, ext)| {
                            let active = ext_filter
                                .as_deref()
                                .is_some_and(|cur| cur.eq_ignore_ascii_case(&ext));
                            let ext_for_click = ext.clone();
                            filter_chip(("filter-ext", idx), ext.to_ascii_uppercase(), active)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.filter.ext_filter = Some(ext_for_click.clone());
                                    this.reload_images(cx);
                                }))
                        })),
                )
            })
            .child(
                // Color filter swatches
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(rgb(theme::TEXT_MUTED)).mr_1().child(s.filter_color))
                    .children(
                        theme::PRESET_COLORS
                            .iter()
                            .enumerate()
                            .map(|(idx, &(_name, rgb_val))| {
                                let active = color_filter == Some(rgb_val);
                                div()
                                    .id(("filter-color", idx))
                                    .size(px(16.0))
                                    .rounded_full()
                                    .bg(rgb(theme::rgb_to_hex_u32(rgb_val)))
                                    .border_2()
                                    .border_color(if active {
                                        rgb(0xFFFFFF)
                                    } else {
                                        rgb(theme::BORDER)
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.filter.color_filter == Some(rgb_val) {
                                            this.filter.color_filter = None;
                                        } else {
                                            this.filter.color_filter = Some(rgb_val);
                                        }
                                        this.reload_images(cx);
                                    }))
                            }),
                    )
                    .child(
                        div()
                            .id("btn-color-picker")
                            .relative()
                            .w(px(24.0))
                            .h(px(22.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(if self.color_picker_open {
                                rgb(theme::BG_SELECTED)
                            } else {
                                rgb(theme::BG_CHIP)
                            })
                            .border_1()
                            .border_color(if self.color_picker_open {
                                rgb(theme::BORDER_ACTIVE)
                            } else {
                                rgb(theme::BORDER_SUBTLE)
                            })
                            .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_color_picker(cx);
                            }))
                            .child(icon_svg(
                                ICON_EYEDROPPER_SVG,
                                14.0,
                                if self.color_picker_open || color_filter.is_some() {
                                    theme::TEXT_PRIMARY
                                } else {
                                    theme::TEXT_SECONDARY
                                },
                            ))
                            .when_some(color_filter, |el, rgb_val| {
                                el.child(
                                    div()
                                        .absolute()
                                        .bottom(px(2.0))
                                        .right(px(2.0))
                                        .size(px(7.0))
                                        .rounded_full()
                                        .bg(rgb(theme::rgb_to_hex_u32(rgb_val)))
                                        .border_1()
                                        .border_color(rgb(0xFFFFFF)),
                                )
                            }),
                    )
                    .when(color_filter.is_some(), |el| {
                        el.child(
                            filter_chip("filter-color-clear", "×", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.filter.color_filter = None;
                                    this.reload_images(cx);
                                },
                            )),
                        )
                    }),
            )
            // Tag picker popup trigger
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id("btn-tag-picker")
                            .relative()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .whitespace_nowrap()
                            .bg(if tag_btn_active {
                                rgb(theme::BG_SELECTED)
                            } else {
                                rgb(theme::BG_CHIP)
                            })
                            .border_1()
                            .border_color(if tag_btn_active {
                                rgb(theme::BORDER_ACTIVE)
                            } else {
                                rgb(theme::BORDER_SUBTLE)
                            })
                            .text_color(if tag_btn_active {
                                rgb(theme::TEXT_PRIMARY)
                            } else {
                                rgb(theme::TEXT_SECONDARY)
                            })
                            .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let next = if this.tag_picker_mode == Some(TagPickerMode::Filter) {
                                    None
                                } else {
                                    Some(TagPickerMode::Filter)
                                };
                                this.tag_picker_mode = next;
                                if next.is_some() {
                                    this.color_picker_open = false;
                                    this.date_filter_open = false;
                                    this.menu_open = false;
                                    this.display_menu_open = false;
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
                            )
                            .child(icon_svg(
                                ICON_TAG_SVG,
                                12.5,
                                if tag_btn_active {
                                    theme::TEXT_PRIMARY
                                } else {
                                    theme::TEXT_SECONDARY
                                },
                            ))
                            .child(tag_btn_label),
                    )
                    .when(!active_tags.is_empty(), |el| {
                        el.child(
                            filter_chip("filter-tag-clear", "×", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.filter.tag_ids.clear();
                                    this.reload_images(cx);
                                },
                            )),
                        )
                    }),
            )
            // Date filter popup trigger
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id("btn-date-filter")
                            .relative()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .whitespace_nowrap()
                            .bg(if date_btn_active {
                                rgb(theme::BG_SELECTED)
                            } else {
                                rgb(theme::BG_CHIP)
                            })
                            .border_1()
                            .border_color(if date_btn_active {
                                rgb(theme::BORDER_ACTIVE)
                            } else {
                                rgb(theme::BORDER_SUBTLE)
                            })
                            .text_color(if date_btn_active {
                                rgb(theme::TEXT_PRIMARY)
                            } else {
                                rgb(theme::TEXT_SECONDARY)
                            })
                            .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_date_filter_popup(cx);
                            }))
                            .child(
                                canvas(
                                    move |bounds, _, _| date_btn_bounds.set(bounds),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(icon_svg(
                                ICON_CALENDAR_SVG,
                                12.5,
                                if date_btn_active {
                                    theme::TEXT_PRIMARY
                                } else {
                                    theme::TEXT_SECONDARY
                                },
                            ))
                            .child(date_btn_label),
                    )
                    .when(active_date_filter.is_some(), |el| {
                        el.child(
                            filter_chip("filter-date-clear", "×", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.filter.date_filter = None;
                                    this.reload_images(cx);
                                },
                            )),
                        )
                    }),
            )
            .when(has_refinement, |el| {
                el.child(
                    div()
                        .id("btn-reset-filters")
                        .ml_auto()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(theme::DANGER_BG))
                        .text_color(rgb(theme::DANGER))
                        .cursor_pointer()
                        .child(s.filter_reset)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.filter.clear_refinements();
                            this.search_input.update(cx, |inp, cx| inp.set_text("", cx));
                            this.reload_images(cx);
                        })),
                )
            })
    }
}

fn icon_btn(
    id: &'static str,
    active: bool,
    svg_data: &'static [u8],
    size_px: f32,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(28.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .bg(if active {
            rgb(theme::BG_SELECTED)
        } else {
            rgb(theme::BG_TOOLBAR)
        })
        .border_1()
        .border_color(if active {
            rgb(theme::BORDER_ACTIVE)
        } else {
            rgb(theme::BG_TOOLBAR)
        })
        .hover(|s| {
            if active {
                s
            } else {
                s.bg(rgb(theme::BG_CHIP))
                    .border_color(rgb(theme::BORDER))
            }
        })
        .child(icon_svg(
            svg_data,
            size_px,
            if active {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        ))
}

fn filter_chip(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded_sm()
        .cursor_pointer()
        .whitespace_nowrap()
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
