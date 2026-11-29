//! The window: sidebar, screens, rows, menus and shortcuts.

use std::time::Duration;

use chrono::{Datelike, Local, Months};
use eframe::egui::{
    self, Align2, Color32, FontId, Key, Modifiers, Rect, RichText, Sense, Stroke, TextEdit,
    TextStyle, TextWrapMode, Vec2, pos2, vec2,
};
use todo_core::{Choice, Document, NaiveDate, Screen, SectionKind, Todo, short_date};

use crate::folder;
use crate::store::Store;
use crate::theme::{self, Palette};
use crate::watch::{self, FileWatch};

/// How long a message stays at the bottom of the window.
const MESSAGE_TIME: Duration = Duration::from_secs(4);

pub struct TodoApp {
    store: Store,
    watch: Option<FileWatch>,
    /// Set when the list folder couldn't be found or made.
    setup_problem: Option<String>,
    screen: Screen,
    /// The selected row, as a position in the current screen's rows.
    selected: Option<usize>,
    add_text: String,
    add_choice: Choice,
    focus_add: bool,
    /// Whether the add field had keyboard focus last frame.
    add_focused: bool,
    editing: Option<Editing>,
    picking: Option<Picking>,
    was_focused: bool,
}

/// A row being edited in place.
struct Editing {
    todo: Todo,
    title: String,
    note: String,
    focus: bool,
}

/// The "By a date…" calendar.
struct Picking {
    target: PickFor,
    /// The 1st of the month on show.
    month: NaiveDate,
}

enum PickFor {
    Add,
    Move(Todo),
}

/// Something a click or key asked for, done after the screen is drawn.
enum Action {
    Select(usize),
    Toggle(Todo),
    MoveTo(Todo, Choice),
    PickDate(PickFor),
    Edit(Todo),
    SaveEdit,
    CancelEdit,
    Delete(Todo),
}

