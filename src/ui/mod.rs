use std::env;
use std::path::PathBuf;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Key, Order, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, TextEdit, Vec2, ViewportCommand,
};

use crate::tray::{TrayCommand, TrayHandle};
use crate::{resolve_todo_file, save_last_opened_file, AppConfig, Task, TodoDocument};

// Windows 3.11 / The Net (1995) faithful color palette
const COLOR_BLACK: Color32 = Color32::from_rgb(0, 0, 0);
const COLOR_WHITE: Color32 = Color32::from_rgb(255, 255, 255);
const COLOR_WIN_GRAY: Color32 = Color32::from_rgb(192, 192, 192); // #C0C0C0
const COLOR_WIN_DARK_GRAY: Color32 = Color32::from_rgb(128, 128, 128); // #808080
const COLOR_WIN_TRACK: Color32 = Color32::from_rgb(212, 212, 212);
const COLOR_TITLE_BAR: Color32 = Color32::from_rgb(128, 128, 128); // #808080 classic Win 3.11 gray title bar
const COLOR_ROYAL_BLUE: Color32 = Color32::from_rgb(0, 34, 204); // #0022CC vibrant royal blue
const COLOR_BLUE_SHADOW: Color32 = Color32::from_rgb(0, 14, 96);
const COLOR_TEXT_LIGHT: Color32 = Color32::from_rgb(224, 224, 224); // #E0E0E0
const COLOR_CHECK_RED: Color32 = Color32::from_rgb(188, 42, 42); // #BC2A2A / #B22222 solid red
const COLOR_CHECK_BORDER_OUTER: Color32 = Color32::from_rgb(192, 192, 192);
const COLOR_CHECK_BORDER_LIGHT: Color32 = Color32::from_rgb(228, 228, 228);
const COLOR_CHECK_BORDER_DARK: Color32 = Color32::from_rgb(112, 112, 112);
const COLOR_MENU_HIGHLIGHT_BG: Color32 = Color32::from_rgb(0, 34, 204);

// Retro EGA/VGA badge palette for Full GTD Matrix
const COLOR_BADGE_PRIO_A_BG: Color32 = Color32::from_rgb(180, 24, 24);
const COLOR_BADGE_PRIO_A_FG: Color32 = Color32::from_rgb(255, 255, 120);
const COLOR_BADGE_PRIO_B_BG: Color32 = Color32::from_rgb(184, 112, 0);
const COLOR_BADGE_PRIO_C_BG: Color32 = Color32::from_rgb(24, 128, 48);
const COLOR_BADGE_PRIO_OTHER_BG: Color32 = Color32::from_rgb(80, 80, 144);
const COLOR_BADGE_PROJ_BG: Color32 = Color32::from_rgb(0, 128, 128);
const COLOR_BADGE_CTX_BG: Color32 = Color32::from_rgb(128, 0, 128);
const COLOR_BADGE_META_BG: Color32 = Color32::from_rgb(64, 64, 64);
const COLOR_BADGE_META_FG: Color32 = Color32::from_rgb(255, 255, 160);

