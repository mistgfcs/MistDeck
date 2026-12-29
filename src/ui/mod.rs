mod actions;
mod auto_import_dialog;
mod date_filter_popup;
mod dialogs;
mod drag;
mod folder_manager;
mod gallery;
mod icons;
mod image_cache;
mod import_actions;
mod inspector;
mod licenses_ui;
mod lightbox;
mod menus;
mod scrollbar;
mod sidebar;
mod tag_picker;
pub mod text_input;
mod theme;
mod toolbar;
mod update_ui;
mod widgets;

pub use drag::{DragFolder, DragImages, DragTag};

use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gpui::{
    App, Bounds, Context, CursorStyle, DisplayId, Entity, ExternalPaths, FocusHandle, Focusable,
    KeyBinding, ListAlignment, ListState, MouseButton, MouseMoveEvent, Pixels, Point, ScrollHandle,
    Subscription, Task, Window, WindowBounds, actions, div, point, prelude::*, px, rgb, size,
};

use crate::auto_import::default_camera_dest_dir;
use crate::db::{AppPaths, Database};
use crate::i18n::Language;
use crate::importer::{ImportPhase, ImportUpdate};
use crate::model::{
    CameraSyncSettings, DateField, DateFilter, DateFilterOp, DateGranularity, DiskFolderEntry,
    FilterState, Folder, ImageRecord, LibraryStats, ManageViewTab, PartialDate, SavedWindowMode,
    SortBy, Tag, TagGroup, TagGroupFilter, ViewMode, WatchFolder, WindowGeometry, parse_hex_rgb,
    rgb_to_hsv,
};
use image_cache::LruImageCache;
use scrollbar::ScrollbarDrag;
use text_input::{TextInput, TextInputEvent};

actions!(
    mist_deck,
    [
        ToggleLightbox,
        CloseOverlay,
        PrevImage,
        NextImage,
        SelectAllImages,
        DeleteSelected,
        Rate0,
        Rate1,
        Rate2,
        Rate3,
        Rate4,
        Rate5,
    ]
);

pub fn register_app_key_bindings(cx: &mut App) {
    let ctx = Some("MistDeck && !TextInput");
    cx.bind_keys([
        KeyBinding::new("space", ToggleLightbox, ctx),
        KeyBinding::new("escape", CloseOverlay, ctx),
        KeyBinding::new("left", PrevImage, ctx),
        KeyBinding::new("right", NextImage, ctx),
        KeyBinding::new("ctrl-a", SelectAllImages, ctx),
        KeyBinding::new("cmd-a", SelectAllImages, ctx),
        KeyBinding::new("delete", DeleteSelected, ctx),
        KeyBinding::new("0", Rate0, ctx),
        KeyBinding::new("1", Rate1, ctx),
        KeyBinding::new("2", Rate2, ctx),
        KeyBinding::new("3", Rate3, ctx),
        KeyBinding::new("4", Rate4, ctx),
        KeyBinding::new("5", Rate5, ctx),
    ]);
}

pub const MIN_TILE_SIZE: f32 = 100.0;
pub const MAX_TILE_SIZE: f32 = 340.0;

#[derive(Clone, Debug)]
pub enum GalleryRow {
    DateHeader {
        key: String,
        label: String,
        count: usize,
        collapsed: bool,
        image_ids: Vec<i64>,
    },
    ImageRow {
        indices: Vec<usize>,
    },
}