impl TodoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let today = Local::now().date_naive();
        let (store, watch, setup_problem) = match folder::prepare() {
            Ok(dir) => {
                let file = dir.join(folder::LIST_FILE);
                let watch = watch::start(dir, file.clone(), cc.egui_ctx.clone());
                (Store::new(file, today), Some(watch), None)
            }
            Err(problem) => (Store::new(Default::default(), today), None, Some(problem)),
        };
        TodoApp {
            store,
            watch,
            setup_problem,
            screen: Screen::Today,
            selected: None,
            add_text: String::new(),
            add_choice: Choice::Today,
            focus_add: true,
            add_focused: false,
            editing: None,
            picking: None,
            was_focused: true,
        }
    }

    fn switch_to(&mut self, screen: Screen) {
        if self.screen != screen {
            self.screen = screen;
            self.selected = None;
            self.editing = None;
        }
    }

    /// The todos on the current screen, in the order they're shown.
    fn visible(&self) -> Vec<&Todo> {
        self.store
            .screens
            .get(self.screen)
            .iter()
            .flat_map(|s| &s.rows)
            .map(|r| &self.store.todos[r.todo])
            .collect()
    }

    fn selected_todo(&self) -> Option<Todo> {
        self.selected
            .and_then(|i| self.visible().get(i).map(|t| (*t).clone()))
    }

    fn act(&mut self, action: Action) {
        let today = self.store.today;
        match action {
            Action::Select(position) => self.selected = Some(position),
            Action::Toggle(todo) => self.store.change(todo.toggle_done(today)),
            Action::MoveTo(todo, choice) => {
                let when = choice.when(today);
                self.store.change(todo.move_to(when));
                // It has moved to another place, so the selection would point at a different todo.
                self.selected = None;
            }
            Action::PickDate(target) => {
                self.picking = Some(Picking {
                    target,
                    month: today.with_day(1).expect("1st"),
                });
            }
            Action::Edit(todo) => {
                self.editing = Some(Editing {
                    title: todo.full_title(),
                    note: todo.note.join("\n"),
                    todo,
                    focus: true,
                });
            }
            Action::SaveEdit => {
                if let Some(editing) = self.editing.take() {
                    let title = editing.title.trim();
                    if title.is_empty() {
                        self.store.change(editing.todo.delete());
                    } else if title != editing.todo.full_title()
                        || editing.note.trim() != editing.todo.note.join("\n")
                    {
                        self.store.change(editing.todo.edit(title, &editing.note));
                    }
                }
            }
            Action::CancelEdit => self.editing = None,
            Action::Delete(todo) => {
                self.store.change(todo.delete());
                self.store
                    .say(format!("Deleted “{}” · ⌘Z to undo", todo.title));
                // Keep the selection in range.
                let count = self.visible().len();
                self.selected = self
                    .selected
                    .filter(|_| count > 0)
                    .map(|i| i.min(count - 1));
            }
        }
    }

    fn add(&mut self) {
        let title = self.add_text.trim();
        if title.is_empty() {
            return;
        }
        let when = self.add_choice.when(self.store.today);
        self.store.change(Document::add(title, when));
        self.add_text.clear();
        self.add_choice = Choice::Today;
    }

    /// Keyboard shortcuts.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.picking.is_some() {
            return;
        }
        let cmd_shift = Modifiers {
            shift: true,
            ..Modifiers::COMMAND
        };
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
            self.switch_to(Screen::Today);
            self.editing = None;
            self.focus_add = true;
        }
        for (key, screen) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
            .into_iter()
            .zip(Screen::ALL)
        {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
                self.switch_to(screen);
            }
        }
        // Undo works when not typing, or in the empty add field (right after adding).
        let typing = ctx.egui_wants_keyboard_input();
        if self.editing.is_none() && (!typing || (self.add_focused && self.add_text.is_empty())) {
            if ctx.input_mut(|i| i.consume_key(cmd_shift, Key::Z)) {
                self.store.redo();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.store.undo();
            }
        }
        // The rest only when not typing in a field.
        if typing || self.editing.is_some() {
            return;
        }
        let count = self.visible().len();
        if count == 0 {
            self.selected = None;
            return;
        }
        let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::ArrowDown) {
            self.selected = Some(self.selected.map_or(0, |i| (i + 1).min(count - 1)));
        }
        if pressed(Key::ArrowUp) {
            self.selected = Some(self.selected.map_or(count - 1, |i| i.saturating_sub(1)));
        }
        if pressed(Key::Escape) {
            self.selected = None;
        }
        self.selected = self.selected.map(|i| i.min(count - 1));
        let Some(todo) = self.selected_todo() else {
            return;
        };
        if pressed(Key::Space) {
            self.act(Action::Toggle(todo));
        } else if pressed(Key::Enter) {
            self.act(Action::Edit(todo));
        } else if pressed(Key::Backspace) || pressed(Key::Delete) {
            self.act(Action::Delete(todo));
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(SIDEBAR_WIDTH)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        // Room for the window buttons.
                        top: 52,
                        bottom: 12,
                    }),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for screen in Screen::ALL {
                    let count = match screen {
                        Screen::Done => 0,
                        _ => self.store.screens.open_count(screen, &self.store.todos),
                    };
                    if sidebar_item(ui, p, screen.name(), count, self.screen == screen).clicked() {
                        self.switch_to(screen);
                    }
                }
            });
    }

    /// A short message, floating at the bottom of the list.
    fn message(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((text, at)) = &self.store.message else {
            return;
        };
        let age = at.elapsed();
        if age >= MESSAGE_TIME {
            self.store.message = None;
            return;
        }
        let text = text.clone();
        ctx.request_repaint_after(MESSAGE_TIME - age);
        egui::Area::new(egui::Id::unique("message"))
            .anchor(Align2::CENTER_BOTTOM, vec2(SIDEBAR_WIDTH / 2.0, -20.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.elevated)
                    .stroke(Stroke::new(1.0, p.separator))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .shadow(ctx.global_style().visuals.popup_shadow)
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).size(13.0).color(p.text));
                    });
            });
    }

    fn main_area(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let frame = egui::Frame::new()
            .fill(p.content)
            .inner_margin(egui::Margin {
                left: 36,
                right: 24,
                top: 34,
                bottom: 0,
            });
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let width = ui.available_width().min(MAX_CONTENT_WIDTH);

            let problem = self.setup_problem.as_ref().or(self.store.problem.as_ref());
            if let Some(problem) = problem {
                ui.add_space(40.0);
                ui.label(RichText::new(problem).size(14.0).color(p.secondary));
                return;
            }

            ui.allocate_ui(vec2(width, 0.0), |ui| {
                self.header(ui, p);
                if self.screen == Screen::Today {
                    self.add_row(ui, p);
                }
            });

            if !self.store.loaded {
                ui.add_space(12.0);
                ui.label(RichText::new("Loading…").color(p.secondary));
                return;
            }

            let mut actions = Vec::new();
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_max_width(width);
                    self.sections(ui, p, &mut actions);
                    ui.add_space(32.0);
                });
            for action in actions {
                self.act(action);
            }
        });
    }

    fn header(&self, ui: &mut egui::Ui, p: &Palette) {
        let today = self.store.today;
        ui.label(
            RichText::new(self.screen.name())
                .size(26.0)
                .variation("wght", 700.0)
                .color(p.text),
        );
        if self.screen == Screen::Today {
            ui.add_space(1.0);
            ui.label(
                RichText::new(today.format("%A %-d %B").to_string())
                    .size(13.0)
                    .color(p.secondary),
            );
        }
        ui.add_space(14.0);
    }

    /// The add field: looks like a row, with a + where the circle goes.
    fn add_row(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT + 4.0), Sense::hover());
        let center = pos2(rect.left() + CIRCLE_X, rect.center().y);

        // The "when" menu on the right.
        let label = match self.add_choice {
            Choice::By(date) => format!("By {}", short_date(date, self.store.today)),
            other => other.label().to_owned(),
        };
        let label_galley =
            egui::WidgetText::from(RichText::new(label).size(13.0).color(p.secondary)).into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                TextStyle::Body,
            );
        let chip_size = vec2(label_galley.size().x + 26.0, 24.0);
        let chip_rect = Rect::from_min_size(
            pos2(
                rect.right() - chip_size.x,
                rect.center().y - chip_size.y / 2.0,
            ),
            chip_size,
        );
        let chip = ui.interact(chip_rect, ui.scope_id().with("when-chip"), Sense::click());
        if chip.hovered()
            || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&chip))
        {
            ui.painter().rect_filled(chip_rect, 6.0, p.hover);
        }
        let text_pos = pos2(
            chip_rect.left() + 8.0,
            chip_rect.center().y - label_galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, label_galley, p.secondary);
        chevron(
            ui.painter(),
            pos2(chip_rect.right() - 10.0, chip_rect.center().y),
            p.secondary,
        );

        let mut pick_date = false;
        egui::Popup::menu(&chip).show(|ui| {
            ui.set_min_width(MENU_WIDTH);
            for choice in Choice::SIMPLE {
                if menu_item(ui, choice.label(), self.add_choice == choice).clicked() {
                    self.add_choice = choice;
                    ui.close();
                }
            }
            ui.separator();
            if menu_item(ui, "By a Date…", matches!(self.add_choice, Choice::By(_))).clicked() {
                pick_date = true;
                ui.close();
            }
        });
        if pick_date {
            self.act(Action::PickDate(PickFor::Add));
        }

        // The text field.
        let field_rect = Rect::from_min_max(
            pos2(rect.left() + TEXT_X, rect.top()),
            pos2(chip_rect.left() - 8.0, rect.bottom()),
        );
        let field = ui.put(
            field_rect,
            TextEdit::singleline(&mut self.add_text)
                .frame(egui::Frame::new())
                .margin(vec2(0.0, 0.0))
                .font(FontId::proportional(14.0))
                .text_color(p.text)
                .align(Align2::LEFT_CENTER)
                .hint_text(RichText::new("New todo").color(p.tertiary))
                .desired_width(field_rect.width()),
        );
        if self.focus_add {
            field.request_focus();
            self.focus_add = false;
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.add();
            field.request_focus();
        }
        self.add_focused = field.has_focus();

        // The + and the line under the field.
        let plus = if field.has_focus() {
            p.accent
        } else {
            p.secondary
        };
        let stroke = Stroke::new(1.5, plus);
        ui.painter()
            .line_segment([center - vec2(5.5, 0.0), center + vec2(5.5, 0.0)], stroke);
        ui.painter()
            .line_segment([center - vec2(0.0, 5.5), center + vec2(0.0, 5.5)], stroke);
        let line = if field.has_focus() {
            p.accent.gamma_multiply(0.6)
        } else {
            p.separator
        };
        ui.painter().hline(
            rect.left()..=rect.right(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, line),
        );
        ui.add_space(6.0);
    }

    fn sections(&mut self, ui: &mut egui::Ui, p: &Palette, actions: &mut Vec<Action>) {
        let sections = self.store.screens.get(self.screen);
        if sections.is_empty() {
            let empty = match self.screen {
                Screen::Today => "Nothing for today.",
                Screen::Upcoming => "Nothing coming up.",
                Screen::Someday => "Nothing for someday.",
                Screen::Done => "Nothing done yet.",
            };
            ui.add_space(14.0);
            ui.label(RichText::new(empty).color(p.secondary));
            return;
        }

        let mut position = 0;
        for (n, section) in sections.iter().enumerate() {
            // The screen's own title already says "Today" or "Someday".
            let titled = !matches!(section.kind, SectionKind::Today | SectionKind::Someday);
            if n > 0 || titled {
                ui.add_space(if n == 0 { 10.0 } else { 22.0 });
            }
            if titled {
                ui.label(
                    RichText::new(&section.title)
                        .size(12.0)
                        .variation("wght", 600.0)
                        .color(p.secondary),
                );
                ui.add_space(2.0);
            }
            let count = section.rows.len();
            for (i, row) in section.rows.iter().enumerate() {
                let todo = &self.store.todos[row.todo];
                let is_editing = self
                    .editing
                    .as_ref()
                    .is_some_and(|e| e.todo.line == todo.line && e.todo.index == todo.index);
                if is_editing {
                    edit_row(ui, p, self.editing.as_mut().expect("editing"), actions);
                } else {
                    let row_state = RowState {
                        selected: self.selected == Some(position),
                        last: i + 1 == count,
                        position,
                    };
                    todo_row(ui, p, todo, row.label.as_deref(), row_state, actions);
                }
                position += 1;
            }
        }
    }

    fn date_picker(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(picking) = &mut self.picking else {
            return;
        };
        let today = self.store.today;
        let this_month = today.with_day(1).expect("1st");
        let mut picked = None;
        let mut cancel = false;

        let frame = egui::Frame::new()
            .fill(p.elevated)
            .stroke(Stroke::new(1.0, p.separator))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(16))
            .shadow(ctx.global_style().visuals.window_shadow);
        let modal = egui::Modal::new(egui::Id::unique("date-picker"))
            .frame(frame)
            .show(ctx, |ui| {
                let cell = vec2(34.0, 30.0);
                let width = cell.x * 7.0;
                ui.set_width(width);

                ui.label(
                    RichText::new("Due by")
                        .size(13.0)
                        .variation("wght", 600.0)
                        .color(p.text),
                );
                ui.add_space(8.0);

                // Month and arrows.
                let (bar, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
                let month = egui::WidgetText::from(
                    RichText::new(picking.month.format("%B %Y").to_string())
                        .size(13.5)
                        .color(p.text),
                )
                .into_galley(
                    ui,
                    Some(TextWrapMode::Extend),
                    f32::INFINITY,
                    TextStyle::Body,
                );
                ui.painter().galley(
                    pos2(bar.left() + 4.0, bar.center().y - month.size().y / 2.0),
                    month,
                    p.text,
                );
                let next_rect = Rect::from_center_size(
                    pos2(bar.right() - 12.0, bar.center().y),
                    vec2(24.0, 24.0),
                );
                let back_rect = Rect::from_center_size(
                    pos2(bar.right() - 40.0, bar.center().y),
                    vec2(24.0, 24.0),
                );
                let can_go_back = picking.month > this_month;
                if arrow_button(ui, p, back_rect, "back", -1.0, can_go_back).clicked()
                    && can_go_back
                {
                    picking.month = picking.month - Months::new(1);
                }
                if arrow_button(ui, p, next_rect, "next", 1.0, true).clicked() {
                    picking.month = picking.month + Months::new(1);
                }
                ui.add_space(6.0);

                // Weekday names.
                let (names, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
                for (i, name) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                    let center = pos2(names.left() + cell.x * (i as f32 + 0.5), names.center().y);
                    ui.painter().text(
                        center,
                        Align2::CENTER_CENTER,
                        name,
                        FontId::proportional(11.0),
                        p.tertiary,
                    );
                }

                // Days.
                let offset = picking.month.weekday().num_days_from_monday() as usize;
                let days = days_in_month(picking.month);
                let rows = (offset + days).div_ceil(7);
                let (grid, _) =
                    ui.allocate_exact_size(vec2(width, cell.y * rows as f32), Sense::hover());
                for d in 0..days {
                    let slot = offset + d;
                    let date = picking.month + chrono::Days::new(d as u64);
                    let min = pos2(
                        grid.left() + cell.x * (slot % 7) as f32,
                        grid.top() + cell.y * (slot / 7) as f32,
                    );
                    let rect = Rect::from_min_size(min, cell);
                    let enabled = date >= today;
                    let response = ui.interact(
                        rect,
                        ui.scope_id().with(("day", date)),
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let circle = Rect::from_center_size(rect.center(), vec2(28.0, 28.0));
                    if enabled && response.hovered() {
                        ui.painter().rect_filled(circle, 14.0, p.hover);
                    }
                    if date == today {
                        ui.painter().rect_stroke(
                            circle,
                            14.0,
                            Stroke::new(1.0, p.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let color = match (enabled, date == today) {
                        (false, _) => p.tertiary,
                        (true, true) => p.accent,
                        (true, false) => p.text,
                    };
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        date.day().to_string(),
                        FontId::proportional(13.0),
                        color,
                    );
                    if response.clicked() {
                        picked = Some(date);
                    }
                }

                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });

        if let Some(date) = picked {
            let picking = self.picking.take().expect("picking");
            match picking.target {
                PickFor::Add => {
                    self.add_choice = Choice::By(date);
                    self.focus_add = true;
                }
                PickFor::Move(todo) => self.act(Action::MoveTo(todo, Choice::By(date))),
            }
        } else if cancel || modal.should_close() {
            self.picking = None;
        }
    }

    /// Lets the window be moved by dragging its top edge, and zoomed by
    /// double-clicking it, as there's no title bar.
    fn title_bar_area(&self, ui: &mut egui::Ui) {
        let window = ui.ctx().content_rect();
        let strip = Rect::from_min_size(window.min, vec2(window.width(), 30.0));
        let response = ui.interact(
            strip,
            ui.scope_id().with("title-bar"),
            Sense::click_and_drag(),
        );
        if response.double_clicked() {
            let maximized = ui.input(|i| i.viewport().maximized).unwrap_or(false);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if response.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
}

impl eframe::App for TodoApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(watch) = &self.watch {
            while let Ok(loaded) = watch.loaded.try_recv() {
                self.store.loaded(loaded);
            }
            // Re-read when the window comes to the front.
            let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
            if focused && !self.was_focused {
                let _ = watch.reread.send(());
            }
            self.was_focused = focused;
        }
        // A new day starts at midnight. Checking once a minute also catches
        // waking from sleep.
        self.store.set_today(Local::now().date_naive());
        ctx.request_repaint_after(Duration::from_secs(60));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = Palette::of(ui);
        self.shortcuts(&ctx);
        self.sidebar(ui, &p);
        self.main_area(ui, &p);
        self.message(&ctx, &p);
        self.date_picker(&ctx, &p);
        self.title_bar_area(ui);
    }
}

/// Where the circle's center and the text start, from a row's left edge.
const CIRCLE_X: f32 = 12.0;
const TEXT_X: f32 = 34.0;
/// A row's height when its text fits on one line.
const ROW_HEIGHT: f32 = 34.0;
const SIDEBAR_WIDTH: f32 = 196.0;
/// Menus are this wide.
const MENU_WIDTH: f32 = 180.0;
/// The list doesn't get wider than this, so lines stay easy to read.
const MAX_CONTENT_WIDTH: f32 = 680.0;

struct RowState {
    selected: bool,
    /// The last row in its section: no line under it.
    last: bool,
    position: usize,
}

/// One todo: a circle to tick it off, its text, its label, and its note.
fn todo_row(
    ui: &mut egui::Ui,
    p: &Palette,
    todo: &Todo,
    label: Option<&str>,
    state: RowState,
    actions: &mut Vec<Action>,
) {
    let width = ui.available_width();
    let right_pad = 8.0;

    let label_text = if todo.has_problem() {
        "⚠"
    } else {
        label.unwrap_or("")
    };
    let late = label.is_some_and(|l| l.ends_with("late"));
    let label_color = if late || todo.has_problem() {
        p.danger
    } else {
        p.secondary
    };
    let label_galley =
        egui::WidgetText::from(RichText::new(label_text).size(12.5).color(label_color))
            .into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                TextStyle::Body,
            );
    let text_width = (width - TEXT_X - label_galley.size().x - right_pad - 16.0).max(80.0);

    let full_title = todo.full_title();
    let title = if full_title.is_empty() {
        "Untitled".to_owned()
    } else {
        full_title
    };
    let mut title_text = RichText::new(title).size(14.0).color(p.text);
    if todo.done {
        title_text = title_text.strikethrough().color(p.secondary);
    }
    let title_galley = egui::WidgetText::from(title_text).into_galley(
        ui,
        Some(TextWrapMode::Wrap),
        text_width,
        TextStyle::Body,
    );
    let note_galleys: Vec<_> =
        todo.note
            .iter()
            .map(|line| {
                egui::WidgetText::from(RichText::new(line).size(12.5).color(p.secondary))
                    .into_galley(ui, Some(TextWrapMode::Wrap), text_width, TextStyle::Body)
            })
            .collect();

    let line_height = title_galley.rows.first().map_or(17.0, |r| r.height());
    let title_top_pad = (ROW_HEIGHT - line_height) / 2.0;
    let notes_height: f32 = note_galleys.iter().map(|g| g.size().y).sum();
    let height = (title_top_pad * 2.0
        + title_galley.size().y
        + notes_height
        + if notes_height > 0.0 { 2.0 } else { 0.0 })
    .max(ROW_HEIGHT);

    let (rect, row) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let id = ui.scope_id().with(("row", todo.index, &todo.line));
    let circle_center = pos2(rect.left() + CIRCLE_X, rect.top() + ROW_HEIGHT / 2.0);
    let circle = ui
        .interact(
            Rect::from_center_size(circle_center, Vec2::splat(26.0)),
            id.with("circle"),
            Sense::click(),
        )
        .on_hover_text(if todo.done {
            "Mark as not done"
        } else {
            "Mark as done"
        });

    // Background.
    let highlight = if state.selected {
        Some(p.selected)
    } else if row.hovered() || row.context_menu_opened() {
        Some(p.hover)
    } else {
        None
    };
    if let Some(fill) = highlight {
        ui.painter()
            .rect_filled(rect.expand2(vec2(4.0, 0.0)), 6.0, fill);
    } else if !state.last {
        ui.painter().hline(
            (rect.left() + TEXT_X)..=rect.right(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, p.separator),
        );
    }

    // The circle.
    let radius = 8.0;
    if todo.done {
        ui.painter().circle_filled(circle_center, radius, p.accent);
        let tick = vec![
            circle_center + vec2(-3.4, 0.1),
            circle_center + vec2(-1.0, 2.6),
            circle_center + vec2(3.6, -2.4),
        ];
        ui.painter().line(tick, Stroke::new(1.6, Color32::WHITE));
    } else {
        let stroke = if circle.hovered() {
            Stroke::new(1.5, p.accent)
        } else {
            Stroke::new(1.2, p.circle)
        };
        ui.painter().circle_stroke(circle_center, radius, stroke);
    }

    // Text, label and note.
    let title_top = rect.top() + title_top_pad;
    let title_height = title_galley.size().y;
    ui.painter()
        .galley(pos2(rect.left() + TEXT_X, title_top), title_galley, p.text);
    let label_pos = pos2(
        rect.right() - right_pad - label_galley.size().x,
        rect.top() + (ROW_HEIGHT - label_galley.size().y) / 2.0,
    );
    let label_rect = Rect::from_min_size(label_pos, label_galley.size());
    ui.painter().galley(label_pos, label_galley, label_color);
    if todo.has_problem() {
        let hover = format!(
            "This line has a tag the app can't read: {}. It's kept as it is. Move the todo to fix it.",
            todo.bad_tags.join(" ")
        );
        ui.interact(label_rect, id.with("warning"), Sense::hover())
            .on_hover_text(hover);
    }
    let mut y = title_top + title_height + 1.0;
    for galley in note_galleys {
        let h = galley.size().y;
        ui.painter()
            .galley(pos2(rect.left() + TEXT_X, y), galley, p.secondary);
        y += h;
    }

    // Clicks.
    if circle.clicked() {
        actions.push(Action::Toggle(todo.clone()));
    } else if row.double_clicked() {
        actions.push(Action::Select(state.position));
        actions.push(Action::Edit(todo.clone()));
    } else if row.clicked() || row.secondary_clicked() {
        actions.push(Action::Select(state.position));
    }

    row.context_menu(|ui| {
        ui.set_min_width(MENU_WIDTH);
        let done = if todo.done {
            "Mark as Not Done"
        } else {
            "Mark as Done"
        };
        if menu_item(ui, done, false).clicked() {
            actions.push(Action::Toggle(todo.clone()));
            ui.close();
        }
        ui.menu_button("Move To", |ui| {
            ui.set_min_width(MENU_WIDTH);
            for choice in Choice::SIMPLE {
                if menu_item(ui, choice.label(), false).clicked() {
                    actions.push(Action::MoveTo(todo.clone(), choice));
                    ui.close();
                }
            }
            ui.separator();
            if menu_item(ui, "By a Date…", false).clicked() {
                actions.push(Action::PickDate(PickFor::Move(todo.clone())));
                ui.close();
            }
        });
        if menu_item(ui, "Edit", false).clicked() {
            actions.push(Action::Edit(todo.clone()));
            ui.close();
        }
        ui.separator();
        if menu_item(ui, "Delete", false).clicked() {
            actions.push(Action::Delete(todo.clone()));
            ui.close();
        }
    });
}

/// A row being edited: its text and note, in place.
fn edit_row(ui: &mut egui::Ui, p: &Palette, editing: &mut Editing, actions: &mut Vec<Action>) {
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(p.hover)
        .corner_radius(8)
        .inner_margin(egui::Margin {
            // Lines the text up with the other rows' text.
            left: (TEXT_X + 4.0) as i8,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .outer_margin(egui::Margin::symmetric(-4, 0))
        .show(ui, |ui| {
            let title = ui.add(
                TextEdit::singleline(&mut editing.title)
                    .frame(egui::Frame::new())
                    .margin(vec2(0.0, 2.0))
                    .font(FontId::proportional(14.0))
                    .text_color(p.text)
                    .hint_text(RichText::new("Todo").color(p.tertiary))
                    .desired_width(f32::INFINITY),
            );
            if editing.focus {
                title.request_focus();
                editing.focus = false;
            }
            let note = ui.add(
                TextEdit::multiline(&mut editing.note)
                    .frame(egui::Frame::new())
                    .margin(vec2(0.0, 2.0))
                    .font(FontId::proportional(12.5))
                    .text_color(p.secondary)
                    .hint_text(RichText::new("Note").color(p.tertiary))
                    .desired_rows(1)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            let mut save = false;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Return to save · Esc to cancel")
                        .size(11.5)
                        .color(p.tertiary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_button =
                        egui::Button::new(RichText::new("Save").size(13.0).color(Color32::WHITE))
                            .fill(p.accent)
                            .corner_radius(6);
                    save |= ui.add(save_button).clicked();
                    if ui
                        .add(egui::Button::new(RichText::new("Cancel").size(13.0)).frame(false))
                        .clicked()
                    {
                        actions.push(Action::CancelEdit);
                    }
                });
            });
            if title.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                save = true;
            }
            if note.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
                save = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                actions.push(Action::CancelEdit);
            } else if save {
                actions.push(Action::SaveEdit);
            }
        });
    ui.add_space(4.0);
}

