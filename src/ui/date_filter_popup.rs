use chrono::{Datelike, Local};
use gpui::{Context, MouseButton, Window, div, prelude::*, px, rgb, rgba};

use crate::model::{DateField, DateFilter, DateFilterOp, PartialDate, days_in_month};

use super::widgets::{compute_popup_placement, popup_section_label, popup_seg_btn, small_btn};
use super::{MistDeckApp, theme};

impl MistDeckApp {
    pub fn apply_date_filter_draft(&mut self, cx: &mut Context<Self>) {
        let mut draft = self.date_filter_draft;
        draft.start = draft.start.clamped();
        if draft.op == DateFilterOp::Between {
            draft.end = Some(draft.end.unwrap_or(draft.start).clamped());
        } else {
            draft.end = None;
        }
        self.date_filter_draft = draft;
        self.filter.date_filter = Some(draft);
        self.reload_images(cx);
    }

    pub fn open_date_filter_popup(&mut self, cx: &mut Context<Self>) {
        self.date_filter_open = !self.date_filter_open;
        if self.date_filter_open {
            self.color_picker_open = false;
            self.tag_picker_mode = None;
            self.menu_open = false;
            self.display_menu_open = false;
            self.card_context_menu = None;
            self.group_context_menu = None;
            self.date_filter_editing_end = false;
            if let Some(active) = self.filter.date_filter {
                self.date_filter_draft = active;
            } else {
                let default_year = self
                    .available_years
                    .first()
                    .copied()
                    .unwrap_or_else(|| Local::now().year());
                self.date_filter_draft = DateFilter {
                    op: DateFilterOp::OnOrAfter,
                    start: PartialDate {
                        year: default_year,
                        month: None,
                        day: None,
                    },
                    end: Some(PartialDate {
                        year: default_year,
                        month: None,
                        day: None,
                    }),
                };
            }
        }
        cx.notify();
    }

    fn update_active_date_endpoint(&mut self, f: impl FnOnce(&mut PartialDate), cx: &mut Context<Self>) {
        let edit_end = self.date_filter_draft.op == DateFilterOp::Between && self.date_filter_editing_end;
        if edit_end {
            let mut end = self.date_filter_draft.end.unwrap_or(self.date_filter_draft.start);
            f(&mut end);
            self.date_filter_draft.end = Some(end.clamped());
        } else {
            let mut start = self.date_filter_draft.start;
            f(&mut start);
            self.date_filter_draft.start = start.clamped();
        }
        self.apply_date_filter_draft(cx);
    }

