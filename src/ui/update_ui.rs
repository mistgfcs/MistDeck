use std::sync::mpsc;
use std::time::Duration;

use gpui::{Context, MouseButton, div, prelude::*, px, rgb, rgba};

use crate::updater::{
    CURRENT_VERSION, InstallKind, UpdateApplyProgress, UpdateCheckResult, open_url_in_browser,
    spawn_update_apply_job, spawn_update_check_job,
};

use super::widgets::small_btn;
use super::{MistDeckApp, theme};

impl MistDeckApp {
    pub fn is_update_busy(&self) -> bool {
        matches!(
            self.update_progress,
            Some(
                UpdateApplyProgress::Downloading { .. }
                    | UpdateApplyProgress::Verifying
                    | UpdateApplyProgress::Applying
                    | UpdateApplyProgress::ReadyToRestart
            )
        )
    }

    pub fn check_for_updates(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.update_checking || self.is_update_busy() {
            return;
        }
        self.update_checking = true;
        if !silent {
            self.status_message = Some(self.language.s().upd_checking.to_string());
        }
        cx.notify();

        let rx = spawn_update_check_job();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                match rx.try_recv() {
                    Ok(result) => {
                        let _ = this.update(cx, |app, cx| {
                            app.update_checking = false;
                            match result {
                                UpdateCheckResult::UpToDate => {
                                    app.update_available = None;
                                    if !silent {
                                        let msg = app.language.fmt_upd_up_to_date(CURRENT_VERSION);
                                        app.status_message = Some(msg);
                                    }
                                }
                                UpdateCheckResult::Available(info) => {
                                    let msg = app.language.fmt_upd_available_status(&info.tag);
                                    app.update_available = Some(info);
                                    app.update_progress = None;
                                    app.status_message = Some(msg);
                                    if !silent {
                                        app.update_dialog_open = true;
                                    }
                                }
                                UpdateCheckResult::Error(err) => {
                                    log::warn!("update check failed: {err}");
                                    if !silent {
                                        let msg = app.language.fmt_upd_check_failed(&err);
                                        app.status_message = Some(msg);
                                    }
                                }
                            }
                            cx.notify();
                        });
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        let _ = this.update(cx, |app, cx| {
                            app.update_checking = false;
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    pub fn start_apply_update(&mut self, cx: &mut Context<Self>) {
        if self.is_update_busy() {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        if info.asset_url.is_none() || info.sha256_url.is_none() {
            return;
        }
        self.update_progress = Some(UpdateApplyProgress::Downloading {
            downloaded: 0,
            total: info.asset_size,
        });
        cx.notify();

        let rx = spawn_update_apply_job(info);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let mut latest = None;
                let mut disconnected = false;
                loop {
                    match rx.try_recv() {
                        Ok(prog) => latest = Some(prog),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }
                if let Some(prog) = latest {
                    let should_quit = matches!(prog, UpdateApplyProgress::ReadyToRestart);
                    let is_terminal = matches!(
                        prog,
                        UpdateApplyProgress::ReadyToRestart
                            | UpdateApplyProgress::InstallerLaunched
                            | UpdateApplyProgress::Error(_)
                    );
                    let ok = this.update(cx, |app, cx| {
                        if let UpdateApplyProgress::Error(ref err) = prog {
                            app.status_message = Some(app.language.fmt_upd_apply_failed(err));
                        } else if matches!(prog, UpdateApplyProgress::InstallerLaunched) {
                            app.status_message =
                                Some(app.language.s().upd_installer_launched.to_string());
                        } else if matches!(prog, UpdateApplyProgress::ReadyToRestart) {
                            app.status_message = Some(app.language.s().upd_restarting.to_string());
                        }
                        app.update_progress = Some(prog);
                        cx.notify();
                    });
                    if ok.is_err() {
                        break;
                    }
                    if should_quit {
                        cx.background_executor()
                            .timer(Duration::from_millis(200))
                            .await;
                        let _ = this.update(cx, |_, cx| {
                            cx.quit();
                        });
                        break;
                    }
                    if is_terminal {
                        break;
                    }
                }
                if disconnected {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn render_update_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let Some(info) = self.update_available.clone() else {
            return div().into_any_element();
        };

        let busy = self.is_update_busy();
        let can_auto_apply = info.asset_url.is_some()
            && info.sha256_url.is_some()
            && !matches!(info.install_kind, InstallKind::Unsupported);
        let progress = self.update_progress.clone();
        let notes = if info.notes.trim().is_empty() {
            s.upd_no_notes.to_string()
        } else {
            info.notes.trim().to_string()
        };
        let hint = match info.install_kind {
            InstallKind::WindowsInstaller => Some(s.upd_installer_hint),
            InstallKind::WindowsPortable | InstallKind::MacOs => Some(s.upd_portable_hint),
            InstallKind::Unsupported => None,
        };
        let release_url = info.release_url.clone();
        let is_done = matches!(
            progress,
            Some(UpdateApplyProgress::InstallerLaunched | UpdateApplyProgress::ReadyToRestart)
        );
        let show_update_btn = can_auto_apply && !is_done;

        let progress_ratio = match &progress {
            Some(UpdateApplyProgress::Downloading {
                downloaded,
                total: Some(total),
            }) if *total > 0 => Some((*downloaded as f32 / *total as f32).clamp(0.0, 1.0)),
            Some(
                UpdateApplyProgress::Verifying
                | UpdateApplyProgress::Applying
                | UpdateApplyProgress::ReadyToRestart
                | UpdateApplyProgress::InstallerLaunched,
            ) => Some(1.0),
            _ => None,
        };

        let progress_text = progress.as_ref().map(|p| match p {
            UpdateApplyProgress::Downloading { downloaded, total } => {
                lang.fmt_upd_downloading(*downloaded, *total)
            }
            UpdateApplyProgress::Verifying => s.upd_verifying.to_string(),
            UpdateApplyProgress::Applying => s.upd_applying.to_string(),
            UpdateApplyProgress::ReadyToRestart => s.upd_restarting.to_string(),
            UpdateApplyProgress::InstallerLaunched => s.upd_installer_launched.to_string(),
            UpdateApplyProgress::Error(err) => lang.fmt_upd_apply_failed(err),
        });
        let is_error = matches!(progress, Some(UpdateApplyProgress::Error(_)));

        div()
            .id("update-dialog-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if !busy {
                        this.update_dialog_open = false;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("update-dialog-panel")
                    .w(px(460.0))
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
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(s.upd_title),
                    )
                    // Version comparison row
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .p_2p5()
                            .rounded_md()
                            .bg(rgb(theme::BG_INPUT))
                            .border_1()
                            .border_color(rgb(theme::BORDER_SUBTLE))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .child(s.upd_current_version),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(rgb(theme::TEXT_SECONDARY))
                                            .child(format!("v{CURRENT_VERSION}")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child("→"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .child(s.upd_new_version),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::ACCENT))
                                            .child(info.tag.clone()),
                                    ),
                            ),
                    )
                    .when(can_auto_apply, |el| {
                        el.when_some(hint, |el, h| {
                            el.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(h),
                            )
                        })
                    })
                    .when(!can_auto_apply, |el| {
                        el.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgb(theme::DANGER))
                                .child(s.upd_no_asset),
                        )
                    })
                    // Release notes
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .child(s.upd_release_notes),
                            )
                            .child(
                                div()
                                    .id("update-notes-scroll")
                                    .w_full()
                                    .max_h(px(180.0))
                                    .overflow_y_scroll()
                                    .p_2p5()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER_SUBTLE))
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(notes),
                            ),
                    )
                    // Progress / status banner
                    .when_some(progress_text, |el, text| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .p_2()
                                .rounded_md()
                                .bg(if is_error {
                                    rgb(theme::DANGER_BG)
                                } else {
                                    rgb(theme::BG_INPUT)
                                })
                                .border_1()
                                .border_color(if is_error {
                                    rgb(theme::DANGER)
                                } else {
                                    rgb(theme::BORDER_SUBTLE)
                                })
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(if is_error {
                                            rgb(theme::DANGER)
                                        } else {
                                            rgb(theme::TEXT_PRIMARY)
                                        })
                                        .child(text),
                                )
                                .when_some(progress_ratio, |el, ratio| {
                                    el.when(!is_error, |el| {
                                        el.child(
                                            div()
                                                .w_full()
                                                .h(px(6.0))
                                                .rounded_full()
                                                .bg(rgb(theme::BORDER))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(px(408.0 * ratio))
                                                        .rounded_full()
                                                        .bg(rgb(theme::ACCENT)),
                                                ),
                                        )
                                    })
                                }),
                        )
                    })
                    // Buttons
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .pt_1()
                            .child(small_btn("btn-update-open-release", s.upd_open_release).on_click(
                                cx.listener(move |_, _, _, _| {
                                    if let Err(err) = open_url_in_browser(&release_url) {
                                        log::warn!("failed to open release URL: {err:#}");
                                    }
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("btn-update-later")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .bg(rgb(theme::BG_CHIP))
                                            .border_1()
                                            .border_color(rgb(theme::BORDER))
                                            .text_size(px(12.0))
                                            .text_color(if busy {
                                                rgb(theme::TEXT_MUTED)
                                            } else {
                                                rgb(theme::TEXT_PRIMARY)
                                            })
                                            .when(!busy, |el| {
                                                el.cursor_pointer()
                                                    .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                            })
                                            .child(s.upd_later)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !busy {
                                                    this.update_dialog_open = false;
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                    .when(show_update_btn, |el| {
                                        el.child(
                                            div()
                                                .id("btn-update-now")
                                                .px_3()
                                                .py_1p5()
                                                .rounded_md()
                                                .bg(if busy {
                                                    rgb(theme::BG_CHIP)
                                                } else {
                                                    rgb(theme::ACCENT)
                                                })
                                                .text_size(px(12.0))
                                                .text_color(if busy {
                                                    rgb(theme::TEXT_MUTED)
                                                } else {
                                                    rgb(0xFFFFFF)
                                                })
                                                .when(!busy, |el| {
                                                    el.cursor_pointer()
                                                        .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                                                })
                                                .child(s.upd_now)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if !busy {
                                                        this.start_apply_update(cx);
                                                    }
                                                })),
                                        )
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }
}
