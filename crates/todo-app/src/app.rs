//! The window: sidebar, screens, rows, menus and shortcuts.

use std::time::Duration;

use chrono::{Datelike, Local, Months};
use eframe::egui::{
    self, Align2, Color32, FontData, FontFamily, FontId, FontInsert, FontPriority,
    InsertFontFamily, Key, Modifiers, Rect, RichText, Sense, Stroke, TextEdit, TextStyle,
    TextWrapMode, Vec2, pos2, vec2,
};
use todo_core::{Choice, Document, NaiveDate, Screen, SectionKind, Todo, day_heading, short_date};

use crate::folder;
use crate::store::Store;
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
        set_up_style(&cc.egui_ctx);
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

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let fill = ui.visuals().faint_bg_color;
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(170.0)
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(10, 14)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for screen in Screen::ALL {
                    let count = match screen {
                        Screen::Done => 0,
                        _ => self.store.screens.open_count(screen, &self.store.todos),
                    };
                    let item = sidebar_item(ui, screen.name(), count, self.screen == screen);
                    if item.clicked() {
                        self.switch_to(screen);
                    }
                }
            });
    }

    fn message(&mut self, ui: &mut egui::Ui) {
        let Some((text, at)) = &self.store.message else {
            return;
        };
        let age = at.elapsed();
        if age >= MESSAGE_TIME {
            self.store.message = None;
            return;
        }
        let text = text.clone();
        ui.ctx().request_repaint_after(MESSAGE_TIME - age);
        egui::Panel::bottom("message")
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(16, 8)),
            )
            .show(ui, |ui| {
                ui.label(text);
            });
    }

    fn main_area(&mut self, ui: &mut egui::Ui) {
        let frame =
            egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::symmetric(24, 18));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let problem = self.setup_problem.as_ref().or(self.store.problem.as_ref());
            if let Some(problem) = problem {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(problem).size(15.0)));
                return;
            }

            let today = self.store.today;
            let title = match self.screen {
                Screen::Today => format!("Today · {}", day_heading(today, today)),
                other => other.name().to_owned(),
            };
            ui.label(RichText::new(title).text_style(TextStyle::Heading).strong());
            ui.add_space(10.0);

            if self.screen == Screen::Today {
                self.add_field(ui);
                ui.add_space(10.0);
            }

            if !self.store.loaded {
                ui.weak("Loading…");
                return;
            }

            let mut actions = Vec::new();
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    self.sections(ui, &mut actions);
                });
            for action in actions {
                self.act(action);
            }
        });
    }

    fn add_field(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let menu_width = 130.0;
            let field = ui.add(
                TextEdit::singleline(&mut self.add_text)
                    .hint_text("Add a todo")
                    .margin(vec2(8.0, 6.0))
                    .desired_width(ui.available_width() - menu_width - 8.0),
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

            let label = match self.add_choice {
                Choice::By(date) => format!("By {}", short_date(date, self.store.today)),
                other => other.label().to_owned(),
            };
            let mut pick_date = false;
            ui.menu_button(format!("{label}  ▾"), |ui| {
                ui.set_min_width(140.0);
                for choice in Choice::SIMPLE {
                    if ui
                        .selectable_label(self.add_choice == choice, choice.label())
                        .clicked()
                    {
                        self.add_choice = choice;
                        ui.close();
                    }
                }
                if ui
                    .selectable_label(matches!(self.add_choice, Choice::By(_)), "By a date…")
                    .clicked()
                {
                    pick_date = true;
                    ui.close();
                }
            });
            if pick_date {
                self.act(Action::PickDate(PickFor::Add));
            }
        });
    }

    fn sections(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let sections = self.store.screens.get(self.screen);
        if sections.is_empty() {
            let empty = match self.screen {
                Screen::Today => "Nothing for today.",
                Screen::Upcoming => "Nothing coming up.",
                Screen::Someday => "Nothing for someday.",
                Screen::Done => "Nothing done yet.",
            };
            ui.add_space(6.0);
            ui.weak(empty);
            return;
        }

        let mut position = 0;
        for (n, section) in sections.iter().enumerate() {
            // The screen's own heading already says "Today" or "Someday".
            if !matches!(section.kind, SectionKind::Today | SectionKind::Someday) {
                if n > 0 {
                    ui.add_space(12.0);
                }
                ui.label(
                    RichText::new(&section.title)
                        .size(12.5)
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(2.0);
            }
            for row in &section.rows {
                let todo = &self.store.todos[row.todo];
                let is_editing = self
                    .editing
                    .as_ref()
                    .is_some_and(|e| e.todo.line == todo.line && e.todo.index == todo.index);
                if is_editing {
                    edit_row(ui, self.editing.as_mut().expect("editing"), actions);
                } else {
                    let selected = self.selected == Some(position);
                    todo_row(ui, todo, row.label.as_deref(), selected, position, actions);
                }
                position += 1;
            }
        }
    }

    fn date_picker(&mut self, ctx: &egui::Context) {
        let Some(picking) = &mut self.picking else {
            return;
        };
        let today = self.store.today;
        let this_month = today.with_day(1).expect("1st");
        let mut picked = None;
        let mut cancel = false;

        let modal = egui::Modal::new(egui::Id::unique("date-picker")).show(ctx, |ui| {
            ui.set_width(250.0);
            ui.label(RichText::new("Due by").strong());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let back = ui.add_enabled(picking.month > this_month, egui::Button::new("‹"));
                if back.clicked() {
                    picking.month = picking.month - Months::new(1);
                }
                ui.label(picking.month.format("%B %Y").to_string());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("›").clicked() {
                        picking.month = picking.month + Months::new(1);
                    }
                });
            });
            ui.add_space(4.0);
            egui::Grid::new("days").spacing([2.0, 2.0]).show(ui, |ui| {
                for name in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                    ui.vertical_centered(|ui| ui.weak(name));
                }
                ui.end_row();
                let offset = picking.month.weekday().num_days_from_monday();
                for _ in 0..offset {
                    ui.label("");
                }
                let mut column = offset;
                let mut day = picking.month;
                while day.month() == picking.month.month() {
                    let button = egui::Button::new(day.day().to_string())
                        .min_size(vec2(32.0, 26.0))
                        .selected(day == today);
                    if ui.add_enabled(day >= today, button).clicked() {
                        picked = Some(day);
                    }
                    column += 1;
                    if column == 7 {
                        ui.end_row();
                        column = 0;
                    }
                    day = day.succ_opt().expect("a next day");
                }
            });
            ui.add_space(8.0);
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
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
        self.shortcuts(&ctx);
        self.sidebar(ui);
        self.message(ui);
        self.main_area(ui);
        self.date_picker(&ctx);
    }
}