const FRAME_BORDER: f32 = 4.0;
const TITLE_BAR_HEIGHT: f32 = 26.0;
const MENU_BAR_HEIGHT: f32 = 24.0;
const SCROLLBAR_WIDTH: f32 = 19.0;
const GTD_TOOLBAR_HEIGHT: f32 = 30.0;
const GTD_SIDEBAR_WIDTH: f32 = 160.0;
const STATUS_BAR_HEIGHT: f32 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpenMenu {
    None,
    System,
    File,
    Options,
    Window,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RetroFont {
    SystemBold,
    MonoBold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Cinematic,
    FullGtdMatrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GtdTab {
    All,
    Projects,
    Contexts,
    Priorities,
}

pub struct NetTodoApp {
    doc: Option<TodoDocument>,
    status_message: Option<String>,
    open_menu: OpenMenu,
    show_about: bool,
    show_new_task: bool,
    new_task_input: String,
    focus_new_task_input: bool,
    retro_font: RetroFont,
    view_mode: ViewMode,
    gtd_tab: GtdTab,
    selected_project: Option<String>,
    selected_context: Option<String>,
    selected_priority: Option<char>,
    search_query: String,
    focus_search_input: bool,
    scroll_offset: f32,
    is_maximized: bool,
    window_visible: bool,
    config: AppConfig,
    tray: TrayHandle,
    exe_dir: Option<PathBuf>,
}

impl NetTodoApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_path: Option<PathBuf>,
        initial_view: ViewMode,
        start_hidden: bool,
        config: AppConfig,
    ) -> Self {
        install_retro_fonts(&cc.egui_ctx);
        configure_retro_style(&cc.egui_ctx);

        let tray = TrayHandle::spawn(cc.egui_ctx.clone());
        let window_visible = !start_hidden || !tray.is_active();
        if !window_visible {
            cc.egui_ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        let exe_dir = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));

        let resolved_path = initial_path
            .or_else(|| resolve_todo_file().map(|src| src.path().to_path_buf()))
            .or_else(|| {
                let cwd_todo = PathBuf::from("todo.txt");
                if cwd_todo.is_file() {
                    Some(cwd_todo)
                } else {
                    None
                }
            });

        let (doc, status_message) = match resolved_path {
            Some(path) => match TodoDocument::load(&path) {
                Ok(d) => (Some(d), None),
                Err(err) => (
                    None,
                    Some(format!("Error opening {}: {}", path.display(), err)),
                ),
            },
            None => (None, None),
        };

        Self {
            doc,
            status_message,
            open_menu: OpenMenu::None,
            show_about: false,
            show_new_task: false,
            new_task_input: String::new(),
            focus_new_task_input: false,
            retro_font: RetroFont::SystemBold,
            view_mode: initial_view,
            gtd_tab: GtdTab::All,
            selected_project: None,
            selected_context: None,
            selected_priority: None,
            search_query: String::new(),
            focus_search_input: false,
            scroll_offset: 0.0,
            is_maximized: false,
            window_visible,
            config,
            tray,
            exe_dir,
        }
    }

    fn save_config(&self) {
        if let Some(ref exe_dir) = self.exe_dir {
            let _ = self.config.save(&AppConfig::path_in_dir(exe_dir));
        }
    }

    fn set_window_visible(&mut self, ctx: &egui::Context, visible: bool) {
        self.window_visible = visible;
        ctx.send_viewport_cmd(ViewportCommand::Visible(visible));
        if visible {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn hide_or_minimize(&mut self, ctx: &egui::Context) {
        if self.config.minimize_to_tray && self.tray.is_active() {
            self.set_window_visible(ctx, false);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn process_tray_commands(&mut self, ctx: &egui::Context) {
        for cmd in self.tray.poll_commands() {
            match cmd {
                TrayCommand::ToggleVisible => {
                    let next = !self.window_visible;
                    self.set_window_visible(ctx, next);
                }
                TrayCommand::Show => {
                    self.set_window_visible(ctx, true);
                }
                TrayCommand::Hide => {
                    self.set_window_visible(ctx, false);
                }
                TrayCommand::ShowCinematic => {
                    self.switch_view(ctx, ViewMode::Cinematic);
                    self.set_window_visible(ctx, true);
                }
                TrayCommand::ShowGtdMatrix => {
                    self.switch_view(ctx, ViewMode::FullGtdMatrix);
                    self.set_window_visible(ctx, true);
                }
                TrayCommand::NewTask => {
                    self.set_window_visible(ctx, true);
                    self.open_new_task_dialog();
                }
                TrayCommand::Reload => {
                    self.reload_current_file();
                }
                TrayCommand::Quit => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn active_font(&self, size: f32) -> FontId {
        let family = match self.retro_font {
            RetroFont::SystemBold => FontFamily::Name("retro_sans".into()),
            RetroFont::MonoBold => FontFamily::Name("retro_mono".into()),
        };
        FontId::new(size, family)
    }

    fn switch_view(&mut self, ctx: &egui::Context, mode: ViewMode) {
        if self.view_mode == mode {
            return;
        }
        self.view_mode = mode;
        self.scroll_offset = 0.0;
        if !self.is_maximized {
            let target_size = match mode {
                ViewMode::Cinematic => Vec2::new(470.0, 460.0),
                ViewMode::FullGtdMatrix => Vec2::new(760.0, 540.0),
            };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(target_size));
        }
    }

    fn open_new_task_dialog(&mut self) {
        self.show_new_task = true;
        self.focus_new_task_input = true;
        self.open_menu = OpenMenu::None;
    }

    fn submit_new_task(&mut self) {
        let trimmed = self.new_task_input.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if let Some(ref mut doc) = self.doc {
            match doc.add_task(&trimmed) {
                Ok(_) => {
                    self.new_task_input.clear();
                    self.show_new_task = false;
                    self.status_message = Some("Task added and saved to todo.txt".to_string());
                }
                Err(err) => {
                    self.status_message = Some(format!("Error adding task: {}", err));
                }
            }
        } else {
            self.status_message =
                Some("No todo.txt loaded. Use File -> Open todo.txt... first.".to_string());
            self.show_new_task = false;
        }
    }

    fn open_file_dialog(&mut self) {
        let picked = pick_todo_file();
        if let Some(path) = picked {
            match TodoDocument::load(&path) {
                Ok(doc) => {
                    if let Some(ref exe_dir) = self.exe_dir {
                        let _ = save_last_opened_file(exe_dir, &path);
                    }
                    self.doc = Some(doc);
                    self.status_message = Some(format!("Opened {}", path.display()));
                    self.scroll_offset = 0.0;
                    self.selected_project = None;
                    self.selected_context = None;
                    self.selected_priority = None;
                }
                Err(err) => {
                    self.status_message =
                        Some(format!("Error opening {}: {}", path.display(), err));
                }
            }
        }
    }

    fn reload_current_file(&mut self) {
        if let Some(ref doc) = self.doc {
            let path = doc.path.clone();
            match TodoDocument::load(&path) {
                Ok(reloaded) => {
                    self.doc = Some(reloaded);
                    self.status_message = Some("Reloaded todo.txt from disk".to_string());
                }
                Err(err) => {
                    self.status_message = Some(format!("Error reloading: {}", err));
                }
            }
        }
    }

    fn archive_done_tasks(&mut self) {
        if let Some(ref mut doc) = self.doc {
            match doc.archive_done_tasks() {
                Ok(0) => {
                    self.status_message = Some("No completed tasks to archive".to_string());
                }
                Ok(count) => {
                    self.status_message = Some(format!(
                        "Archived {} completed task(s) to done.txt",
                        count
                    ));
                    self.scroll_offset = 0.0;
                }
                Err(err) => {
                    self.status_message = Some(format!("Error archiving tasks: {}", err));
                }
            }
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let (ctrl_n, ctrl_f, ctrl_h, f5_pressed, esc_pressed) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(Key::N),
                i.modifiers.command && i.key_pressed(Key::F),
                i.modifiers.command && i.key_pressed(Key::H),
                i.key_pressed(Key::F5),
                i.key_pressed(Key::Escape),
            )
        });

        if ctrl_n {
            self.open_new_task_dialog();
        }
        if ctrl_f {
            if self.view_mode != ViewMode::FullGtdMatrix {
                self.switch_view(ctx, ViewMode::FullGtdMatrix);
            }
            self.focus_search_input = true;
            self.open_menu = OpenMenu::None;
        }
        if ctrl_h {
            self.hide_or_minimize(ctx);
        }
        if f5_pressed {
            self.reload_current_file();
        }
        if esc_pressed {
            if self.show_new_task {
                self.show_new_task = false;
            } else if self.show_about {
                self.show_about = false;
            } else if self.open_menu != OpenMenu::None {
                self.open_menu = OpenMenu::None;
            } else if !self.search_query.is_empty() {
                self.search_query.clear();
            }
        }
    }

    fn draw_title_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        let painter = ui.painter();

        let sys_btn = Rect::from_min_size(rect.min, Vec2::splat(TITLE_BAR_HEIGHT));
        let max_btn = Rect::from_min_size(
            Pos2::new(rect.max.x - TITLE_BAR_HEIGHT, rect.min.y),
            Vec2::splat(TITLE_BAR_HEIGHT),
        );
        let min_btn = Rect::from_min_size(
            Pos2::new(max_btn.min.x - TITLE_BAR_HEIGHT - 1.0, rect.min.y),
            Vec2::splat(TITLE_BAR_HEIGHT),
        );
        let title_area = Rect::from_min_max(
            Pos2::new(sys_btn.max.x + 1.0, rect.min.y),
            Pos2::new(min_btn.min.x - 1.0, rect.max.y),
        );

        painter.rect_filled(title_area, CornerRadius::ZERO, COLOR_TITLE_BAR);
        painter.line_segment(
            [
                Pos2::new(sys_btn.max.x, rect.min.y),
                Pos2::new(sys_btn.max.x, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );
        painter.line_segment(
            [
                Pos2::new(min_btn.min.x - 1.0, rect.min.y),
                Pos2::new(min_btn.min.x - 1.0, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );
        painter.line_segment(
            [
                Pos2::new(max_btn.min.x - 1.0, rect.min.y),
                Pos2::new(max_btn.min.x - 1.0, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        let title_text = match self.view_mode {
            ViewMode::Cinematic => "To-Do List",
            ViewMode::FullGtdMatrix => "To-Do List - [Full GTD Matrix]",
        };
        painter.text(
            title_area.center(),
            Align2::CENTER_CENTER,
            title_text,
            FontId::new(15.0, FontFamily::Name("retro_sans".into())),
            COLOR_WHITE,
        );

        let drag_resp = ui.interact(title_area, ui.id().with("title_drag"), Sense::click_and_drag());
        if drag_resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() {
            self.is_maximized = !self.is_maximized;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
        }

        // System control button (horizontal bar)
        let sys_resp = ui.interact(sys_btn, ui.id().with("sys_btn"), Sense::click());
        draw_win31_button_bg(painter, sys_btn, sys_resp.is_pointer_button_down_on());
        let bar_rect = Rect::from_center_size(sys_btn.center(), Vec2::new(14.0, 4.0));
        painter.rect_filled(
            bar_rect.translate(Vec2::new(1.0, 1.0)),
            CornerRadius::ZERO,
            COLOR_WIN_DARK_GRAY,
        );
        painter.rect_filled(bar_rect, CornerRadius::ZERO, COLOR_WHITE);
        painter.rect_stroke(
            bar_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, COLOR_BLACK),
            StrokeKind::Inside,
        );

        if sys_resp.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if sys_resp.clicked() {
            self.open_menu = if self.open_menu == OpenMenu::System {
                OpenMenu::None
            } else {
                OpenMenu::System
            };
        }

        // Minimize button (▼) — hides to tray when minimize_to_tray is enabled
        let min_resp = ui.interact(min_btn, ui.id().with("min_btn"), Sense::click());
        draw_win31_button_bg(painter, min_btn, min_resp.is_pointer_button_down_on());
        draw_triangle_down(painter, min_btn.center(), 4.5, COLOR_BLACK);
        if min_resp.clicked() {
            self.hide_or_minimize(ctx);
        }

        // Maximize button (▲)
        let max_resp = ui.interact(max_btn, ui.id().with("max_btn"), Sense::click());
        draw_win31_button_bg(painter, max_btn, max_resp.is_pointer_button_down_on());
        draw_triangle_up(painter, max_btn.center(), 4.5, COLOR_BLACK);
        if max_resp.clicked() {
            self.is_maximized = !self.is_maximized;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
        }

        painter.line_segment(
            [
                Pos2::new(rect.min.x, rect.max.y),
                Pos2::new(rect.max.x, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );
    }

    fn draw_menu_bar(&mut self, ui: &mut egui::Ui, rect: Rect) -> Vec<(OpenMenu, Rect)> {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WIN_GRAY);

        let font = FontId::new(14.5, FontFamily::Name("retro_sans".into()));
        let mut anchors = Vec::new();

        let left_items = [
            (OpenMenu::File, "File", 42.0),
            (OpenMenu::Options, "Options", 66.0),
            (OpenMenu::Window, "Window", 68.0),
        ];

        let mut cursor_x = rect.min.x + 8.0;
        for (menu_kind, label, width) in left_items {
            let item_rect = Rect::from_min_size(
                Pos2::new(cursor_x, rect.min.y + 1.0),
                Vec2::new(width, rect.height() - 2.0),
            );
            let resp = ui.interact(item_rect, ui.id().with(label), Sense::click());
            let active = self.open_menu == menu_kind;
            if active {
                painter.rect_filled(item_rect, CornerRadius::ZERO, COLOR_MENU_HIGHLIGHT_BG);
            }
            let text_color = if active { COLOR_WHITE } else { COLOR_BLACK };
            draw_underlined_first_char_text(painter, item_rect, label, &font, text_color);

            if resp.clicked() {
                self.open_menu = if active { OpenMenu::None } else { menu_kind };
            } else if resp.hovered()
                && self.open_menu != OpenMenu::None
                && self.open_menu != OpenMenu::System
            {
                self.open_menu = menu_kind;
            }

            anchors.push((menu_kind, item_rect));
            cursor_x += width + 4.0;
        }

        // Help aligned to the right
        let help_width = 46.0;
        let help_rect = Rect::from_min_size(
            Pos2::new(rect.max.x - help_width - 10.0, rect.min.y + 1.0),
            Vec2::new(help_width, rect.height() - 2.0),
        );
        let help_resp = ui.interact(help_rect, ui.id().with("Help"), Sense::click());
        let help_active = self.open_menu == OpenMenu::Help;
        if help_active {
            painter.rect_filled(help_rect, CornerRadius::ZERO, COLOR_MENU_HIGHLIGHT_BG);
        }
        let help_color = if help_active { COLOR_WHITE } else { COLOR_BLACK };
        draw_underlined_first_char_text(painter, help_rect, "Help", &font, help_color);

        if help_resp.clicked() {
            self.open_menu = if help_active {
                OpenMenu::None
            } else {
                OpenMenu::Help
            };
        } else if help_resp.hovered()
            && self.open_menu != OpenMenu::None
            && self.open_menu != OpenMenu::System
        {
            self.open_menu = OpenMenu::Help;
        }
        anchors.push((OpenMenu::Help, help_rect));

        painter.line_segment(
            [
                Pos2::new(rect.min.x, rect.max.y),
                Pos2::new(rect.max.x, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        anchors
    }

    fn draw_cinematic_view(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let scrollbar_rect = Rect::from_min_max(
            Pos2::new(rect.max.x - SCROLLBAR_WIDTH, rect.min.y),
            rect.max,
        );
        let blue_outer_rect =
            Rect::from_min_max(rect.min, Pos2::new(scrollbar_rect.min.x, rect.max.y));

        draw_royal_blue_well(ui.painter(), blue_outer_rect);

        let mut next_actions: Vec<(usize, bool, String)> = Vec::new();
        let mut shopping_items: Vec<String> = Vec::new();

        if let Some(ref doc) = self.doc {
            for (line_idx, task) in doc.tasks() {
                if task.is_next_action() {
                    next_actions.push((line_idx, task.completed, task.clean_text()));
                } else if task.is_shopping_item() {
                    let clean = task.clean_text();
                    if !clean.is_empty() {
                        shopping_items.push(clean);
                    }
                }
            }
        }

        let content_rect = blue_outer_rect.shrink2(Vec2::new(12.0, 12.0));
        let row_height = 28.0;
        let font = self.active_font(18.5);

        let mut total_content_height = (next_actions.len() as f32) * row_height;
        if !shopping_items.is_empty() {
            total_content_height += 18.0 + row_height + (shopping_items.len() as f32) * 26.0;
        }
        if next_actions.is_empty() && shopping_items.is_empty() {
            total_content_height = 80.0;
        }

        let viewport_height = content_rect.height().max(1.0);
        let max_scroll = (total_content_height - viewport_height).max(0.0);

        if ui.rect_contains_pointer(blue_outer_rect) {
            let wheel_y = ui.input(|i| i.raw_scroll_delta.y);
            if wheel_y.abs() > 0.0 {
                self.scroll_offset = (self.scroll_offset - wheel_y).clamp(0.0, max_scroll);
            }
        }
        self.scroll_offset = self.scroll_offset.clamp(0.0, max_scroll);

        let mut toggle_target: Option<usize> = None;
        let clipped_painter = ui.painter().with_clip_rect(blue_outer_rect.shrink(2.0));
        let mut y = content_rect.min.y - self.scroll_offset;

        if self.doc.is_none() {
            let msg = self
                .status_message
                .as_deref()
                .unwrap_or("No todo.txt loaded. Use File -> Open todo.txt...");
            draw_retro_shadow_text(
                &clipped_painter,
                Pos2::new(content_rect.min.x, y + 6.0),
                msg,
                &self.active_font(16.0),
                COLOR_TEXT_LIGHT,
            );
        } else if next_actions.is_empty() && shopping_items.is_empty() {
            draw_retro_shadow_text(
                &clipped_painter,
                Pos2::new(content_rect.min.x, y + 6.0),
                "No @NextActions tasks found.",
                &self.active_font(16.0),
                COLOR_TEXT_LIGHT,
            );
        } else {
            for (line_idx, completed, clean_label) in &next_actions {
                let row_rect = Rect::from_min_size(
                    Pos2::new(content_rect.min.x, y),
                    Vec2::new(content_rect.width(), row_height),
                );

                if row_rect.max.y >= blue_outer_rect.min.y
                    && row_rect.min.y <= blue_outer_rect.max.y
                {
                    let hit_rect = row_rect.intersect(blue_outer_rect);
                    let resp = ui.interact(
                        hit_rect,
                        ui.id().with(("cinematic_row", *line_idx)),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() && self.open_menu == OpenMenu::None && !self.show_new_task {
                        toggle_target = Some(*line_idx);
                    }

                    let cb_size = Vec2::new(20.0, 18.0);
                    let cb_rect = Rect::from_min_size(
                        Pos2::new(row_rect.min.x, row_rect.center().y - cb_size.y * 0.5),
                        cb_size,
                    );
                    draw_the_net_checkbox(&clipped_painter, cb_rect, *completed, resp.hovered());

                    let text_pos = Pos2::new(cb_rect.max.x + 11.0, row_rect.center().y);
                    draw_retro_shadow_text_vcenter(
                        &clipped_painter,
                        text_pos,
                        clean_label,
                        &font,
                        COLOR_TEXT_LIGHT,
                    );
                }

                y += row_height;
            }

            if !shopping_items.is_empty() {
                y += 16.0;
                draw_retro_shadow_text_vcenter(
                    &clipped_painter,
                    Pos2::new(content_rect.min.x, y + row_height * 0.5),
                    "SHOPPING LIST:",
                    &font,
                    COLOR_TEXT_LIGHT,
                );
                y += row_height;

                for item in &shopping_items {
                    draw_retro_shadow_text_vcenter(
                        &clipped_painter,
                        Pos2::new(content_rect.min.x + 16.0, y + 13.0),
                        item,
                        &font,
                        COLOR_TEXT_LIGHT,
                    );
                    y += 26.0;
                }
            }
        }

        if let Some(line_idx) = toggle_target {
            if let Some(ref mut doc) = self.doc {
                if let Err(err) = doc.toggle_task(line_idx) {
                    self.status_message = Some(format!("Error saving todo.txt: {}", err));
                }
            }
        }

        self.draw_win31_scrollbar(
            ui,
            scrollbar_rect,
            viewport_height,
            total_content_height,
            max_scroll,
        );
    }

    fn draw_gtd_matrix_view(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let toolbar_rect = Rect::from_min_size(
            rect.min,
            Vec2::new(rect.width(), GTD_TOOLBAR_HEIGHT),
        );
        let status_rect = Rect::from_min_size(
            Pos2::new(rect.min.x, rect.max.y - STATUS_BAR_HEIGHT),
            Vec2::new(rect.width(), STATUS_BAR_HEIGHT),
        );
        let body_rect = Rect::from_min_max(
            Pos2::new(rect.min.x, toolbar_rect.max.y + 1.0),
            Pos2::new(rect.max.x, status_rect.min.y - 1.0),
        );

        // 1. Retro Win 3.11 Toolbar: Tabs + Quick Search (Ctrl+F) + [+ New]
        self.draw_gtd_toolbar(ui, toolbar_rect);

        // 2. Optional Sidebar (for Projects, Contexts, Priorities) + Main Blue Matrix + Scrollbar
        let show_sidebar = self.gtd_tab != GtdTab::All;
        let list_area_rect = if show_sidebar {
            let sidebar_rect = Rect::from_min_size(
                body_rect.min,
                Vec2::new(GTD_SIDEBAR_WIDTH, body_rect.height()),
            );
            self.draw_gtd_sidebar(ui, sidebar_rect);
            Rect::from_min_max(
                Pos2::new(sidebar_rect.max.x + 1.0, body_rect.min.y),
                body_rect.max,
            )
        } else {
            body_rect
        };

        let scrollbar_rect = Rect::from_min_max(
            Pos2::new(list_area_rect.max.x - SCROLLBAR_WIDTH, list_area_rect.min.y),
            list_area_rect.max,
        );
        let blue_outer_rect = Rect::from_min_max(
            list_area_rect.min,
            Pos2::new(scrollbar_rect.min.x, list_area_rect.max.y),
        );

        draw_royal_blue_well(ui.painter(), blue_outer_rect);

        // Filter tasks according to tab, sidebar facet, and Ctrl+F search query
        let query_lower = self.search_query.trim().to_lowercase();
        let filtered: Vec<(usize, Task)> = self
            .doc
            .as_ref()
            .map(|doc| {
                doc.tasks()
                    .into_iter()
                    .filter(|(_, task)| {
                        let tab_match = match self.gtd_tab {
                            GtdTab::All => true,
                            GtdTab::Projects => match &self.selected_project {
                                Some(proj) => task.has_project_ignore_case(proj),
                                None => !task.projects.is_empty(),
                            },
                            GtdTab::Contexts => match &self.selected_context {
                                Some(ctx_tag) => task.has_context_ignore_case(ctx_tag),
                                None => !task.contexts.is_empty(),
                            },
                            GtdTab::Priorities => match self.selected_priority {
                                Some(p) => task.priority == Some(p),
                                None => task.priority.is_some(),
                            },
                        };

                        let search_match = if query_lower.is_empty() {
                            true
                        } else {
                            task.raw.to_lowercase().contains(&query_lower)
                        };

                        tab_match && search_match
                    })
                    .map(|(idx, task)| (idx, task.clone()))
                    .collect()
            })
            .unwrap_or_default();

        let content_rect = blue_outer_rect.shrink2(Vec2::new(10.0, 10.0));
        let row_height = 30.0;
        let total_content_height = (filtered.len().max(1) as f32) * row_height + 8.0;
        let viewport_height = content_rect.height().max(1.0);
        let max_scroll = (total_content_height - viewport_height).max(0.0);

        if ui.rect_contains_pointer(blue_outer_rect) {
            let wheel_y = ui.input(|i| i.raw_scroll_delta.y);
            if wheel_y.abs() > 0.0 {
                self.scroll_offset = (self.scroll_offset - wheel_y).clamp(0.0, max_scroll);
            }
        }
        self.scroll_offset = self.scroll_offset.clamp(0.0, max_scroll);

        let mut toggle_target: Option<usize> = None;
        let clipped_painter = ui.painter().with_clip_rect(blue_outer_rect.shrink(2.0));
        let mut y = content_rect.min.y - self.scroll_offset;
        let text_font = self.active_font(15.5);
        let badge_font = FontId::new(12.0, FontFamily::Name("retro_mono".into()));

        if self.doc.is_none() {
            draw_retro_shadow_text(
                &clipped_painter,
                Pos2::new(content_rect.min.x, y + 6.0),
                "No todo.txt loaded. Use File -> Open todo.txt...",
                &self.active_font(15.0),
                COLOR_TEXT_LIGHT,
            );
        } else if filtered.is_empty() {
            draw_retro_shadow_text(
                &clipped_painter,
                Pos2::new(content_rect.min.x, y + 6.0),
                "No matching tasks.",
                &self.active_font(15.0),
                COLOR_TEXT_LIGHT,
            );
        } else {
            for (line_idx, task) in &filtered {
                let row_rect = Rect::from_min_size(
                    Pos2::new(content_rect.min.x, y),
                    Vec2::new(content_rect.width(), row_height),
                );

                if row_rect.max.y >= blue_outer_rect.min.y
                    && row_rect.min.y <= blue_outer_rect.max.y
                {
                    let hit_rect = row_rect.intersect(blue_outer_rect);
                    let resp = ui.interact(
                        hit_rect,
                        ui.id().with(("gtd_row", *line_idx)),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        clipped_painter.rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgb(0, 48, 224),
                        );
                    }
                    if resp.clicked() && self.open_menu == OpenMenu::None && !self.show_new_task {
                        toggle_target = Some(*line_idx);
                    }

                    // Custom checkbox
                    let cb_size = Vec2::new(18.0, 16.0);
                    let cb_rect = Rect::from_min_size(
                        Pos2::new(row_rect.min.x, row_rect.center().y - cb_size.y * 0.5),
                        cb_size,
                    );
                    draw_the_net_checkbox(&clipped_painter, cb_rect, task.completed, resp.hovered());

                    let mut cursor_x = cb_rect.max.x + 8.0;
                    let cy = row_rect.center().y;

                    // Priority badge
                    if let Some(prio) = task.priority {
                        let (bg, fg) = priority_badge_colors(prio);
                        cursor_x = draw_retro_badge(
                            &clipped_painter,
                            Pos2::new(cursor_x, cy),
                            &format!("({})", prio),
                            &badge_font,
                            bg,
                            fg,
                        ) + 5.0;
                    }

                    // Clean task text
                    let clean = task.clean_text();
                    let text_color = if task.completed {
                        Color32::from_rgb(170, 185, 225)
                    } else {
                        COLOR_TEXT_LIGHT
                    };
                    let galley = clipped_painter.layout_no_wrap(clean, text_font.clone(), text_color);
                    let text_pos = Pos2::new(cursor_x, cy - galley.size().y * 0.5);
                    clipped_painter.galley(
                        text_pos + Vec2::new(1.0, 1.0),
                        clipped_painter.layout_no_wrap(
                            task.clean_text(),
                            text_font.clone(),
                            COLOR_BLUE_SHADOW,
                        ),
                        COLOR_BLUE_SHADOW,
                    );
                    let text_w = galley.size().x;
                    clipped_painter.galley(text_pos, galley, text_color);
                    cursor_x += text_w + 8.0;

                    // Project badges (+Project)
                    for proj in &task.projects {
                        cursor_x = draw_retro_badge(
                            &clipped_painter,
                            Pos2::new(cursor_x, cy),
                            proj,
                            &badge_font,
                            COLOR_BADGE_PROJ_BG,
                            COLOR_WHITE,
                        ) + 4.0;
                    }

                    // Context badges (@Context)
                    for ctx_tag in &task.contexts {
                        cursor_x = draw_retro_badge(
                            &clipped_painter,
                            Pos2::new(cursor_x, cy),
                            ctx_tag,
                            &badge_font,
                            COLOR_BADGE_CTX_BG,
                            COLOR_WHITE,
                        ) + 4.0;
                    }

                    // Key:value metadata badges (e.g. due:2026-12-01)
                    for (k, v) in &task.metadata {
                        cursor_x = draw_retro_badge(
                            &clipped_painter,
                            Pos2::new(cursor_x, cy),
                            &format!("{}:{}", k, v),
                            &badge_font,
                            COLOR_BADGE_META_BG,
                            COLOR_BADGE_META_FG,
                        ) + 4.0;
                    }
                }

                y += row_height;
            }
        }

        if let Some(line_idx) = toggle_target {
            if let Some(ref mut doc) = self.doc {
                if let Err(err) = doc.toggle_task(line_idx) {
                    self.status_message = Some(format!("Error saving todo.txt: {}", err));
                }
            }
        }

        self.draw_win31_scrollbar(
            ui,
            scrollbar_rect,
            viewport_height,
            total_content_height,
            max_scroll,
        );

        // 3. Classic Win 3.11 Status Bar
        self.draw_gtd_status_bar(ui, status_rect, filtered.len());
    }

    fn draw_gtd_toolbar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WIN_GRAY);
        painter.line_segment(
            [
                Pos2::new(rect.min.x, rect.max.y),
                Pos2::new(rect.max.x, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        let tabs = [
            (GtdTab::All, "All", 42.0),
            (GtdTab::Projects, "Projects +", 82.0),
            (GtdTab::Contexts, "Contexts @", 86.0),
            (GtdTab::Priorities, "Priority", 66.0),
        ];

        let mut x = rect.min.x + 6.0;
        let btn_h = 22.0;
        let btn_y = rect.center().y - btn_h * 0.5;
        let font = FontId::new(12.5, FontFamily::Name("retro_sans".into()));

        for (tab, label, width) in tabs {
            let tab_rect = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::new(width, btn_h));
            let resp = ui.interact(tab_rect, ui.id().with(("gtd_tab", label)), Sense::click());
            let active = self.gtd_tab == tab;
            draw_win31_button_bg(ui.painter(), tab_rect, active || resp.is_pointer_button_down_on());
            ui.painter().rect_stroke(
                tab_rect,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, COLOR_BLACK),
                StrokeKind::Inside,
            );
            ui.painter().text(
                tab_rect.center(),
                Align2::CENTER_CENTER,
                label,
                font.clone(),
                if active { COLOR_ROYAL_BLUE } else { COLOR_BLACK },
            );
            if resp.clicked() {
                self.gtd_tab = tab;
                self.scroll_offset = 0.0;
            }
            x += width + 4.0;
        }

        // Right-aligned [+ New] button
        let new_btn_w = 64.0;
        let new_btn_rect = Rect::from_min_size(
            Pos2::new(rect.max.x - new_btn_w - 6.0, btn_y),
            Vec2::new(new_btn_w, btn_h),
        );
        let new_resp = ui.interact(new_btn_rect, ui.id().with("btn_new_task"), Sense::click());
        draw_win31_button_bg(
            ui.painter(),
            new_btn_rect,
            new_resp.is_pointer_button_down_on(),
        );
        ui.painter().rect_stroke(
            new_btn_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, COLOR_BLACK),
            StrokeKind::Inside,
        );
        ui.painter().text(
            new_btn_rect.center(),
            Align2::CENTER_CENTER,
            "+ New",
            font.clone(),
            COLOR_BLACK,
        );
        if new_resp.clicked() {
            self.open_new_task_dialog();
        }

        // Quick Search Box (Ctrl+F) between tabs and [+ New]
        let search_left = x + 6.0;
        let search_right = new_btn_rect.min.x - 8.0;
        if search_right - search_left > 80.0 {
            let clear_w = if self.search_query.is_empty() { 0.0 } else { 20.0 };
            let box_rect = Rect::from_min_max(
                Pos2::new(search_left, btn_y),
                Pos2::new(search_right - clear_w, btn_y + btn_h),
            );
            ui.painter()
                .rect_filled(box_rect, CornerRadius::ZERO, COLOR_WHITE);
            draw_win31_sunken_border(ui.painter(), box_rect);

            let edit_rect = box_rect.shrink2(Vec2::new(4.0, 2.0));
            let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect));
            let edit_resp = child_ui.add(
                TextEdit::singleline(&mut self.search_query)
                    .frame(false)
                    .hint_text("Search (Ctrl+F)...")
                    .font(FontId::new(12.5, FontFamily::Name("retro_mono".into())))
                    .text_color(COLOR_BLACK),
            );
            if self.focus_search_input {
                edit_resp.request_focus();
                self.focus_search_input = false;
            }

            if clear_w > 0.0 {
                let clear_rect = Rect::from_min_size(
                    Pos2::new(box_rect.max.x + 1.0, btn_y),
                    Vec2::new(clear_w - 1.0, btn_h),
                );
                let clear_resp =
                    ui.interact(clear_rect, ui.id().with("clear_search"), Sense::click());
                draw_win31_button_bg(
                    ui.painter(),
                    clear_rect,
                    clear_resp.is_pointer_button_down_on(),
                );
                ui.painter().text(
                    clear_rect.center(),
                    Align2::CENTER_CENTER,
                    "X",
                    font,
                    COLOR_BLACK,
                );
                if clear_resp.clicked() {
                    self.search_query.clear();
                }
            }
        }
    }

    fn draw_gtd_sidebar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WHITE);
        draw_win31_sunken_border(painter, rect);
        painter.line_segment(
            [
                Pos2::new(rect.max.x, rect.min.y),
                Pos2::new(rect.max.x, rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        let header_rect = Rect::from_min_size(rect.min.add_xy(1.0, 1.0), Vec2::new(rect.width() - 2.0, 22.0));
        painter.rect_filled(header_rect, CornerRadius::ZERO, COLOR_WIN_GRAY);
        painter.line_segment(
            [
                Pos2::new(header_rect.min.x, header_rect.max.y),
                Pos2::new(header_rect.max.x, header_rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        let header_title = match self.gtd_tab {
            GtdTab::Projects => "PROJECTS (+)",
            GtdTab::Contexts => "CONTEXTS (@)",
            GtdTab::Priorities => "PRIORITIES",
            GtdTab::All => "ALL",
        };
        painter.text(
            header_rect.center(),
            Align2::CENTER_CENTER,
            header_title,
            FontId::new(12.0, FontFamily::Name("retro_sans".into())),
            COLOR_BLACK,
        );

        let list_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + 2.0, header_rect.max.y + 2.0),
            Pos2::new(rect.max.x - 2.0, rect.max.y - 2.0),
        );
        let clipped = ui.painter().with_clip_rect(list_rect);
        let item_font = FontId::new(12.5, FontFamily::Name("retro_mono".into()));
        let mut y = list_rect.min.y + 2.0;
        let row_h = 22.0;

        match self.gtd_tab {
            GtdTab::Projects => {
                let all_sel = self.selected_project.is_none();
                if draw_sidebar_item(ui, &clipped, list_rect, y, row_h, "(All Projects)", all_sel, &item_font, "proj_all") {
                    self.selected_project = None;
                    self.scroll_offset = 0.0;
                }
                y += row_h;
                let projects = self.doc.as_ref().map(|d| d.all_projects()).unwrap_or_default();
                for proj in projects {
                    let selected = self.selected_project.as_deref() == Some(proj.as_str());
                    if draw_sidebar_item(ui, &clipped, list_rect, y, row_h, &proj, selected, &item_font, &proj) {
                        self.selected_project = Some(proj);
                        self.scroll_offset = 0.0;
                    }
                    y += row_h;
                }
            }
            GtdTab::Contexts => {
                let all_sel = self.selected_context.is_none();
                if draw_sidebar_item(ui, &clipped, list_rect, y, row_h, "(All Contexts)", all_sel, &item_font, "ctx_all") {
                    self.selected_context = None;
                    self.scroll_offset = 0.0;
                }
                y += row_h;
                let contexts = self.doc.as_ref().map(|d| d.all_contexts()).unwrap_or_default();
                for ctx_tag in contexts {
                    let selected = self.selected_context.as_deref() == Some(ctx_tag.as_str());
                    if draw_sidebar_item(ui, &clipped, list_rect, y, row_h, &ctx_tag, selected, &item_font, &ctx_tag) {
                        self.selected_context = Some(ctx_tag);
                        self.scroll_offset = 0.0;
                    }
                    y += row_h;
                }
            }
            GtdTab::Priorities => {
                let all_sel = self.selected_priority.is_none();
                if draw_sidebar_item(ui, &clipped, list_rect, y, row_h, "(All Priorities)", all_sel, &item_font, "prio_all") {
                    self.selected_priority = None;
                    self.scroll_offset = 0.0;
                }
                y += row_h;
                let prios = self.doc.as_ref().map(|d| d.all_priorities()).unwrap_or_default();
                for p in prios {
                    let label = format!("Priority ({})", p);
                    let selected = self.selected_priority == Some(p);
                    if draw_sidebar_item(ui, &clipped, list_rect, y, row_h, &label, selected, &item_font, &label) {
                        self.selected_priority = Some(p);
                        self.scroll_offset = 0.0;
                    }
                    y += row_h;
                }
            }
            GtdTab::All => {}
        }
    }

    fn draw_gtd_status_bar(&self, ui: &mut egui::Ui, rect: Rect, shown_count: usize) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WIN_GRAY);
        painter.line_segment(
            [
                Pos2::new(rect.min.x, rect.min.y),
                Pos2::new(rect.max.x, rect.min.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        let total = self.doc.as_ref().map(|d| d.tasks().len()).unwrap_or(0);
        let left_text = self
            .status_message
            .clone()
            .unwrap_or_else(|| {
                self.doc
                    .as_ref()
                    .map(|d| d.path.display().to_string())
                    .unwrap_or_else(|| "No file loaded".to_string())
            });
        let right_text = format!("Showing {} / {} tasks", shown_count, total);
        let font = FontId::new(12.0, FontFamily::Name("retro_mono".into()));

        painter.text(
            Pos2::new(rect.min.x + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            left_text,
            font.clone(),
            COLOR_BLACK,
        );
        painter.text(
            Pos2::new(rect.max.x - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            right_text,
            font,
            COLOR_BLACK,
        );
    }

    fn draw_win31_scrollbar(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        viewport_height: f32,
        content_height: f32,
        max_scroll: f32,
    ) {
        let painter = ui.painter();

        painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WIN_TRACK);
        painter.line_segment(
            [rect.left_top(), rect.left_bottom()],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );

        let btn_h = SCROLLBAR_WIDTH;
        let up_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + 1.0, rect.min.y),
            Vec2::new(rect.width() - 1.0, btn_h),
        );
        let down_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + 1.0, rect.max.y - btn_h),
            Vec2::new(rect.width() - 1.0, btn_h),
        );
        let track_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + 1.0, up_rect.max.y + 1.0),
            Pos2::new(rect.max.x, down_rect.min.y - 1.0),
        );

        let up_resp = ui.interact(up_rect, ui.id().with("sb_up"), Sense::click());
        draw_win31_button_bg(painter, up_rect, up_resp.is_pointer_button_down_on());
        draw_triangle_up(painter, up_rect.center(), 4.0, COLOR_BLACK);
        painter.line_segment(
            [
                Pos2::new(up_rect.min.x, up_rect.max.y),
                Pos2::new(up_rect.max.x, up_rect.max.y),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );
        if up_resp.clicked() {
            self.scroll_offset = (self.scroll_offset - 28.0).clamp(0.0, max_scroll);
        }

        let down_resp = ui.interact(down_rect, ui.id().with("sb_down"), Sense::click());
        draw_win31_button_bg(painter, down_rect, down_resp.is_pointer_button_down_on());
        draw_triangle_down(painter, down_rect.center(), 4.0, COLOR_BLACK);
        painter.line_segment(
            [
                Pos2::new(down_rect.min.x, down_rect.min.y - 1.0),
                Pos2::new(down_rect.max.x, down_rect.min.y - 1.0),
            ],
            Stroke::new(1.0_f32, COLOR_BLACK),
        );
        if down_resp.clicked() {
            self.scroll_offset = (self.scroll_offset + 28.0).clamp(0.0, max_scroll);
        }

        if track_rect.height() > 24.0 {
            let ratio = (viewport_height / content_height.max(viewport_height)).clamp(0.15, 1.0);
            let thumb_h = if max_scroll <= 0.0 {
                24.0
            } else {
                (track_rect.height() * ratio).max(24.0)
            };
            let travel = (track_rect.height() - thumb_h).max(0.0);
            let progress = if max_scroll > 0.0 {
                (self.scroll_offset / max_scroll).clamp(0.0, 1.0)
            } else {
                0.35
            };
            let thumb_y = track_rect.min.y + travel * progress;
            let thumb_rect = Rect::from_min_size(
                Pos2::new(track_rect.min.x, thumb_y),
                Vec2::new(track_rect.width(), thumb_h),
            );

            let thumb_resp = ui.interact(thumb_rect, ui.id().with("sb_thumb"), Sense::drag());
            draw_win31_button_bg(painter, thumb_rect, false);
            painter.rect_stroke(
                thumb_rect,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, COLOR_BLACK),
                StrokeKind::Inside,
            );

            if thumb_resp.dragged() && max_scroll > 0.0 && travel > 0.0 {
                let dy = thumb_resp.drag_delta().y;
                self.scroll_offset =
                    (self.scroll_offset + (dy / travel) * max_scroll).clamp(0.0, max_scroll);
            }
        }
    }

    fn draw_open_menu_popup(
        &mut self,
        ctx: &egui::Context,
        title_rect: Rect,
        anchors: &[(OpenMenu, Rect)],
    ) {
        if self.open_menu == OpenMenu::None {
            return;
        }

        let anchor_pos = if self.open_menu == OpenMenu::System {
            Pos2::new(title_rect.min.x, title_rect.max.y + 1.0)
        } else {
            anchors
                .iter()
                .find(|(kind, _)| *kind == self.open_menu)
                .map(|(_, r)| Pos2::new(r.min.x, r.max.y + 2.0))
                .unwrap_or(Pos2::new(title_rect.min.x, title_rect.max.y + MENU_BAR_HEIGHT))
        };

        let mut close_menu = false;
        let area_resp = egui::Area::new(egui::Id::new("win31_menu_popup"))
            .order(Order::Foreground)
            .fixed_pos(anchor_pos)
            .show(ctx, |ui| {
                let frame = egui::Frame::new()
                    .fill(COLOR_WIN_GRAY)
                    .stroke(Stroke::new(1.0_f32, COLOR_BLACK))
                    .inner_margin(egui::Margin::same(3));

                frame.show(ui, |ui| {
                    let menu_w = match self.open_menu {
                        OpenMenu::Window => 235.0,
                        OpenMenu::Options => 215.0,
                        OpenMenu::File => 195.0,
                        _ => 185.0,
                    };
                    ui.set_min_width(menu_w);
                    match self.open_menu {
                        OpenMenu::System => {
                            if win31_menu_item(ui, menu_w, "Restore", self.is_maximized) {
                                self.is_maximized = false;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                                close_menu = true;
                            }
                            if win31_menu_item(ui, menu_w, "Minimize", true) {
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                                close_menu = true;
                            }
                            if win31_menu_item(ui, menu_w, "Maximize", !self.is_maximized) {
                                self.is_maximized = true;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
                                close_menu = true;
                            }
                            win31_menu_separator(ui, menu_w);
                            if win31_menu_item(ui, menu_w, "Close   Alt+F4", true) {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                                close_menu = true;
                            }
                        }
                        OpenMenu::File => {
                            if win31_menu_item(ui, menu_w, "Open todo.txt...", true) {
                                self.open_file_dialog();
                                close_menu = true;
                            }
                            if win31_menu_item(ui, menu_w, "Reload File   F5", self.doc.is_some()) {
                                self.reload_current_file();
                                close_menu = true;
                            }
                            if win31_menu_item(
                                ui,
                                menu_w,
                                "Archive Done Tasks",
                                self.doc.is_some(),
                            ) {
                                self.archive_done_tasks();
                                close_menu = true;
                            }
                            win31_menu_separator(ui, menu_w);
                            if win31_menu_item(ui, menu_w, "Exit", true) {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                                close_menu = true;
                            }
                        }
                        OpenMenu::Options => {
                            if win31_menu_item(
                                ui,
                                menu_w,
                                "New Task...   Ctrl+N",
                                self.doc.is_some(),
                            ) {
                                self.open_new_task_dialog();
                                close_menu = true;
                            }
                            if win31_menu_item(ui, menu_w, "Quick Search   Ctrl+F", true) {
                                if self.view_mode != ViewMode::FullGtdMatrix {
                                    self.switch_view(ctx, ViewMode::FullGtdMatrix);
                                }
                                self.focus_search_input = true;
                                close_menu = true;
                            }
                            win31_menu_separator(ui, menu_w);
                            let start_min_label = if self.config.start_minimized {
                                "* Start Minimized to Tray"
                            } else {
                                "  Start Minimized to Tray"
                            };
                            if win31_menu_item(ui, menu_w, start_min_label, true) {
                                self.config.start_minimized = !self.config.start_minimized;
                                self.save_config();
                                close_menu = true;
                            }
                            let min_tray_label = if self.config.minimize_to_tray {
                                "* Minimize Hides to Tray"
                            } else {
                                "  Minimize Hides to Tray"
                            };
                            if win31_menu_item(ui, menu_w, min_tray_label, true) {
                                self.config.minimize_to_tray = !self.config.minimize_to_tray;
                                self.save_config();
                                close_menu = true;
                            }
                            win31_menu_separator(ui, menu_w);
                            let sys_label = if self.retro_font == RetroFont::SystemBold {
                                "* Font: System 3.1"
                            } else {
                                "  Font: System 3.1"
                            };
                            if win31_menu_item(ui, menu_w, sys_label, true) {
                                self.retro_font = RetroFont::SystemBold;
                                close_menu = true;
                            }
                            let mono_label = if self.retro_font == RetroFont::MonoBold {
                                "* Font: Fixed Mono"
                            } else {
                                "  Font: Fixed Mono"
                            };
                            if win31_menu_item(ui, menu_w, mono_label, true) {
                                self.retro_font = RetroFont::MonoBold;
                                close_menu = true;
                            }
                        }
                        OpenMenu::Window => {
                            let cine_label = if self.view_mode == ViewMode::Cinematic {
                                "* Cinematic View (@NextActions)"
                            } else {
                                "  Cinematic View (@NextActions)"
                            };
                            if win31_menu_item(ui, menu_w, cine_label, true) {
                                self.switch_view(ctx, ViewMode::Cinematic);
                                close_menu = true;
                            }
                            let gtd_label = if self.view_mode == ViewMode::FullGtdMatrix {
                                "* Full GTD Matrix"
                            } else {
                                "  Full GTD Matrix"
                            };
                            if win31_menu_item(ui, menu_w, gtd_label, true) {
                                self.switch_view(ctx, ViewMode::FullGtdMatrix);
                                close_menu = true;
                            }
                            win31_menu_separator(ui, menu_w);
                            if win31_menu_item(
                                ui,
                                menu_w,
                                "Hide to Tray   Ctrl+H",
                                self.tray.is_active(),
                            ) {
                                self.set_window_visible(ctx, false);
                                close_menu = true;
                            }
                            if win31_menu_item(ui, menu_w, "Reset Size", true) {
                                self.is_maximized = false;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                                let sz = match self.view_mode {
                                    ViewMode::Cinematic => Vec2::new(470.0, 460.0),
                                    ViewMode::FullGtdMatrix => Vec2::new(760.0, 540.0),
                                };
                                ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
                                close_menu = true;
                            }
                            if win31_menu_item(ui, menu_w, "Minimize", true) {
                                self.hide_or_minimize(ctx);
                                close_menu = true;
                            }
                        }
                        OpenMenu::Help => {
                            if win31_menu_item(ui, menu_w, "About NetTodo...", true) {
                                self.show_about = true;
                                close_menu = true;
                            }
                        }
                        OpenMenu::None => {}
                    }
                });
            });

        let clicked_outside = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .map(|pos| {
                        !area_resp.response.rect.contains(pos)
                            && pos.y > title_rect.max.y + MENU_BAR_HEIGHT
                    })
                    .unwrap_or(false)
        });

        if close_menu || clicked_outside {
            self.open_menu = OpenMenu::None;
        }
    }

    fn draw_new_task_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_new_task {
            return;
        }

        let mut submit = false;
        let mut cancel = false;

        egui::Window::new("New Task")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::new()
                    .fill(COLOR_WIN_GRAY)
                    .stroke(Stroke::new(2.0_f32, COLOR_BLACK))
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ctx, |ui| {
                ui.set_width(410.0);

                // Classic Win 3.11 dialog title bar
                let (title_rect, _) = ui.allocate_exact_size(Vec2::new(410.0, 24.0), Sense::hover());
                ui.painter()
                    .rect_filled(title_rect, CornerRadius::ZERO, COLOR_ROYAL_BLUE);
                ui.painter().text(
                    title_rect.center(),
                    Align2::CENTER_CENTER,
                    "New Task (todo.txt)",
                    FontId::new(14.0, FontFamily::Name("retro_sans".into())),
                    COLOR_WHITE,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(title_rect.min.x, title_rect.max.y),
                        Pos2::new(title_rect.max.x, title_rect.max.y),
                    ],
                    Stroke::new(1.0_f32, COLOR_BLACK),
                );

                egui::Frame::new()
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Enter todo.txt syntax (e.g. (A) Buy ticket @NextActions +Vacation):")
                                .font(FontId::new(12.5, FontFamily::Name("retro_sans".into())))
                                .color(COLOR_BLACK),
                        );
                        ui.add_space(6.0);

                        let (input_outer, _) =
                            ui.allocate_exact_size(Vec2::new(384.0, 26.0), Sense::hover());
                        ui.painter()
                            .rect_filled(input_outer, CornerRadius::ZERO, COLOR_WHITE);
                        draw_win31_sunken_border(ui.painter(), input_outer);

                        let mut input_ui = ui.new_child(
                            egui::UiBuilder::new().max_rect(input_outer.shrink2(Vec2::new(5.0, 3.0))),
                        );
                        let resp = input_ui.add(
                            TextEdit::singleline(&mut self.new_task_input)
                                .frame(false)
                                .font(FontId::new(13.5, FontFamily::Name("retro_mono".into())))
                                .text_color(COLOR_BLACK),
                        );
                        if self.focus_new_task_input {
                            resp.request_focus();
                            self.focus_new_task_input = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            submit = true;
                        }

                        // Live parsed preview
                        ui.add_space(8.0);
                        let preview_task = Task::parse(self.new_task_input.trim());
                        let preview_str = if self.new_task_input.trim().is_empty() {
                            "Preview: (type a task above)".to_string()
                        } else {
                            format!(
                                "CleanText: \"{}\" | Pri: {:?} | Proj: {} | Ctx: {}",
                                preview_task.clean_text(),
                                preview_task.priority,
                                preview_task.projects.join(" "),
                                preview_task.contexts.join(" "),
                            )
                        };
                        ui.label(
                            egui::RichText::new(preview_str)
                                .font(FontId::new(11.5, FontFamily::Name("retro_mono".into())))
                                .color(Color32::from_rgb(48, 48, 48)),
                        );

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.add_space(196.0);
                            if draw_win31_dialog_button(ui, "Add Task", 90.0) {
                                submit = true;
                            }
                            ui.add_space(8.0);
                            if draw_win31_dialog_button(ui, "Cancel", 84.0) {
                                cancel = true;
                            }
                        });
                    });
            });

        if submit {
            self.submit_new_task();
        } else if cancel {
            self.show_new_task = false;
        }
    }

    fn draw_about_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }

        egui::Window::new("About NetTodo")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::new()
                    .fill(COLOR_WIN_GRAY)
                    .stroke(Stroke::new(2.0_f32, COLOR_BLACK))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("NetTodo v0.1.0")
                            .font(FontId::new(16.0, FontFamily::Name("retro_sans".into())))
                            .color(COLOR_BLACK),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Inspired by Angela Bennett's To-Do List (The Net, 1995)")
                            .font(FontId::new(12.5, FontFamily::Name("retro_sans".into())))
                            .color(COLOR_BLACK),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Shortcuts: Ctrl+N (New) | Ctrl+F (Search) | F5 (Reload)")
                            .font(FontId::new(11.5, FontFamily::Name("retro_mono".into())))
                            .color(COLOR_BLACK),
                    );
                    if let Some(ref doc) = self.doc {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!("File: {}", doc.path.display()))
                                .font(FontId::new(11.5, FontFamily::Name("retro_mono".into())))
                                .color(COLOR_BLACK),
                        );
                    }
                    ui.add_space(12.0);
                    if draw_win31_dialog_button(ui, "OK", 76.0) {
                        self.show_about = false;
                    }
                });
            });
    }
}

