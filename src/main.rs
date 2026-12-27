#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auto_import;
mod db;
mod i18n;
mod importer;
mod licenses;
mod model;
mod ui;
mod updater;

use gpui::{App, Focusable, QuitMode, TitlebarOptions, WindowOptions, prelude::*};
use gpui_platform::application;

use db::{AppPaths, Database};
use ui::{MistDeckApp, register_app_key_bindings, resolve_initial_window_options, text_input};

fn main() {
    env_logger::init();
    updater::cleanup_old_binary_on_startup();

    let paths = AppPaths::resolve().expect("failed to resolve Mist Deck data directories");
    let db = Database::open(&paths.db_path).expect("failed to open Mist Deck SQLite database");
    let saved_window = db.load_window_geometry();

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            text_input::register_key_bindings(cx);
            register_app_key_bindings(cx);

            let (window_bounds, display_id) =
                resolve_initial_window_options(saved_window.as_ref(), cx);
            let paths = paths.clone();
            let options = WindowOptions {
                window_bounds: Some(window_bounds),
                display_id,
                titlebar: Some(TitlebarOptions {
                    title: Some("Mist Deck".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            };

            cx.open_window(options, move |window, cx| {
                cx.new(|cx| {
                    let mut app = MistDeckApp::new(paths, db, cx);
                    app.install_window_bounds_observer(window, cx);
                    window.focus(&app.focus_handle(cx), cx);
                    app
                })
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
