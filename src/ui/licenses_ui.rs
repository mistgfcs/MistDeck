use gpui::{Context, MouseButton, div, prelude::*, px, rgb, rgba};

use crate::licenses::{license_bundle, package_full_license_text};
use crate::updater::open_url_in_browser;

use super::widgets::{badge, small_btn, tab_btn};
use super::{MistDeckApp, theme};

impl MistDeckApp {
    pub(super) fn render_licenses_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let bundle = license_bundle();
        let direct_only = self.licenses_direct_only;
        let query = self.license_search_query.trim().to_ascii_lowercase();

        let direct_count = bundle
            .packages
            .iter()
            .filter(|p| p.is_self || p.is_direct)
            .count();
        let all_count = bundle.packages.len();

        let filtered: Vec<(usize, &_)> = bundle
            .packages
            .iter()
            .enumerate()
            .filter(|(_, p)| !direct_only || p.is_self || p.is_direct)
            .filter(|(_, p)| {
                query.is_empty()
                    || p.name.to_ascii_lowercase().contains(&query)
                    || p.license.to_ascii_lowercase().contains(&query)
            })
            .collect();

        let selected = filtered
            .iter()
            .find(|(idx, _)| *idx == self.selected_license_idx)
            .or_else(|| filtered.first())
            .copied();

        let selected_idx = selected.map(|(idx, _)| idx);