impl eframe::App for NetTodoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_tray_commands(ctx);
        self.handle_global_shortcuts(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(COLOR_WIN_GRAY).inner_margin(0.0))
            .show(ctx, |ui| {
                let outer_rect = ui.max_rect();
                draw_win31_outer_frame(ui.painter(), outer_rect);

                let inner_rect = outer_rect.shrink(FRAME_BORDER + 1.0);
                let title_rect = Rect::from_min_size(
                    inner_rect.min,
                    Vec2::new(inner_rect.width(), TITLE_BAR_HEIGHT),
                );
                let menu_rect = Rect::from_min_size(
                    Pos2::new(inner_rect.min.x, title_rect.max.y + 1.0),
                    Vec2::new(inner_rect.width(), MENU_BAR_HEIGHT),
                );
                let content_rect = Rect::from_min_max(
                    Pos2::new(inner_rect.min.x, menu_rect.max.y + 1.0),
                    inner_rect.max,
                );

                self.draw_title_bar(ui, ctx, title_rect);
                let anchors = self.draw_menu_bar(ui, menu_rect);

                match self.view_mode {
                    ViewMode::Cinematic => self.draw_cinematic_view(ui, content_rect),
                    ViewMode::FullGtdMatrix => self.draw_gtd_matrix_view(ui, content_rect),
                }

                self.draw_open_menu_popup(ctx, title_rect, &anchors);
                self.draw_new_task_dialog(ctx);
                self.draw_about_dialog(ctx);
            });
    }
}