#[derive(Clone, Debug)]
pub struct MarqueeDrag {
    pub start_rel: Point<Pixels>,
    pub current: Point<Pixels>,
    pub additive: bool,
    pub base_selected: Vec<i64>,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct FolderImportDialog {
    pub folder_path: PathBuf,
    pub target_folder_id: Option<i64>,
    pub tag_names: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagPickerMode {
    Filter,
    Inspector,
}

#[derive(Clone, Debug)]
pub enum ManageDeleteKind {
    DiskFolders(Vec<String>),
    MissingImages(usize),
    Groups(Vec<i64>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutKey {
    data_rev: u64,
    collapsed_rev: u64,
    view_mode: ViewMode,
    date_field: DateField,
    date_granularity: DateGranularity,
    sort: SortBy,
    cols: usize,
    tile_size_px: i32,
    language: Language,
}


pub struct MistDeckApp {
    pub paths: AppPaths,
    pub db: Database,

    pub images: Vec<ImageRecord>,
    pub folders: Vec<Folder>,
    pub tags: Vec<Tag>,
    pub tag_groups: Vec<TagGroup>,
    pub extensions: Vec<String>,
    pub available_years: Vec<i32>,
    pub stats: LibraryStats,

    pub filter: FilterState,
    pub view_mode: ViewMode,
    pub date_granularity: DateGranularity,
    pub language: Language,
    pub collapsed_dates: HashSet<String>,
    pub collapsed_rev: u64,
    pub data_rev: u64,

    pub tile_size: f32,
    pub selected_ids: Vec<i64>,
    pub last_clicked_id: Option<i64>,
    pub synced_inspector_id: Option<i64>,

    pub lightbox_image_id: Option<i64>,
    pub lightbox_zoom: f32,
    pub lightbox_pan: (f32, f32),
    pub lightbox_dragging: bool,
    pub lightbox_drag_last_pos: Option<Point<Pixels>>,

    pub list_state: ListState,
    pub group_scroll_handle: ScrollHandle,
    pub gallery_scrollbar_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub group_scrollbar_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub scrollbar_drag: Option<ScrollbarDrag>,
    pub gallery_rows: Vec<GalleryRow>,
    pub last_layout_key: Option<LayoutKey>,

    pub import_status: Option<ImportUpdate>,
    pub status_message: Option<String>,
    pub creating_folder_parent: Option<Option<i64>>,
    pub show_inspector: bool,
    pub show_filter_bar: bool,
    pub menu_open: bool,
    pub display_menu_open: bool,
    pub inspector_group_picker_open: bool,
    pub color_picker_open: bool,
    pub date_filter_open: bool,
    pub date_filter_btn_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub date_filter_draft: DateFilter,
    pub date_filter_editing_end: bool,
    pub tag_picker_mode: Option<TagPickerMode>,
    pub tag_picker_btn_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub inspector_tag_btn_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub selected_tag_group_filter: TagGroupFilter,
    pub creating_tag_group: bool,
    pub assigning_tag_group_id: Option<i64>,
    pub confirm_delete_tag_id: Option<i64>,
    pub renaming_group_id: Option<i64>,
    pub folder_manager_open: bool,
    pub folder_manager_tab: ManageViewTab,
    pub disk_folders: Vec<DiskFolderEntry>,
    pub folder_manager_query: String,
    pub selected_disk_folders: Vec<String>,
    pub selected_manage_group_ids: Vec<i64>,
    pub manage_delete_confirm: Option<ManageDeleteKind>,
    pub auto_import_dialog_open: bool,
    pub camera_group_picker_open: bool,
    pub camera_group_btn_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub watch_folders: Vec<WatchFolder>,
    pub camera_sync: CameraSyncSettings,
    pub auto_import_wake_tx: Option<mpsc::Sender<()>>,
    pub update_available: Option<crate::updater::UpdateInfo>,
    pub update_checking: bool,
    pub update_dialog_open: bool,
    pub update_progress: Option<crate::updater::UpdateApplyProgress>,
    pub licenses_dialog_open: bool,
    pub licenses_direct_only: bool,
    pub selected_license_idx: usize,
    pub license_search_query: String,
    pub license_search_input: Entity<TextInput>,
    pub picker_hue: f32,
    pub picker_sat: f32,
    pub picker_val: f32,
    pub picker_sv_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub picker_hue_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub dragging_picker_sv: bool,
    pub dragging_picker_hue: bool,
    pub picker_hex_input: Entity<TextInput>,
    pub card_context_menu: Option<(i64, Point<Pixels>)>,
    pub confirm_delete_ids: Option<Vec<i64>>,
    pub group_context_menu: Option<(i64, Point<Pixels>)>,
    pub confirm_delete_group_id: Option<i64>,
    pub folder_import_dialog: Option<FolderImportDialog>,
    pub marquee_drag: Option<MarqueeDrag>,
    pub suppress_next_marquee: bool,
    pub pending_card_click: Option<(i64, bool)>,
    pub collapsed_groups: HashSet<i64>,
    pub sidebar_width: f32,
    pub resizing_sidebar: bool,
    pub tile_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub dragging_tile_slider: bool,

    pub focus_handle: FocusHandle,
    pub thumb_cache: Entity<LruImageCache>,
    pub lightbox_cache: Entity<LruImageCache>,
    pub search_input: Entity<TextInput>,
    pub folder_filter_input: Entity<TextInput>,
    pub folder_filter_query: String,
    pub tag_filter_input: Entity<TextInput>,
    pub tag_filter_query: String,
    pub new_folder_input: Entity<TextInput>,
    pub add_tag_input: Entity<TextInput>,
    pub add_tag_query: String,
    pub import_new_group_input: Entity<TextInput>,
    pub import_tag_input: Entity<TextInput>,
    pub import_tag_query: String,
    pub new_tag_group_input: Entity<TextInput>,
    pub rename_group_input: Entity<TextInput>,
    pub folder_manager_search_input: Entity<TextInput>,
    pub camera_group_search_input: Entity<TextInput>,
    pub camera_group_picker_query: String,
    pub title_input: Entity<TextInput>,
    pub url_input: Entity<TextInput>,
    pub note_input: Entity<TextInput>,
    pub pending_window_geometry: Option<WindowGeometry>,
    pub last_saved_window_geometry: Option<WindowGeometry>,
    pub window_bounds_save_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl MistDeckApp {
    pub fn new(paths: AppPaths, db: Database, cx: &mut Context<Self>) -> Self {
        let display = db.load_display_settings();
        let lang = display.language;
        let s = lang.s();
        let search_input = cx.new(|cx| TextInput::new(s.ph_search, cx));
        let folder_filter_input = cx.new(|cx| TextInput::new(s.ph_filter_groups, cx));
        let tag_filter_input = cx.new(|cx| TextInput::new(s.ph_filter_tags, cx));
        let picker_hex_input = cx.new(|cx| TextInput::new("#RRGGBB", cx));
        let new_folder_input = cx.new(|cx| TextInput::new(s.ph_new_group, cx));
        let add_tag_input = cx.new(|cx| TextInput::new(s.ph_add_tag, cx));
        let import_new_group_input = cx.new(|cx| TextInput::new(s.ph_import_new_group, cx));
        let import_tag_input = cx.new(|cx| TextInput::new(s.ph_import_tag, cx));
        let new_tag_group_input = cx.new(|cx| TextInput::new(s.ph_new_tag_group, cx));
        let rename_group_input = cx.new(|cx| TextInput::new(s.ph_rename_group, cx));
        let folder_manager_search_input = cx.new(|cx| TextInput::new(s.ph_filter_folders, cx));
        let license_search_input = cx.new(|cx| TextInput::new(s.ph_filter_licenses, cx));
        let camera_group_search_input = cx.new(|cx| TextInput::new(s.ph_filter_groups, cx));
        let title_input = cx.new(|cx| TextInput::new(s.ph_title, cx));
        let url_input = cx.new(|cx| TextInput::new("https://...", cx));
        let note_input = cx.new(|cx| TextInput::new(s.ph_note, cx));

        let mut subs = Vec::new();

        subs.push(cx.subscribe(&picker_hex_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Submit(text) => {
                    if let Some((r, g, b)) = parse_hex_rgb(text) {
                        let (h, s, v) = rgb_to_hsv(r, g, b);
                        this.picker_hue = h;
                        this.picker_sat = s;
                        this.picker_val = v;
                        this.filter.color_filter = Some((r, g, b));
                        this.reload_images(cx);
                    }
                }
                TextInputEvent::Escape => {
                    this.color_picker_open = false;
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            }
        }));

        subs.push(cx.subscribe(&folder_filter_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submit(text) => {
                    this.folder_filter_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.folder_filter_input.update(cx, |inp, cx| inp.clear(cx));
                }
            }
        }));

        subs.push(cx.subscribe(&tag_filter_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submit(text) => {
                    this.tag_filter_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.tag_filter_input.update(cx, |inp, cx| inp.clear(cx));
                }
            }
        }));

        subs.push(cx.subscribe(&search_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submit(text) => {
                    this.filter.search = text.clone();
                    this.reload_images(cx);
                }
                TextInputEvent::Escape => {
                    this.search_input.update(cx, |inp, cx| inp.clear(cx));
                }
            }
        }));

        subs.push(cx.subscribe(&new_folder_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Submit(name) => {
                    if let Some(parent_id) = this.creating_folder_parent {
                        this.create_folder(name, parent_id, cx);
                    }
                }
                TextInputEvent::Escape => {
                    this.creating_folder_parent = None;
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            }
        }));

        subs.push(cx.subscribe(&add_tag_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.add_tag_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Submit(name) => {
                    let trimmed = name.trim().to_string();
                    if !trimmed.is_empty() {
                        this.add_tag_to_selected(&trimmed, cx);
                        this.add_tag_query.clear();
                        this.add_tag_input.update(cx, |inp, cx| inp.set_text("", cx));
                    }
                }
                TextInputEvent::Escape => {
                    this.add_tag_query.clear();
                    if this.tag_picker_mode == Some(TagPickerMode::Inspector) {
                        this.tag_picker_mode = None;
                    }
                    this.add_tag_input.update(cx, |inp, cx| inp.set_text("", cx));
                    cx.notify();
                }
            }
        }));

        subs.push(cx.subscribe(&import_new_group_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    if !text.trim().is_empty()
                        && let Some(d) = this.folder_import_dialog.as_mut()
                    {
                        d.target_folder_id = None;
                    }
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.import_new_group_input
                        .update(cx, |inp, cx| inp.clear(cx));
                    cx.notify();
                }
                TextInputEvent::Submit(_) => {}
            }
        }));

        subs.push(cx.subscribe(&import_tag_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Changed(text) => {
                    this.import_tag_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Submit(name) => {
                    let trimmed = name.trim().to_string();
                    if !trimmed.is_empty()
                        && let Some(d) = this.folder_import_dialog.as_mut()
                        && !d.tag_names.iter().any(|t| t == &trimmed)
                    {
                        d.tag_names.push(trimmed);
                    }
                    this.import_tag_query.clear();
                    this.import_tag_input
                        .update(cx, |inp, cx| inp.set_text("", cx));
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.import_tag_query.clear();
                    this.import_tag_input
                        .update(cx, |inp, cx| inp.set_text("", cx));
                    cx.notify();
                }
            }
        }));

        subs.push(cx.subscribe(&new_tag_group_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Submit(name) => {
                    this.create_tag_group(name, cx);
                }
                TextInputEvent::Escape => {
                    this.creating_tag_group = false;
                    this.new_tag_group_input
                        .update(cx, |inp, cx| inp.set_text("", cx));
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            }
        }));

        subs.push(cx.subscribe(&rename_group_input, |this, _, event: &TextInputEvent, cx| {
            match event {
                TextInputEvent::Submit(_) => {
                    this.confirm_rename_group(cx);
                }
                TextInputEvent::Escape => {
                    this.renaming_group_id = None;
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            }
        }));

        subs.push(cx.subscribe(
            &folder_manager_search_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submit(text) => {
                    this.folder_manager_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.folder_manager_search_input
                        .update(cx, |inp, cx| inp.clear(cx));
                }
            },
        ));

        subs.push(cx.subscribe(
            &license_search_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submit(text) => {
                    this.license_search_query = text.clone();
                    this.selected_license_idx = 0;
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    if !this.license_search_query.is_empty() {
                        this.license_search_input
                            .update(cx, |inp, cx| inp.clear(cx));
                    } else {
                        this.licenses_dialog_open = false;
                        cx.notify();
                    }
                }
            },
        ));

        subs.push(cx.subscribe(
            &camera_group_search_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed(text) | TextInputEvent::Submit(text) => {
                    this.camera_group_picker_query = text.clone();
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    if !this.camera_group_picker_query.is_empty() {
                        this.camera_group_search_input
                            .update(cx, |inp, cx| inp.clear(cx));
                    } else {
                        this.camera_group_picker_open = false;
                        cx.notify();
                    }
                }
            },
        ));

        subs.push(cx.subscribe(&title_input, |this, _, event: &TextInputEvent, cx| {
            if let TextInputEvent::Submit(val) = event
                && let Some(id) = this.primary_selected_id()
            {
                if let Err(err) = this.db.update_title(id, val) {
                    let msg = this.language.fmt_err("タイトル保存エラー", "Failed to save title", &err);
                    this.set_status(msg, cx);
                } else {
                    this.set_status(this.language.s().st_title_saved, cx);
                    this.reload_images(cx);
                }
            }
        }));

        subs.push(cx.subscribe(&url_input, |this, _, event: &TextInputEvent, cx| {
            if let TextInputEvent::Submit(val) = event
                && let Some(id) = this.primary_selected_id()
            {
                if let Err(err) = this.db.update_source_url(id, val) {
                    let msg = this.language.fmt_err("URL保存エラー", "Failed to save URL", &err);
                    this.set_status(msg, cx);
                } else {
                    this.set_status(this.language.s().st_url_saved, cx);
                    this.reload_images(cx);
                }
            }
        }));

        subs.push(cx.subscribe(&note_input, |this, _, event: &TextInputEvent, cx| {
            if let TextInputEvent::Submit(val) = event
                && let Some(id) = this.primary_selected_id()
            {
                if let Err(err) = this.db.update_annotation(id, val) {
                    let msg = this.language.fmt_err("メモ保存エラー", "Failed to save note", &err);
                    this.set_status(msg, cx);
                } else {
                    this.set_status(this.language.s().st_note_saved, cx);
                    this.reload_images(cx);
                }
            }
        }));

        let initial_window_geometry = db.load_window_geometry();
        let collapsed_groups = db.load_collapsed_groups();
        let mut camera_sync = db.load_camera_sync_settings();
        if camera_sync.dest_dir.is_empty() {
            camera_sync.dest_dir = default_camera_dest_dir();
        }
        let initial_filter = FilterState {
            sort: display.sort,
            date_field: display.date_field,
            hide_subgroups: display.hide_subgroups,
            ..Default::default()
        };
        let thumb_cache = cx.new(|cx| LruImageCache::new(300, cx));
        let lightbox_cache = cx.new(|cx| LruImageCache::new(8, cx));
        let mut app = Self {
            paths,
            db,
            images: Vec::new(),
            folders: Vec::new(),
            tags: Vec::new(),
            tag_groups: Vec::new(),
            extensions: Vec::new(),
            available_years: Vec::new(),
            stats: LibraryStats::default(),
            filter: initial_filter,
            view_mode: display.view_mode,
            date_granularity: display.date_granularity,
            language: lang,
            collapsed_dates: HashSet::new(),
            collapsed_rev: 0,
            data_rev: 0,
            tile_size: display.tile_size,
            selected_ids: Vec::new(),
            last_clicked_id: None,
            synced_inspector_id: None,
            lightbox_image_id: None,
            lightbox_zoom: 1.0,
            lightbox_pan: (0.0, 0.0),
            lightbox_dragging: false,
            lightbox_drag_last_pos: None,
            list_state: ListState::new(0, ListAlignment::Top, px(400.0)),
            group_scroll_handle: ScrollHandle::new(),
            gallery_scrollbar_bounds: Rc::new(Cell::new(Bounds::default())),
            group_scrollbar_bounds: Rc::new(Cell::new(Bounds::default())),
            scrollbar_drag: None,
            gallery_rows: Vec::new(),
            last_layout_key: None,
            import_status: None,
            status_message: None,
            creating_folder_parent: None,
            show_inspector: display.show_inspector,
            show_filter_bar: false,
            menu_open: false,
            display_menu_open: false,
            inspector_group_picker_open: false,
            color_picker_open: false,
            date_filter_open: false,
            date_filter_btn_bounds: Rc::new(Cell::new(Bounds::default())),
            date_filter_draft: DateFilter {
                op: DateFilterOp::OnOrAfter,
                start: PartialDate {
                    year: chrono::Datelike::year(&chrono::Local::now()),
                    month: None,
                    day: None,
                },
                end: None,
            },
            date_filter_editing_end: false,
            tag_picker_mode: None,
            tag_picker_btn_bounds: Rc::new(Cell::new(Bounds::default())),
            inspector_tag_btn_bounds: Rc::new(Cell::new(Bounds::default())),
            selected_tag_group_filter: TagGroupFilter::All,
            creating_tag_group: false,
            assigning_tag_group_id: None,
            confirm_delete_tag_id: None,
            renaming_group_id: None,
            folder_manager_open: false,
            folder_manager_tab: ManageViewTab::DiskFolders,
            disk_folders: Vec::new(),
            folder_manager_query: String::new(),
            selected_disk_folders: Vec::new(),
            selected_manage_group_ids: Vec::new(),
            manage_delete_confirm: None,
            auto_import_dialog_open: false,
            camera_group_picker_open: false,
            camera_group_btn_bounds: Rc::new(Cell::new(Bounds::default())),
            watch_folders: Vec::new(),
            camera_sync,
            auto_import_wake_tx: None,
            update_available: None,
            update_checking: false,
            update_dialog_open: false,
            update_progress: None,
            licenses_dialog_open: false,
            licenses_direct_only: true,
            selected_license_idx: 0,
            license_search_query: String::new(),
            license_search_input,
            picker_hue: 210.0,
            picker_sat: 0.75,
            picker_val: 0.90,
            picker_sv_bounds: Rc::new(Cell::new(Bounds::default())),
            picker_hue_bounds: Rc::new(Cell::new(Bounds::default())),
            dragging_picker_sv: false,
            dragging_picker_hue: false,
            picker_hex_input,
            card_context_menu: None,
            confirm_delete_ids: None,
            group_context_menu: None,
            confirm_delete_group_id: None,
            folder_import_dialog: None,
            marquee_drag: None,
            suppress_next_marquee: false,
            pending_card_click: None,
            collapsed_groups,
            sidebar_width: display.sidebar_width,
            resizing_sidebar: false,
            tile_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            dragging_tile_slider: false,
            focus_handle: cx.focus_handle(),
            thumb_cache,
            lightbox_cache,
            search_input,
            folder_filter_input,
            folder_filter_query: String::new(),
            tag_filter_input,
            tag_filter_query: String::new(),
            new_folder_input,
            add_tag_input,
            add_tag_query: String::new(),
            import_new_group_input,
            import_tag_input,
            import_tag_query: String::new(),
            new_tag_group_input,
            rename_group_input,
            folder_manager_search_input,
            camera_group_search_input,
            camera_group_picker_query: String::new(),
            title_input,
            url_input,
            note_input,
            pending_window_geometry: None,
            last_saved_window_geometry: initial_window_geometry,
            window_bounds_save_task: None,
            _subscriptions: subs,
        };

        app.reload_all(cx);
        app.start_exif_backfill_if_needed(cx);
        app.start_raw_dims_backfill_if_needed(cx);
        app.start_link_verify_on_startup(cx);
        app.start_auto_import_monitor(cx);
        if !crate::updater::auto_update_disabled_by_env() {
            app.check_for_updates(true, cx);
        }
        app
    }

    fn render_status_bar(&self) -> impl IntoElement {
        let lang = self.language;
        let s = lang.s();
        let total = self.stats.total;
        let shown = self.images.len();
        let selected = self.selected_ids.len();
        let mode_label = match self.view_mode {
            ViewMode::DateGrouped => lang.fmt_status_view_date(
                self.date_granularity.label(lang),
                self.filter.date_field.label(lang),
            ),
            ViewMode::Grid => s.disp_grid.to_string(),
        };

        let right_text = if let Some(st) = &self.import_status {
            match st.phase {
                ImportPhase::Scanning => s.st_scanning.to_string(),
                ImportPhase::Thumbnails => lang.fmt_status_thumb_progress(
                    st.processed,
                    st.total,
                    st.imported,
                    st.errors,
                ),
                ImportPhase::Done => lang.fmt_status_import_done(st.imported, st.errors),
            }
        } else if let Some(msg) = &self.status_message {
            msg.clone()
        } else {
            String::new()
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(26.0))
            .px_3()
            .bg(rgb(theme::BG_TOOLBAR))
            .border_t_1()
            .border_color(rgb(theme::BORDER))
            .text_size(px(11.5))
            .text_color(rgb(theme::TEXT_SECONDARY))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(lang.fmt_status_counts(shown, total))
                    .when(selected > 0, |el| el.child(lang.fmt_status_selected(selected)))
                    .child(lang.fmt_status_view(&mode_label)),
            )
            .child(
                div()
                    .text_color(if self.import_status.is_some() {
                        rgb(theme::ACCENT)
                    } else {
                        rgb(theme::TEXT_MUTED)
                    })
                    .child(right_text),
            )
    }
}