/// One todo: a circle to tick it off, its text, its label, and its note.
fn todo_row(
    ui: &mut egui::Ui,
    todo: &Todo,
    label: Option<&str>,
    selected: bool,
    position: usize,
    actions: &mut Vec<Action>,
) {
    let visuals = ui.visuals().clone();
    let width = ui.available_width();
    let pad = 8.0;
    let text_left = 38.0;

    let label_text = match (todo.has_problem(), label) {
        (true, _) => "⚠".to_owned(),
        (false, Some(label)) => label.to_owned(),
        (false, None) => String::new(),
    };
    let label_color = match label {
        Some(l) if l.ends_with("late") => visuals.warn_fg_color,
        _ => visuals.weak_text_color(),
    };
    let label_galley =
        egui::WidgetText::from(RichText::new(&label_text).size(13.0).color(label_color))
            .into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                TextStyle::Body,
            );
    let text_width = (width - text_left - label_galley.size().x - 2.0 * pad - 8.0).max(80.0);

    let title = if todo.full_title().is_empty() {
        "(no text)".to_owned()
    } else {
        todo.full_title()
    };
    let mut title_text = RichText::new(title);
    if todo.done {
        title_text = title_text.strikethrough().color(visuals.weak_text_color());
    }
    let title_galley = egui::WidgetText::from(title_text).into_galley(
        ui,
        Some(TextWrapMode::Wrap),
        text_width,
        TextStyle::Body,
    );
    let note_galleys: Vec<_> = todo
        .note
        .iter()
        .map(|line| {
            egui::WidgetText::from(
                RichText::new(line)
                    .size(12.5)
                    .color(visuals.weak_text_color()),
            )
            .into_galley(ui, Some(TextWrapMode::Wrap), text_width, TextStyle::Body)
        })
        .collect();

    let first_line = 28.0;
    let notes_height: f32 = note_galleys.iter().map(|g| g.size().y).sum();
    let height = (title_galley.size().y + 12.0).max(first_line)
        + notes_height
        + if notes_height > 0.0 { 4.0 } else { 0.0 };

    let (rect, row) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let id = ui.scope_id().with(("row", todo.index, &todo.line));
    let circle_center = pos2(rect.left() + 20.0, rect.top() + first_line / 2.0);
    let circle = ui.interact(
        Rect::from_center_size(circle_center, Vec2::splat(24.0)),
        id.with("circle"),
        Sense::click(),
    );
    let tooltip = if todo.done {
        "Mark as not done"
    } else {
        "Mark as done"
    };
    let circle = circle.on_hover_text(tooltip);

    // Background.
    if selected {
        ui.painter()
            .rect_filled(rect, 6.0, visuals.selection.bg_fill.gamma_multiply(0.35));
    } else if row.hovered() || row.context_menu_opened() {
        ui.painter().rect_filled(
            rect,
            6.0,
            visuals.widgets.hovered.weak_bg_fill.gamma_multiply(0.6),
        );
    }

    // The circle.
    let accent = visuals.selection.bg_fill;
    if todo.done {
        ui.painter().circle_filled(circle_center, 8.0, accent);
        let tick = [
            circle_center + vec2(-3.6, 0.2),
            circle_center + vec2(-1.0, 2.8),
            circle_center + vec2(3.8, -2.6),
        ];
        ui.painter()
            .line(tick.to_vec(), Stroke::new(1.6, Color32::WHITE));
    } else {
        let stroke = if circle.hovered() {
            Stroke::new(1.8, accent)
        } else {
            Stroke::new(1.3, visuals.weak_text_color())
        };
        ui.painter().circle_stroke(circle_center, 8.0, stroke);
    }

    // Text, label and note.
    let title_top =
        rect.top() + (first_line - title_galley.rows.first().map_or(16.0, |r| r.height())) / 2.0;
    ui.painter().galley(
        pos2(rect.left() + text_left, title_top),
        title_galley.clone(),
        visuals.text_color(),
    );
    let label_pos = pos2(
        rect.right() - pad - label_galley.size().x,
        rect.top() + (first_line - label_galley.size().y) / 2.0,
    );
    let label_rect = Rect::from_min_size(label_pos, label_galley.size());
    ui.painter()
        .galley(label_pos, label_galley, visuals.weak_text_color());
    if todo.has_problem() {
        let hover = format!(
            "This line has a tag the app can't read: {}. It's kept as it is. Move the todo to fix it.",
            todo.bad_tags.join(" ")
        );
        ui.interact(label_rect, id.with("warning"), Sense::hover())
            .on_hover_text(hover);
    }
    let mut y = title_top + title_galley.size().y + 2.0;
    for galley in note_galleys {
        let h = galley.size().y;
        ui.painter().galley(
            pos2(rect.left() + text_left, y),
            galley,
            visuals.weak_text_color(),
        );
        y += h;
    }

    // Clicks.
    if circle.clicked() {
        actions.push(Action::Toggle(todo.clone()));
    } else if row.double_clicked() {
        actions.push(Action::Select(position));
        actions.push(Action::Edit(todo.clone()));
    } else if row.clicked() || row.secondary_clicked() {
        actions.push(Action::Select(position));
    }

    row.context_menu(|ui| {
        ui.set_min_width(170.0);
        let done = if todo.done {
            "Mark as not done"
        } else {
            "Mark as done"
        };
        if ui.button(done).clicked() {
            actions.push(Action::Toggle(todo.clone()));
            ui.close();
        }
        ui.menu_button("Move to", |ui| {
            ui.set_min_width(140.0);
            for choice in Choice::SIMPLE {
                if ui.button(choice.label()).clicked() {
                    actions.push(Action::MoveTo(todo.clone(), choice));
                    ui.close();
                }
            }
            if ui.button("By a date…").clicked() {
                actions.push(Action::PickDate(PickFor::Move(todo.clone())));
                ui.close();
            }
        });
        if ui.button("Edit").clicked() {
            actions.push(Action::Edit(todo.clone()));
            ui.close();
        }
        ui.separator();
        if ui.button("Delete").clicked() {
            actions.push(Action::Delete(todo.clone()));
            ui.close();
        }
    });
}