trait PosExt {
    fn add_xy(self, x: f32, y: f32) -> Pos2;
}

impl PosExt for Pos2 {
    fn add_xy(self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.x + x, self.y + y)
    }
}

fn install_retro_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "retro_sans_data".to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf")).into(),
    );
    fonts.font_data.insert(
        "retro_mono_data".to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/DejaVuSansMono-Bold.ttf")).into(),
    );

    fonts.families.insert(
        FontFamily::Name("retro_sans".into()),
        vec!["retro_sans_data".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("retro_mono".into()),
        vec!["retro_mono_data".to_owned()],
    );

    ctx.set_fonts(fonts);
}

fn configure_retro_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.window_corner_radius = CornerRadius::ZERO;
    style.visuals.menu_corner_radius = CornerRadius::ZERO;
    style.visuals.extreme_bg_color = COLOR_WHITE;
    style.visuals.selection.bg_fill = COLOR_ROYAL_BLUE;
    style.spacing.item_spacing = Vec2::ZERO;
    ctx.set_style(style);
}

fn draw_royal_blue_well(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, CornerRadius::ZERO, COLOR_ROYAL_BLUE);
    painter.line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0_f32, COLOR_BLUE_SHADOW),
    );
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(1.0_f32, COLOR_BLUE_SHADOW),
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x, rect.max.y - 1.0),
            Pos2::new(rect.max.x, rect.max.y - 1.0),
        ],
        Stroke::new(1.0_f32, COLOR_WIN_DARK_GRAY),
    );
}