impl Focusable for MistDeckApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MistDeckApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let resizing_sidebar = self.resizing_sidebar;
        let mut root = div()
            .id("app-root")
            .key_context("MistDeck")
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme::BG_APP))
            .text_color(rgb(theme::TEXT_PRIMARY))
            .text_size(px(13.0))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.resizing_sidebar {
                    let next_w = event.position.x.as_f32().clamp(160.0, 480.0);
                    if (next_w - this.sidebar_width).abs() >= 0.5 {
                        this.sidebar_width = next_w;
                        cx.notify();
                    }
                } else if this.dragging_tile_slider {
                    this.set_tile_size_from_x(event.position.x, cx);
                } else if this.dragging_picker_sv {
                    this.update_picker_sv_from_pos(event.position, cx);
                } else if this.dragging_picker_hue {
                    this.update_picker_hue_from_x(event.position.x, cx);
                } else if let Some(drag) = this.scrollbar_drag {
                    this.update_scrollbar_drag(drag, event.position.y, cx);
                } else if !cx.has_active_drag()
                    && this.marquee_drag.is_some()
                {
                    let vp = this.list_state.viewport_bounds();
                    if let Some(drag) = this.marquee_drag.as_mut() {
                        drag.current = event.position;
                        if !drag.active {
                            let dx = (event.position.x - (vp.origin.x + drag.start_rel.x)).abs();
                            let dy = (event.position.y - (vp.origin.y + drag.start_rel.y)).abs();
                            if dx > px(4.0) || dy > px(4.0) {
                                drag.active = true;
                            }
                        }
                    }
                    this.update_marquee_selection(cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.suppress_next_marquee = false;
                let save_display = this.resizing_sidebar || this.dragging_tile_slider;
                let mut changed = false;
                if this.resizing_sidebar
                    || this.dragging_tile_slider
                    || this.dragging_picker_sv
                    || this.dragging_picker_hue
                    || this.scrollbar_drag.is_some()
                {
                    this.resizing_sidebar = false;
                    this.dragging_tile_slider = false;
                    this.dragging_picker_sv = false;
                    this.dragging_picker_hue = false;
                    this.scrollbar_drag = None;
                    if save_display {
                        this.persist_display_settings();
                    }
                    changed = true;
                }
                if let Some(drag) = this.marquee_drag.take() {
                    if !drag.active && !drag.additive {
                        this.selected_ids.clear();
                        this.last_clicked_id = None;
                    }
                    this.sync_inspector_inputs_if_needed(cx);
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.suppress_next_marquee = false;
                let save_display = this.resizing_sidebar || this.dragging_tile_slider;
                let mut changed = false;
                if this.resizing_sidebar
                    || this.dragging_tile_slider
                    || this.dragging_picker_sv
                    || this.dragging_picker_hue
                    || this.scrollbar_drag.is_some()
                {
                    this.resizing_sidebar = false;
                    this.dragging_tile_slider = false;
                    this.dragging_picker_sv = false;
                    this.dragging_picker_hue = false;
                    this.scrollbar_drag = None;
                    if save_display {
                        this.persist_display_settings();
                    }
                    changed = true;
                }
                if let Some(drag) = this.marquee_drag.take() {
                    if !drag.active && !drag.additive {
                        this.selected_ids.clear();
                        this.last_clicked_id = None;
                    }
                    this.sync_inspector_inputs_if_needed(cx);
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }))
            .on_action(cx.listener(Self::on_toggle_lightbox))
            .on_action(cx.listener(Self::on_close_overlay))
            .on_action(cx.listener(Self::on_prev_image))
            .on_action(cx.listener(Self::on_next_image))
            .on_action(cx.listener(|this, _: &SelectAllImages, _, cx| {
                if this.lightbox_image_id.is_none() {
                    this.select_all_images(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteSelected, _, cx| {
                if !this.selected_ids.is_empty()
                    && this.lightbox_image_id.is_none()
                    && this.confirm_delete_ids.is_none()
                {
                    this.request_delete_selected(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Rate0, _, cx| this.set_selected_rating(0, cx)))
            .on_action(cx.listener(|this, _: &Rate1, _, cx| this.set_selected_rating(1, cx)))
            .on_action(cx.listener(|this, _: &Rate2, _, cx| this.set_selected_rating(2, cx)))
            .on_action(cx.listener(|this, _: &Rate3, _, cx| this.set_selected_rating(3, cx)))
            .on_action(cx.listener(|this, _: &Rate4, _, cx| this.set_selected_rating(4, cx)))
            .on_action(cx.listener(|this, _: &Rate5, _, cx| this.set_selected_rating(5, cx)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                this.start_import(paths.paths().to_vec(), cx);
            }))
            .child(self.render_toolbar(window, cx))
            .when(self.show_filter_bar, |el| el.child(self.render_filter_strip(cx)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .id("sidebar-resizer")
                            .w(px(5.0))
                            .h_full()
                            .flex_shrink_0()
                            .cursor(CursorStyle::ResizeLeftRight)
                            .flex()
                            .justify_center()
                            .bg(rgb(theme::BG_SIDEBAR))
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                this.resizing_sidebar = true;
                                cx.notify();
                                cx.stop_propagation();
                            }))
                            .child(
                                div()
                                    .w(px(if resizing_sidebar { 2.0 } else { 1.0 }))
                                    .h_full()
                                    .bg(if resizing_sidebar {
                                        rgb(theme::ACCENT)
                                    } else {
                                        rgb(theme::BORDER)
                                    }),
                            ),
                    )
                    .child(self.render_gallery(cx))
                    .when(self.show_inspector, |el| el.child(self.render_inspector(cx))),
            )
            .child(self.render_status_bar());

        if self.menu_open {
            root = root.child(self.render_app_menu(cx));
        }

        if self.display_menu_open {
            root = root.child(self.render_display_menu(cx));
        }

        if self.color_picker_open {
            root = root.child(self.render_color_picker_menu(cx));
        }

        if self.date_filter_open {
            root = root.child(self.render_date_filter_popup(window, cx));
        }

        if let Some(mode) = self.tag_picker_mode {
            root = root.child(self.render_tag_picker_menu(mode, window, cx));
        }

        if let Some(tid) = self.confirm_delete_tag_id {
            root = root.child(self.render_tag_delete_confirm_dialog(tid, cx));
        }

        if let Some((gid, pos)) = self.group_context_menu {
            root = root.child(self.render_group_context_menu(gid, pos, window, cx));
        }

        if let Some(gid) = self.confirm_delete_group_id {
            root = root.child(self.render_group_delete_confirm_dialog(gid, cx));
        }

        if let Some((img_id, pos)) = self.card_context_menu {
            root = root.child(self.render_card_context_menu(img_id, pos, window, cx));
        }

        if let Some(lightbox_id) = self.lightbox_image_id {
            root = root.child(self.render_lightbox(lightbox_id, window, cx));
        }

        if let Some(dialog) = self.folder_import_dialog.clone() {
            root = root.child(self.render_folder_import_dialog(&dialog, cx));
        }

        if self.folder_manager_open {
            root = root.child(self.render_folder_manager_dialog(cx));
        }

        if self.auto_import_dialog_open {
            root = root.child(self.render_auto_import_dialog(cx));
        }

        if self.auto_import_dialog_open && self.camera_group_picker_open {
            root = root.child(self.render_camera_group_picker_menu(window, cx));
        }

        if self.renaming_group_id.is_some() {
            root = root.child(self.render_group_rename_dialog(cx));
        }

        if let Some(kind) = self.manage_delete_confirm.clone() {
            root = root.child(self.render_manage_delete_confirm_dialog(&kind, cx));
        }

        if self.licenses_dialog_open {
            root = root.child(self.render_licenses_dialog(cx));
        }

        if self.update_dialog_open {
            root = root.child(self.render_update_dialog(cx));
        }

        if let Some(ids) = self.confirm_delete_ids.clone() {
            root = root.child(self.render_delete_confirm_dialog(&ids, cx));
        }

        root
    }
}

impl MistDeckApp {
    pub fn save_window_geometry_now(&mut self, geom: WindowGeometry) {
        self.pending_window_geometry = None;
        if self.last_saved_window_geometry.as_ref() == Some(&geom) {
            return;
        }
        if let Err(err) = self.db.save_window_geometry(&geom) {
            log::warn!("failed to save window geometry: {err:#}");
        } else {
            self.last_saved_window_geometry = Some(geom);
        }
    }

    pub fn flush_pending_window_geometry(&mut self) {
        if let Some(geom) = self.pending_window_geometry.take() {
            self.save_window_geometry_now(geom);
        }
    }

    pub fn install_window_bounds_observer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let obs_sub = cx.observe_window_bounds(window, |this, window, cx| {
            let Some(geom) = capture_window_geometry(window, cx) else {
                return;
            };
            this.pending_window_geometry = Some(geom);
            this.window_bounds_save_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let _ = this.update(cx, |app, _| app.flush_pending_window_geometry());
            }));
        });
        let quit_sub = cx.on_app_quit(|this, _| {
            this.flush_pending_window_geometry();
            async {}
        });
        self._subscriptions.push(obs_sub);
        self._subscriptions.push(quit_sub);

        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let geom = capture_window_geometry(window, cx);
            let _ = weak.update(cx, |app, _| {
                if let Some(g) = geom {
                    app.save_window_geometry_now(g);
                } else {
                    app.flush_pending_window_geometry();
                }
            });
            true
        });
    }
}