    pub(super) fn render_date_filter_popup(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        const PANEL_W: f32 = 340.0;
        let lang = self.language;
        let s = lang.s();
        let draft = self.date_filter_draft;
        let op = draft.op;
        let editing_end = op == DateFilterOp::Between && self.date_filter_editing_end;
        let current_endpoint = if editing_end {
            draft.end.unwrap_or(draft.start).clamped()
        } else {
            draft.start.clamped()
        };
        let cur_year = current_endpoint.year;
        let cur_month = current_endpoint.month;
        let cur_day = current_endpoint.day;
        let current_field = self.filter.date_field;

        let now = Local::now();
        let mut quick_years = self.available_years.clone();
        if quick_years.is_empty() {
            quick_years.push(now.year());
        }
        quick_years.truncate(8);

        let placement = compute_popup_placement(
            window,
            self.date_filter_btn_bounds.get(),
            PANEL_W,
            false,
            false,
            0.0,
            24.0,
            180.0,
            520.0,
            320.0,
            78.0,
        );
        let top_px = placement.top.unwrap_or(78.0);

        let month_count_days = cur_month.map(|m| days_in_month(cur_year, m)).unwrap_or(31);
        let month_rows: Vec<Vec<u32>> = (1..=12).collect::<Vec<_>>().chunks(6).map(|c| c.to_vec()).collect();
        let day_rows: Vec<Vec<u32>> = (1..=month_count_days)
            .collect::<Vec<_>>()
            .chunks(7)
            .map(|c| c.to_vec())
            .collect();

        let fields = [DateField::Effective, DateField::Imported, DateField::Modified];

        div()
            .id("date-filter-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000001))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.date_filter_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("date-filter-panel")
                    .absolute()
                    .top(px(top_px))
                    .left(px(placement.x))
                    .w(px(PANEL_W))
                    .p_3()
                    .rounded_md()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Condition operator
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(popup_section_label(s.df_condition))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .children(DateFilterOp::ALL.into_iter().enumerate().map(|(ix, opt)| {
                                        let active = opt == op;
                                        popup_seg_btn(("df-op", ix), opt.label(lang), active).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.date_filter_draft.op = opt;
                                                if opt == DateFilterOp::Between
                                                    && this.date_filter_draft.end.is_none()
                                                {
                                                    this.date_filter_draft.end =
                                                        Some(this.date_filter_draft.start);
                                                }
                                                if opt != DateFilterOp::Between {
                                                    this.date_filter_editing_end = false;
                                                }
                                                this.apply_date_filter_draft(cx);
                                            }),
                                        )
                                    })),
                            ),
                    )
                    // Start / End endpoint selector when Between
                    .when(op == DateFilterOp::Between, |el| {
                        let start_lbl = format!("{}: {}", s.df_start, draft.start.format_short());
                        let end_lbl = format!(
                            "{}: {}",
                            s.df_end,
                            draft.end.unwrap_or(draft.start).format_short()
                        );
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1()
                                .child(
                                    date_cell_btn("df-tab-start", start_lbl, !editing_end)
                                        .flex_1()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.date_filter_editing_end = false;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    date_cell_btn("df-tab-end", end_lbl, editing_end)
                                        .flex_1()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.date_filter_editing_end = true;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    // Year selector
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
                                    .child(popup_section_label(s.df_year))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                small_btn("df-year-dec", "−").on_click(cx.listener(
                                                    |this, _, _, cx| {
                                                        this.update_active_date_endpoint(
                                                            |d| d.year -= 1,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            )
                                            .child(
                                                div()
                                                    .w(px(48.0))
                                                    .flex()
                                                    .justify_center()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                                    .child(cur_year.to_string()),
                                            )
                                            .child(
                                                small_btn("df-year-inc", "+").on_click(cx.listener(
                                                    |this, _, _, cx| {
                                                        this.update_active_date_endpoint(
                                                            |d| d.year += 1,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_1()
                                    .children(quick_years.into_iter().map(|y| {
                                        let active = y == cur_year;
                                        date_cell_btn(("df-year-chip", y as usize), y.to_string(), active)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.update_active_date_endpoint(
                                                    |d| d.year = y,
                                                    cx,
                                                );
                                            }))
                                    })),
                            ),
                    )
                    // Month selector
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
                                    .child(popup_section_label(s.df_month))
                                    .child(
                                        date_cell_btn("df-month-any", s.df_any, cur_month.is_none())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.update_active_date_endpoint(
                                                    |d| {
                                                        d.month = None;
                                                        d.day = None;
                                                    },
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                            .children(month_rows.into_iter().enumerate().map(|(r_ix, row)| {
                                div()
                                    .id(("df-month-row", r_ix))
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .children(row.into_iter().map(|m| {
                                        let active = cur_month == Some(m);
                                        date_cell_btn(("df-month", m as usize), m.to_string(), active)
                                            .flex_1()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.update_active_date_endpoint(
                                                    |d| d.month = Some(m),
                                                    cx,
                                                );
                                            }))
                                    }))
                            })),
                    )
                    // Day selector (only when a month is selected)
                    .when(cur_month.is_some(), |el| {
                        el.child(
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
                                        .child(popup_section_label(s.df_day))
                                        .child(
                                            date_cell_btn("df-day-any", s.df_any, cur_day.is_none())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.update_active_date_endpoint(
                                                        |d| d.day = None,
                                                        cx,
                                                    );
                                                })),
                                        ),
                                )
                                .children(day_rows.into_iter().enumerate().map(|(r_ix, row)| {
                                    let missing = 7usize.saturating_sub(row.len());
                                    div()
                                        .id(("df-day-row", r_ix))
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .children(row.into_iter().map(|d| {
                                            let active = cur_day == Some(d);
                                            date_cell_btn(("df-day", d as usize), d.to_string(), active)
                                                .flex_1()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.update_active_date_endpoint(
                                                        |p| p.day = Some(d),
                                                        cx,
                                                    );
                                                }))
                                        }))
                                        .children((0..missing).map(|_| div().flex_1()))
                                })),
                        )
                    })
                    // Quick presets
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .pt_0p5()
                            .child(
                                small_btn("df-preset-today", s.df_today)
                                    .flex_1()
                                    .flex()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let today = Local::now();
                                        this.update_active_date_endpoint(
                                            |p| {
                                                p.year = today.year();
                                                p.month = Some(today.month());
                                                p.day = Some(today.day());
                                            },
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                small_btn("df-preset-month", s.df_this_month)
                                    .flex_1()
                                    .flex()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let today = Local::now();
                                        this.update_active_date_endpoint(
                                            |p| {
                                                p.year = today.year();
                                                p.month = Some(today.month());
                                                p.day = None;
                                            },
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                small_btn("df-preset-year", s.df_this_year)
                                    .flex_1()
                                    .flex()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let today = Local::now();
                                        this.update_active_date_endpoint(
                                            |p| {
                                                p.year = today.year();
                                                p.month = None;
                                                p.day = None;
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    // Date field switcher
                    .child(div().h(px(1.0)).bg(rgb(theme::BORDER)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(popup_section_label(s.disp_date_field))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .children(fields.into_iter().enumerate().map(|(ix, field)| {
                                        let active = field == current_field;
                                        popup_seg_btn(("df-field", ix), field.label(lang), active)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.filter.date_field = field;
                                                this.persist_display_settings();
                                                this.available_years = this
                                                    .db
                                                    .list_image_years(field)
                                                    .unwrap_or_default();
                                                this.reload_images(cx);
                                            }))
                                    })),
                            ),
                    )
                    // Footer actions
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(small_btn("df-clear", s.clear).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.filter.date_filter = None;
                                    this.date_filter_open = false;
                                    this.reload_images(cx);
                                },
                            )))
                            .child(
                                div()
                                    .id("df-apply")
                                    .px_3()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(rgb(theme::ACCENT))
                                    .text_size(px(11.5))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                                    .child(s.df_apply)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.date_filter_open = false;
                                        this.apply_date_filter_draft(cx);
                                    })),
                            ),
                    ),
            )
    }
}

fn date_cell_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded_sm()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .whitespace_nowrap()
        .text_size(px(11.0))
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
        .hover(|s| {
            if active {
                s
            } else {
                s.bg(rgb(theme::BG_CHIP_HOVER))
                    .text_color(rgb(theme::TEXT_PRIMARY))
            }
        })
        .child(label.into())
}