fn draw_win31_sunken_border(painter: &Painter, rect: Rect) {
    painter.line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0_f32, COLOR_WIN_DARK_GRAY),
    );
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(1.0_f32, COLOR_WIN_DARK_GRAY),
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x, rect.max.y - 1.0),
            Pos2::new(rect.max.x, rect.max.y - 1.0),
        ],
        Stroke::new(1.0_f32, COLOR_WHITE),
    );
    painter.line_segment(
        [
            Pos2::new(rect.max.x - 1.0, rect.min.y),
            Pos2::new(rect.max.x - 1.0, rect.max.y),
        ],
        Stroke::new(1.0_f32, COLOR_WHITE),
    );
}

fn draw_win31_outer_frame(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WIN_GRAY);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, COLOR_BLACK),
        StrokeKind::Inside,
    );

    let bevel = rect.shrink(1.0);
    painter.line_segment(
        [bevel.left_top(), bevel.right_top()],
        Stroke::new(1.0_f32, COLOR_WHITE),
    );
    painter.line_segment(
        [bevel.left_top(), bevel.left_bottom()],
        Stroke::new(1.0_f32, COLOR_WHITE),
    );
    painter.line_segment(
        [
            Pos2::new(bevel.min.x, bevel.max.y - 1.0),
            Pos2::new(bevel.max.x, bevel.max.y - 1.0),
        ],
        Stroke::new(1.0_f32, COLOR_WIN_DARK_GRAY),
    );
    painter.line_segment(
        [
            Pos2::new(bevel.max.x - 1.0, bevel.min.y),
            Pos2::new(bevel.max.x - 1.0, bevel.max.y),
        ],
        Stroke::new(1.0_f32, COLOR_WIN_DARK_GRAY),
    );

    let inner_border = rect.shrink(FRAME_BORDER);
    painter.rect_stroke(
        inner_border,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, COLOR_BLACK),
        StrokeKind::Inside,
    );
}