fn round_1(val: f32) -> f32 {
    (val * 10.0).round() / 10.0
}

fn capture_window_geometry(window: &Window, cx: &App) -> Option<WindowGeometry> {
    let (bounds, mode) = match window.window_bounds() {
        WindowBounds::Windowed(b) => (b, SavedWindowMode::Windowed),
        WindowBounds::Maximized(b) => (b, SavedWindowMode::Maximized),
        WindowBounds::Fullscreen(b) => (b, SavedWindowMode::Fullscreen),
    };
    let display_uuid = window
        .display(cx)
        .and_then(|d| d.uuid().ok())
        .map(|u| u.to_string());
    let geom = WindowGeometry {
        x: round_1(bounds.origin.x.as_f32()),
        y: round_1(bounds.origin.y.as_f32()),
        width: round_1(bounds.size.width.as_f32()),
        height: round_1(bounds.size.height.as_f32()),
        mode,
        display_uuid,
    };
    geom.is_valid().then_some(geom)
}

fn rect_intersects_display(rect: (f32, f32, f32, f32), disp: (f32, f32, f32, f32)) -> bool {
    const MIN_OVERLAP: f32 = 40.0;
    let (rx, ry, rw, rh) = rect;
    let (dx, dy, dw, dh) = disp;
    let overlap_x = (rx + rw).min(dx + dw) - rx.max(dx);
    let overlap_y = (ry + rh).min(dy + dh) - ry.max(dy);
    overlap_x >= MIN_OVERLAP && overlap_y >= MIN_OVERLAP
}

