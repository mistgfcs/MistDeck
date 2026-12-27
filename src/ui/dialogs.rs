use gpui::{Context, MouseButton, div, prelude::*, px, rgb, rgba};

use crate::model::Tag;

use super::widgets::{flatten_folders_tree, small_btn};
use super::{FolderImportDialog, ManageDeleteKind, MistDeckApp, theme};

impl MistDeckApp {
    pub(super) fn render_delete_confirm_dialog(
        &self,
        ids: &[i64],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let count = ids.len();
        let message = lang.fmt_delete_images_confirm(count);

        div()
            .id("delete-confirm-backdrop")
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
                    this.confirm_delete_ids = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("delete-confirm-panel")
                    .w(px(360.0))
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
                            .text_size(px(14.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(s.dlg_del_title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(message),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(s.dlg_del_note),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .id("btn-delete-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_CHIP))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                    .child(s.cancel)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete_ids = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-delete-confirm")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::DANGER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .child(s.delete)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete_from_library(cx);
                                    })),
                            ),
                    ),
            )
    }

    pub(super) fn render_group_delete_confirm_dialog(
        &self,
        group_id: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let name = self
            .folders
            .iter()
            .find(|f| f.id == group_id)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| s.group_fallback.to_string());
        let has_children = self.folders.iter().any(|f| f.parent_id == Some(group_id));
        let note = if has_children {
            s.dlg_del_group_note_children
        } else {
            s.dlg_del_group_note
        };

        div()
            .id("group-delete-confirm-backdrop")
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
                    this.confirm_delete_group_id = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("group-delete-confirm-panel")
                    .w(px(360.0))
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
                            .text_size(px(14.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(s.dlg_del_group_title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(lang.fmt_delete_group_confirm(&name)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(note),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .id("btn-group-delete-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_CHIP))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                    .child(s.cancel)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete_group_id = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-group-delete-confirm")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::DANGER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .child(s.delete)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete_group(cx);
                                    })),
                            ),
                    ),
            )
    }

    pub(super) fn render_folder_import_dialog(
        &self,
        dialog: &FolderImportDialog,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.language.s();
        let folder_display = dialog.folder_path.to_string_lossy().to_string();
        let dir_name = dialog
            .folder_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let selected_gid = dialog.target_folder_id;
        let selected_tags = dialog.tag_names.clone();
        let mut flat_folders = Vec::new();
        flatten_folders_tree(&self.folders, None, 0, &mut flat_folders);
        let tag_q = self.import_tag_query.trim().to_lowercase();
        let existing_tags: Vec<Tag> = self
            .tags
            .iter()
            .filter(|t| !selected_tags.iter().any(|s| s == &t.name))
            .filter(|t| tag_q.is_empty() || t.name.to_lowercase().contains(&tag_q))
            .cloned()
            .collect();

        div()
            .id("folder-import-backdrop")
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
                    this.folder_import_dialog = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("folder-import-panel")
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
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(s.dlg_import_folder_title),
                            )
                            .child(
                                div()
                                    .p_1p5()
                                    .rounded_sm()
                                    .bg(rgb(theme::BG_INPUT))
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(folder_display),
                            ),
                    )
                    // Group selection / creation
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .child(s.insp_groups),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .child(div().flex_1().child(self.import_new_group_input.clone()))
                                    .when(!dir_name.is_empty(), |el| {
                                        let name_for_btn = dir_name.clone();
                                        el.child(
                                            div()
                                                .id("btn-import-use-dirname")
                                                .flex_shrink_0()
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
                                                .child(s.dlg_import_use_dirname)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let n = name_for_btn.clone();
                                                    this.import_new_group_input
                                                        .update(cx, |inp, cx| inp.set_text(n, cx));
                                                    if let Some(d) =
                                                        this.folder_import_dialog.as_mut()
                                                    {
                                                        d.target_folder_id = None;
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id("import-group-list")
                                    .w_full()
                                    .max_h(px(140.0))
                                    .overflow_y_scroll()
                                    .p_1()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child({
                                        let active = selected_gid.is_none();
                                        div()
                                            .id("import-group-none")
                                            .w_full()
                                            .px_2()
                                            .py_1()
                                            .rounded_sm()
                                            .text_size(px(12.0))
                                            .cursor_pointer()
                                            .bg(if active {
                                                rgb(theme::BG_SELECTED)
                                            } else {
                                                rgb(theme::BG_INPUT)
                                            })
                                            .text_color(if active {
                                                rgb(theme::TEXT_PRIMARY)
                                            } else {
                                                rgb(theme::TEXT_SECONDARY)
                                            })
                                            .hover(|s| s.bg(rgb(theme::BG_SELECTED)))
                                            .child(s.none)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(d) = this.folder_import_dialog.as_mut()
                                                {
                                                    d.target_folder_id = None;
                                                }
                                                this.import_new_group_input
                                                    .update(cx, |inp, cx| inp.set_text("", cx));
                                                cx.notify();
                                            }))
                                    })
                                    .children(flat_folders.into_iter().map(|(f, depth)| {
                                        let fid = f.id;
                                        let active = selected_gid == Some(fid);
                                        let indent = px((depth as f32) * 12.0 + 8.0);
                                        div()
                                            .id(("import-group-opt", fid as usize))
                                            .w_full()
                                            .pl(indent)
                                            .pr_2()
                                            .py_1()
                                            .rounded_sm()
                                            .text_size(px(12.0))
                                            .cursor_pointer()
                                            .bg(if active {
                                                rgb(theme::BG_SELECTED)
                                            } else {
                                                rgb(theme::BG_INPUT)
                                            })
                                            .text_color(if active {
                                                rgb(theme::TEXT_PRIMARY)
                                            } else {
                                                rgb(theme::TEXT_SECONDARY)
                                            })
                                            .hover(|s| s.bg(rgb(theme::BG_SELECTED)))
                                            .child(f.name)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(d) = this.folder_import_dialog.as_mut()
                                                {
                                                    d.target_folder_id = Some(fid);
                                                }
                                                this.import_new_group_input
                                                    .update(cx, |inp, cx| inp.set_text("", cx));
                                                cx.notify();
                                            }))
                                    })),
                            ),
                    )
                    // Tag selection / creation
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .child(s.insp_tags),
                            )
                            .when(!selected_tags.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap_1()
                                        .children(selected_tags.into_iter().enumerate().map(
                                            |(ix, name)| {
                                                let name_rm = name.clone();
                                                div()
                                                    .id(("import-tag-rm", ix))
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .bg(rgb(theme::BG_SELECTED))
                                                    .border_1()
                                                    .border_color(rgb(theme::BORDER_ACTIVE))
                                                    .text_size(px(11.5))
                                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(theme::DANGER_BG)))
                                                    .child(format!("# {name} ×"))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(d) =
                                                            this.folder_import_dialog.as_mut()
                                                        {
                                                            d.tag_names.retain(|t| t != &name_rm);
                                                        }
                                                        cx.notify();
                                                    }))
                                            },
                                        )),
                                )
                            })
                            .child(self.import_tag_input.clone())
                            .when(!existing_tags.is_empty(), |el| {
                                el.child(
                                    div()
                                        .id("import-tag-list")
                                        .w_full()
                                        .max_h(px(110.0))
                                        .overflow_y_scroll()
                                        .p_1()
                                        .rounded_md()
                                        .bg(rgb(theme::BG_INPUT))
                                        .border_1()
                                        .border_color(rgb(theme::BORDER))
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .children(existing_tags.into_iter().map(|t| {
                                            let tid = t.id;
                                            let name = t.name.clone();
                                            let count = t.image_count;
                                            div()
                                                .id(("import-tag-opt", tid as usize))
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
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(d) =
                                                        this.folder_import_dialog.as_mut()
                                                        && !d.tag_names.iter().any(|x| x == &name)
                                                    {
                                                        d.tag_names.push(name.clone());
                                                    }
                                                    this.import_tag_query.clear();
                                                    this.import_tag_input.update(cx, |inp, cx| {
                                                        inp.set_text("", cx)
                                                    });
                                                    cx.notify();
                                                }))
                                        })),
                                )
                            }),
                    )
                    // Buttons
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .id("btn-import-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_CHIP))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                    .child(s.cancel)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.folder_import_dialog = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-import-confirm")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::ACCENT))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                                    .child(s.dlg_import_start)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_folder_import(cx);
                                    })),
                            ),
                    ),
            )
    }

    pub(super) fn render_tag_delete_confirm_dialog(
        &self,
        tag_id: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let (name, count) = self
            .tags
            .iter()
            .find(|t| t.id == tag_id)
            .map(|t| (t.name.clone(), t.image_count))
            .unwrap_or_else(|| (s.tag_fallback.to_string(), 0));

        div()
            .id("tag-delete-confirm-backdrop")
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
                    this.confirm_delete_tag_id = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("tag-delete-confirm-panel")
                    .w(px(360.0))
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
                            .text_size(px(14.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(s.dlg_del_tag_title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(lang.fmt_delete_tag_confirm(&name, count)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(s.dlg_del_tag_note),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .id("btn-tag-delete-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::BG_CHIP))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::BG_CHIP_HOVER)))
                                    .child(s.cancel)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete_tag_id = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-tag-delete-confirm")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(theme::DANGER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .child(s.delete)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete_tag(cx);
                                    })),
                            ),
                    ),
            )
    }

    pub fn render_group_rename_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.language.s();
        div()
            .id("group-rename-backdrop")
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
                    this.renaming_group_id = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("group-rename-panel")
                    .w(px(360.0))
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
                            .text_size(px(14.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(s.dlg_rename_group_title),
                    )
                    .child(self.rename_group_input.clone())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(
                                small_btn("btn-rename-cancel", s.cancel).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.renaming_group_id = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                div()
                                    .id("btn-rename-confirm")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(theme::ACCENT))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
                                    .child(s.change)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_rename_group(cx);
                                    })),
                            ),
                    ),
            )
    }

    pub fn render_manage_delete_confirm_dialog(
        &self,
        kind: &ManageDeleteKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let (title, body, note) = match kind {
            ManageDeleteKind::DiskFolders(paths) => (
                s.dlg_mgr_del_folders_title,
                lang.fmt_delete_disk_folders_confirm(paths.len()),
                s.dlg_mgr_del_folders_note,
            ),
            ManageDeleteKind::MissingImages(count) => (
                s.dlg_mgr_del_missing_title,
                lang.fmt_delete_missing_confirm(*count),
                s.dlg_mgr_del_missing_note,
            ),
            ManageDeleteKind::Groups(ids) => (
                s.dlg_mgr_del_groups_title,
                lang.fmt_delete_groups_batch_confirm(ids.len()),
                s.dlg_mgr_del_groups_note,
            ),
        };

        div()
            .id("manage-del-backdrop")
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
                    this.manage_delete_confirm = None;
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("manage-del-panel")
                    .w(px(380.0))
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
                            .text_size(px(14.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme::TEXT_PRIMARY))
                                    .child(body),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(note),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(
                                small_btn("btn-mgr-del-cancel", s.cancel).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.manage_delete_confirm = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                div()
                                    .id("btn-mgr-del-confirm")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(theme::DANGER))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .child(s.delete)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_manage_delete(cx);
                                    })),
                            ),
                    ),
            )
    }
}