fn draw_win31_button_bg(painter: &Painter, rect: Rect, pressed: bool) {
    painter.rect_filled(rect, CornerRadius::ZERO, COLOR_WIN_GRAY);
    let (tl, br) = if pressed {
        (COLOR_WIN_DARK_GRAY, COLOR_WHITE)
    } else {
        (COLOR_WHITE, COLOR_WIN_DARK_GRAY)
    };

    painter.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0_f32, tl));
    painter.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(1.0_f32, tl));
    painter.line_segment(
        [
            Pos2::new(rect.min.x, rect.max.y - 1.0),
            Pos2::new(rect.max.x, rect.max.y - 1.0),
        ],
        Stroke::new(1.0_f32, br),
    );
    painter.line_segment(
        [
            Pos2::new(rect.max.x - 1.0, rect.min.y),
            Pos2::new(rect.max.x - 1.0, rect.max.y),
        ],
        Stroke::new(1.0_f32, br),
    );
}

fn draw_win31_dialog_button(ui: &mut egui::Ui, label: &str, width: f32) -> bool {
    let (btn_rect, btn_resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    draw_win31_button_bg(ui.painter(), btn_rect, btn_resp.is_pointer_button_down_on());
    ui.painter().rect_stroke(
        btn_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, COLOR_BLACK),
        StrokeKind::Inside,
    );
    ui.painter().text(
        btn_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(13.0, FontFamily::Name("retro_sans".into())),
        COLOR_BLACK,
    );
    btn_resp.clicked()
}