/// One screen in the sidebar, with its count of open todos.
fn sidebar_item(
    ui: &mut egui::Ui,
    p: &Palette,
    name: &str,
    count: usize,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 6.0, p.selected);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let weight = if selected { 600.0 } else { 400.0 };
    let name = egui::WidgetText::from(
        RichText::new(name)
            .size(13.5)
            .variation("wght", weight)
            .color(p.text),
    )
    .into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    ui.painter().galley(
        pos2(rect.left() + 10.0, rect.center().y - name.size().y / 2.0),
        name,
        p.text,
    );
    if count > 0 {
        let count = egui::WidgetText::from(
            RichText::new(count.to_string())
                .size(12.5)
                .color(p.secondary),
        )
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        );
        let pos = pos2(
            rect.right() - 10.0 - count.size().x,
            rect.center().y - count.size().y / 2.0,
        );
        ui.painter().galley(pos, count, p.secondary);
    }
    response
}

/// A menu item, with a check mark when it's the current choice.
fn menu_item(ui: &mut egui::Ui, text: &str, checked: bool) -> egui::Response {
    let p = Palette::of(ui);
    let width = ui.available_width().min(MENU_WIDTH);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 24.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 5.0, p.selected);
    }
    if checked {
        let c = pos2(rect.left() + 12.0, rect.center().y);
        ui.painter().line(
            vec![
                c + vec2(-3.5, 0.0),
                c + vec2(-1.0, 2.6),
                c + vec2(3.5, -3.0),
            ],
            Stroke::new(1.4, p.text),
        );
    }
    let galley = egui::WidgetText::from(RichText::new(text).size(13.0).color(p.text)).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    ui.painter().galley(
        pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    response
}

/// A small downward chevron.
fn chevron(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    painter.line(
        vec![
            center + vec2(-3.0, -1.5),
            center + vec2(0.0, 1.5),
            center + vec2(3.0, -1.5),
        ],
        stroke,
    );
}

/// A round button with a left (-1) or right (+1) chevron.
fn arrow_button(
    ui: &mut egui::Ui,
    p: &Palette,
    rect: Rect,
    id: &str,
    direction: f32,
    enabled: bool,
) -> egui::Response {
    let response = ui.interact(
        rect,
        ui.scope_id().with(id),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, 12.0, p.hover);
    }
    let color = if enabled { p.text } else { p.tertiary };
    let c = rect.center();
    ui.painter().line(
        vec![
            c + vec2(-1.5 * direction, -4.0),
            c + vec2(2.0 * direction, 0.0),
            c + vec2(-1.5 * direction, 4.0),
        ],
        Stroke::new(1.4, color),
    );
    response
}

fn days_in_month(first: NaiveDate) -> usize {
    let next = first + Months::new(1);
    (next - first).num_days() as usize
}
