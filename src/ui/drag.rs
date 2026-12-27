use gpui::{Context, Pixels, Point, Window, div, prelude::*, px, rgb};

use crate::i18n::Language;

use super::theme;

#[derive(Clone)]
pub struct DragImages {
    pub ids: Vec<i64>,
    pub lang: Language,
    pub position: Point<Pixels>,
}

impl DragImages {
    pub fn new(ids: Vec<i64>, lang: Language) -> Self {
        Self {
            ids,
            lang,
            position: Point::default(),
        }
    }

    pub fn with_position(mut self, position: Point<Pixels>) -> Self {
        self.position = position;
        self
    }
}

impl Render for DragImages {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.ids.len();
        div()
            .pl(self.position.x + px(12.0))
            .pt(self.position.y + px(8.0))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(theme::ACCENT))
                    .text_color(rgb(0xFFFFFF))
                    .text_size(px(12.0))
                    .shadow_md()
                    .child(self.lang.fmt_move_images(count)),
            )
    }
}

#[derive(Clone)]
pub struct DragFolder {
    pub id: i64,
    pub name: String,
    pub lang: Language,
    pub position: Point<Pixels>,
}

impl DragFolder {
    pub fn new(id: i64, name: String, lang: Language) -> Self {
        Self {
            id,
            name,
            lang,
            position: Point::default(),
        }
    }

    pub fn with_position(mut self, position: Point<Pixels>) -> Self {
        self.position = position;
        self
    }
}

impl Render for DragFolder {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.position.x + px(12.0))
            .pt(self.position.y + px(8.0))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(theme::BG_SELECTED))
                    .border_1()
                    .border_color(rgb(theme::BORDER_ACTIVE))
                    .text_color(rgb(theme::TEXT_PRIMARY))
                    .text_size(px(12.0))
                    .shadow_md()
                    .child(self.lang.fmt_drag_group(&self.name)),
            )
    }
}

#[derive(Clone)]
pub struct DragTag {
    pub id: i64,
    pub name: String,
    pub position: Point<Pixels>,
}

impl DragTag {
    pub fn new(id: i64, name: String) -> Self {
        Self {
            id,
            name,
            position: Point::default(),
        }
    }

    pub fn with_position(mut self, position: Point<Pixels>) -> Self {
        self.position = position;
        self
    }
}

impl Render for DragTag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.position.x + px(12.0))
            .pt(self.position.y + px(8.0))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(theme::ACCENT))
                    .text_color(rgb(0xFFFFFF))
                    .text_size(px(12.0))
                    .shadow_md()
                    .child(format!("# {}", self.name)),
            )
    }
}