pub fn default_window_bounds(cx: &mut App) -> gpui::Bounds<Pixels> {
    gpui::Bounds::centered(None, size(px(1360.0), px(860.0)), cx)
}

pub fn resolve_initial_window_options(
    saved: Option<&WindowGeometry>,
    cx: &mut App,
) -> (WindowBounds, Option<DisplayId>) {
    let Some(g) = saved.filter(|g| g.is_valid()) else {
        return (WindowBounds::Windowed(default_window_bounds(cx)), None);
    };

    let saved_rect = (g.x, g.y, g.width, g.height);
    let displays = cx.displays();
    let matched_display = g
        .display_uuid
        .as_deref()
        .and_then(|uuid| {
            displays
                .iter()
                .find(|d| d.uuid().ok().as_ref().is_some_and(|u| u.to_string() == uuid))
        })
        .or_else(|| {
            displays.iter().find(|d| {
                let b = d.bounds();
                rect_intersects_display(
                    saved_rect,
                    (
                        b.origin.x.as_f32(),
                        b.origin.y.as_f32(),
                        b.size.width.as_f32(),
                        b.size.height.as_f32(),
                    ),
                )
            })
        });

    let (bounds, display_id) = if let Some(disp) = matched_display {
        let b = disp.bounds();
        let disp_rect = (
            b.origin.x.as_f32(),
            b.origin.y.as_f32(),
            b.size.width.as_f32(),
            b.size.height.as_f32(),
        );
        let disp_id = Some(disp.id());
        if rect_intersects_display(saved_rect, disp_rect) {
            (
                Bounds::new(point(px(g.x), px(g.y)), size(px(g.width), px(g.height))),
                disp_id,
            )
        } else {
            let w = g.width.min(disp_rect.2.max(320.0));
            let h = g.height.min(disp_rect.3.max(240.0));
            (Bounds::centered(disp_id, size(px(w), px(h)), cx), disp_id)
        }
    } else {
        let fallback_size = size(px(g.width), px(g.height));
        (Bounds::centered(None, fallback_size, cx), None)
    };

    let wb = match g.mode {
        SavedWindowMode::Windowed => WindowBounds::Windowed(bounds),
        SavedWindowMode::Maximized => WindowBounds::Maximized(bounds),
        SavedWindowMode::Fullscreen => WindowBounds::Fullscreen(bounds),
    };
    (wb, display_id)
}

#[cfg(test)]
mod tests {
    use super::rect_intersects_display;

    #[test]
    fn rect_intersects_display_checks_min_overlap() {
        let disp = (0.0, 0.0, 1920.0, 1080.0);
        assert!(rect_intersects_display((100.0, 100.0, 800.0, 600.0), disp));
        assert!(rect_intersects_display((1880.0, 1040.0, 800.0, 600.0), disp));
        assert!(!rect_intersects_display((1890.0, 100.0, 800.0, 600.0), disp));
        assert!(!rect_intersects_display((-900.0, 100.0, 800.0, 600.0), disp));
    }
}