fn draw_sidebar_item(
    ui: &mut egui::Ui,
    clipped_painter: &Painter,
    list_rect: Rect,
    y: f32,
    height: f32,
    label: &str,
    selected: bool,
    font: &FontId,
    id_salt: &str,
) -> bool {
    let item_rect = Rect::from_min_size(Pos2::new(list_rect.min.x, y), Vec2::new(list_rect.width(), height));
    if item_rect.min.y > list_rect.max.y {
        return false;
    }
    let resp = ui.interact(
        item_rect.intersect(list_rect),
        ui.id().with(("sidebar_item", id_salt)),
        Sense::click(),
    );
    if selected {
        clipped_painter.rect_filled(item_rect, CornerRadius::ZERO, COLOR_ROYAL_BLUE);
    } else if resp.hovered() {
        clipped_painter.rect_filled(item_rect, CornerRadius::ZERO, COLOR_WIN_TRACK);
    }
    let fg = if selected { COLOR_WHITE } else { COLOR_BLACK };
    clipped_painter.text(
        Pos2::new(item_rect.min.x + 6.0, item_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font.clone(),
        fg,
    );
    resp.clicked()
}

fn priority_badge_colors(prio: char) -> (Color32, Color32) {
    match prio {
        'A' => (COLOR_BADGE_PRIO_A_BG, COLOR_BADGE_PRIO_A_FG),
        'B' => (COLOR_BADGE_PRIO_B_BG, COLOR_WHITE),
        'C' => (COLOR_BADGE_PRIO_C_BG, COLOR_WHITE),
        _ => (COLOR_BADGE_PRIO_OTHER_BG, COLOR_WHITE),
    }
}

fn draw_retro_badge(
    painter: &Painter,
    left_center: Pos2,
    text: &str,
    font: &FontId,
    bg: Color32,
    fg: Color32,
) -> f32 {
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), fg);
    let pad_x = 4.0;
    let h = 17.0;
    let w = galley.size().x + pad_x * 2.0;
    let rect = Rect::from_min_size(
        Pos2::new(left_center.x, left_center.y - h * 0.5),
        Vec2::new(w, h),
    );
    painter.rect_filled(rect, CornerRadius::ZERO, bg);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, COLOR_WIN_GRAY),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(rect.min.x + pad_x, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    rect.max.x
}