        div()
            .id("licenses-dialog-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.licenses_dialog_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("licenses-dialog-panel")
                    .w(px(860.0))
                    .h(px(580.0))
                    .p_4()
                    .rounded_lg()
                    .bg(rgb(theme::BG_CARD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(s.lic_title),
                            )
                            .child(
                                div()
                                    .id("btn-lic-close")
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .text_size(px(14.0))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgb(theme::BG_CHIP_HOVER))
                                            .text_color(rgb(theme::TEXT_PRIMARY))
                                    })
                                    .child("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.licenses_dialog_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Tabs + Search
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                tab_btn(
                                    "lic-tab-direct",
                                    lang.fmt_lic_tab_direct(direct_count),
                                    direct_only,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.licenses_direct_only = true;
                                    this.selected_license_idx = 0;
                                    cx.notify();
                                })),
                            )
                            .child(
                                tab_btn(
                                    "lic-tab-all",
                                    lang.fmt_lic_tab_all(all_count),
                                    !direct_only,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.licenses_direct_only = false;
                                    this.selected_license_idx = 0;
                                    cx.notify();
                                })),
                            )
                            .child(div().flex_1().child(self.license_search_input.clone())),
                    )
                    // 2-pane content
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_h_0()
                            .gap_3()
                            // Left: package list
                            .child(
                                div()
                                    .id("lic-pkg-list")
                                    .w(px(270.0))
                                    .h_full()
                                    .flex_shrink_0()
                                    .overflow_y_scroll()
                                    .p_1()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER_SUBTLE))
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .when(filtered.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .p_3()
                                                .text_size(px(12.0))
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .child(s.lic_no_match),
                                        )
                                    })
                                    .children(filtered.into_iter().map(|(idx, pkg)| {
                                        let active = selected_idx == Some(idx);
                                        let badge_label = if pkg.is_self {
                                            Some(s.lic_badge_app)
                                        } else if pkg.is_direct {
                                            Some(s.lic_badge_direct)
                                        } else {
                                            None
                                        };
                                        div()
                                            .id(("lic-pkg-row", idx))
                                            .w_full()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_sm()
                                            .cursor_pointer()
                                            .bg(if active {
                                                rgb(theme::BG_SELECTED)
                                            } else {
                                                rgb(theme::BG_INPUT)
                                            })
                                            .border_1()
                                            .border_color(if active {
                                                rgb(theme::BORDER_ACTIVE)
                                            } else {
                                                rgb(theme::BG_INPUT)
                                            })
                                            .hover(|s| {
                                                if active {
                                                    s
                                                } else {
                                                    s.bg(rgb(theme::BG_CARD_HOVER))
                                                }
                                            })
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .min_w_0()
                                                            .overflow_hidden()
                                                            .child(
                                                                div()
                                                                    .text_size(px(12.5))
                                                                    .font_weight(
                                                                        gpui::FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(rgb(
                                                                        theme::TEXT_PRIMARY,
                                                                    ))
                                                                    .whitespace_nowrap()
                                                                    .child(pkg.name.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(
                                                                        theme::TEXT_MUTED,
                                                                    ))
                                                                    .whitespace_nowrap()
                                                                    .child(pkg.version.clone()),
                                                            ),
                                                    )
                                                    .when_some(badge_label, |el, label| {
                                                        el.child(badge(
                                                            label,
                                                            if pkg.is_self {
                                                                theme::ACCENT
                                                            } else {
                                                                theme::TEXT_SECONDARY
                                                            },
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .child(pkg.license.clone()),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.selected_license_idx = idx;
                                                cx.notify();
                                            }))
                                    })),
                            )
                            // Right: detail & license text
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .gap_2p5()
                                    .when_some(selected, |el, (_, pkg)| {
                                        let full_text = package_full_license_text(bundle, pkg);
                                        let has_text = !full_text.is_empty();
                                        let repo_url = (pkg.repository.starts_with("https://")
                                            || pkg.repository.starts_with("http://"))
                                        .then(|| pkg.repository.clone());
                                        let copy_payload = if has_text {
                                            full_text.clone()
                                        } else {
                                            String::new()
                                        };
                                        let display_text = if has_text {
                                            full_text
                                        } else {
                                            s.lic_no_text_fallback.to_string()
                                        };

                                        el.child(
                                            div()
                                                .p_3()
                                                .rounded_md()
                                                .bg(rgb(theme::BG_INPUT))
                                                .border_1()
                                                .border_color(rgb(theme::BORDER_SUBTLE))
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_2()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_size(px(14.5))
                                                                        .font_weight(
                                                                            gpui::FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(rgb(
                                                                            theme::TEXT_PRIMARY,
                                                                        ))
                                                                        .child(format!(
                                                                            "{} {}",
                                                                            pkg.name, pkg.version
                                                                        )),
                                                                )
                                                                .child(badge(
                                                                    pkg.license.clone(),
                                                                    theme::ACCENT,
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .gap_1p5()
                                                                .when_some(repo_url, |el, url| {
                                                                    el.child(
                                                                        small_btn(
                                                                            "btn-lic-open-repo",
                                                                            s.lic_open_repo,
                                                                        )
                                                                        .on_click(cx.listener(
                                                                            move |_, _, _, _| {
                                                                                if let Err(err) =
                                                                                    open_url_in_browser(&url)
                                                                                {
                                                                                    log::warn!(
                                                                                        "failed to open repo URL: {err:#}"
                                                                                    );
                                                                                }
                                                                            },
                                                                        )),
                                                                    )
                                                                })
                                                                .when(has_text, |el| {
                                                                    el.child(
                                                                        small_btn(
                                                                            "btn-lic-copy",
                                                                            s.lic_copy,
                                                                        )
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                let label = this
                                                                                    .language
                                                                                    .s()
                                                                                    .lic_copy_label;
                                                                                this.copy_text_to_clipboard(
                                                                                    copy_payload.clone(),
                                                                                    label,
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        )),
                                                                    )
                                                                }),
                                                        ),
                                                )
                                                .when(!pkg.authors.is_empty(), |el| {
                                                    el.child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(rgb(theme::TEXT_MUTED))
                                                            .child(format!(
                                                                "{}: {}",
                                                                s.lic_authors, pkg.authors
                                                            )),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("lic-text-scroll")
                                                .flex_1()
                                                .min_h_0()
                                                .overflow_y_scroll()
                                                .p_3()
                                                .rounded_md()
                                                .bg(rgb(theme::BG_INPUT))
                                                .border_1()
                                                .border_color(rgb(theme::BORDER_SUBTLE))
                                                .text_size(px(11.5))
                                                .text_color(if has_text {
                                                    rgb(theme::TEXT_PRIMARY)
                                                } else {
                                                    rgb(theme::TEXT_MUTED)
                                                })
                                                .child(display_text),
                                        )
                                    }),
                            ),
                    ),
            )
    }
}