/// A row being edited: its text and note.
fn edit_row(ui: &mut egui::Ui, editing: &mut Editing, actions: &mut Vec<Action>) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            let title = ui.add(
                TextEdit::singleline(&mut editing.title)
                    .hint_text("Todo")
                    .margin(vec2(6.0, 5.0))
                    .desired_width(f32::INFINITY),
            );
            if editing.focus {
                title.request_focus();
                editing.focus = false;
            }
            let note = ui.add(
                TextEdit::multiline(&mut editing.note)
                    .hint_text("Note")
                    .margin(vec2(6.0, 5.0))
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            let mut save = false;
            ui.horizontal(|ui| {
                save |= ui.button("Save").clicked();
                if ui.button("Cancel").clicked() {
                    actions.push(Action::CancelEdit);
                }
                ui.weak("Return saves · Esc cancels");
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
}

/// One screen in the sidebar, with its count of open todos.
fn sidebar_item(ui: &mut egui::Ui, name: &str, count: usize, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let visuals = ui.visuals();
    if selected {
        ui.painter()
            .rect_filled(rect, 6.0, visuals.selection.bg_fill.gamma_multiply(0.45));
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, visuals.widgets.hovered.weak_bg_fill);
    }
    let font = FontId::proportional(14.0);
    ui.painter().text(
        rect.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        font,
        visuals.text_color(),
    );
    if count > 0 {
        ui.painter().text(
            rect.right_center() - vec2(10.0, 0.0),
            Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(13.0),
            visuals.weak_text_color(),
        );
    }
    response
}

/// The Mac's system font, a little more room, and Mac-like sizes.
fn set_up_style(ctx: &egui::Context) {
    match std::fs::read("/System/Library/Fonts/SFNS.ttf") {
        Ok(bytes) => ctx.add_font(FontInsert::new(
            "SF",
            FontData::from_owned(bytes),
            vec![InsertFontFamily {
                family: FontFamily::Proportional,
                priority: FontPriority::Highest,
            }],
        )),
        Err(e) => eprintln!("Using egui's own font, as the system font couldn't be read: {e}"),
    }
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.5));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(22.0));
        style.spacing.item_spacing = vec2(8.0, 4.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
        style.interaction.selectable_labels = false;
    });
}