fn draw_triangle_up(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let pts = vec![
        Pos2::new(center.x, center.y - size * 0.65),
        Pos2::new(center.x - size, center.y + size * 0.55),
        Pos2::new(center.x + size, center.y + size * 0.55),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn draw_triangle_down(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let pts = vec![
        Pos2::new(center.x - size, center.y - size * 0.55),
        Pos2::new(center.x + size, center.y - size * 0.55),
        Pos2::new(center.x, center.y + size * 0.65),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn draw_underlined_first_char_text(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: &FontId,
    color: Color32,
) {
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), color);
    let text_pos = Pos2::new(rect.min.x + 5.0, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, color);

    if let Some(first) = text.chars().next() {
        let first_galley = painter.layout_no_wrap(first.to_string(), font.clone(), color);
        let underline_y = text_pos.y + first_galley.size().y - 1.0;
        painter.line_segment(
            [
                Pos2::new(text_pos.x, underline_y),
                Pos2::new(text_pos.x + first_galley.size().x, underline_y),
            ],
            Stroke::new(1.2_f32, color),
        );
    }
}

fn draw_the_net_checkbox(painter: &Painter, rect: Rect, completed: bool, hovered: bool) {
    let outer_fill = if hovered {
        Color32::from_rgb(212, 212, 212)
    } else {
        COLOR_CHECK_BORDER_OUTER
    };
    painter.rect_filled(rect, CornerRadius::ZERO, outer_fill);

    painter.line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0_f32, COLOR_CHECK_BORDER_LIGHT),
    );
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(1.0_f32, COLOR_CHECK_BORDER_LIGHT),
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x, rect.max.y - 1.0),
            Pos2::new(rect.max.x, rect.max.y - 1.0),
        ],
        Stroke::new(1.0_f32, COLOR_CHECK_BORDER_DARK),
    );
    painter.line_segment(
        [
            Pos2::new(rect.max.x - 1.0, rect.min.y),
            Pos2::new(rect.max.x - 1.0, rect.max.y),
        ],
        Stroke::new(1.0_f32, COLOR_CHECK_BORDER_DARK),
    );

    let inner = rect.shrink(3.0);
    let fill = if completed {
        COLOR_CHECK_RED
    } else {
        COLOR_ROYAL_BLUE
    };
    painter.rect_filled(inner, CornerRadius::ZERO, fill);
    painter.rect_stroke(
        inner,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, COLOR_BLUE_SHADOW),
        StrokeKind::Inside,
    );
}

fn draw_retro_shadow_text(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: &FontId,
    color: Color32,
) {
    painter.text(
        pos + Vec2::new(1.0, 1.0),
        Align2::LEFT_TOP,
        text,
        font.clone(),
        COLOR_BLUE_SHADOW,
    );
    painter.text(pos, Align2::LEFT_TOP, text, font.clone(), color);
}

fn draw_retro_shadow_text_vcenter(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: &FontId,
    color: Color32,
) {
    painter.text(
        pos + Vec2::new(1.0, 1.0),
        Align2::LEFT_CENTER,
        text,
        font.clone(),
        COLOR_BLUE_SHADOW,
    );
    painter.text(pos, Align2::LEFT_CENTER, text, font.clone(), color);
}

fn win31_menu_item(ui: &mut egui::Ui, width: f32, label: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click());
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, COLOR_MENU_HIGHLIGHT_BG);
    }
    let color = if !enabled {
        COLOR_WIN_DARK_GRAY
    } else if hovered {
        COLOR_WHITE
    } else {
        COLOR_BLACK
    };
    ui.painter().text(
        Pos2::new(rect.min.x + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.0, FontFamily::Name("retro_sans".into())),
        color,
    );
    enabled && resp.clicked()
}

fn win31_menu_separator(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x + 2.0, rect.center().y),
            Pos2::new(rect.max.x - 2.0, rect.center().y),
        ],
        Stroke::new(1.0_f32, COLOR_WIN_DARK_GRAY),
    );
}

#[cfg(target_os = "linux")]
fn pick_todo_file() -> Option<PathBuf> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    rt.block_on(async {
        rfd::AsyncFileDialog::new()
            .set_title("Open todo.txt")
            .add_filter("Todo.txt files", &["txt"])
            .pick_file()
            .await
            .map(|handle| handle.path().to_path_buf())
    })
}

#[cfg(not(target_os = "linux"))]
fn pick_todo_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Open todo.txt")
        .add_filter("Todo.txt files", &["txt"])
        .pick_file()
}
