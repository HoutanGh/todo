//! The window: sidebar, screens, rows, menus and shortcuts.

use std::time::Duration;

use chrono::{Datelike, Local, Months, Timelike};
use eframe::egui::{
    self, Align2, Color32, FontId, Key, Modifiers, Rect, RichText, Sense, Stroke, TextEdit,
    TextStyle, TextWrapMode, UiBuilder, Vec2, pos2, vec2,
};
use todo_core::{
    Change, Choice, Document, NaiveDate, Place, Screen, SectionKind, Slot, Todo, When, clock,
    short_date, split_typed_slot, typed_slot,
};

use crate::folder;
use crate::settings::Settings;
use crate::store::Store;
use crate::theme::{self, Appearance, Look, Palette, ThemeName, Tone};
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
    /// The Set Time box.
    timing: Option<Timing>,
    /// The todo being dragged to a new place.
    drag: Option<Drag>,
    /// Where each row was drawn this frame, for dragging.
    spots: Vec<Spot>,
    /// Show times as 9:00 AM rather than 9:00, as the Mac is set.
    twelve_hour: bool,
    was_focused: bool,
    /// Theme, tone and the sidebar, saved between launches.
    settings: Settings,
    /// The Settings box is open.
    settings_open: bool,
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

/// The Set Time box, for a time that isn't one of today's blocks.
struct Timing {
    todo: Todo,
    text: String,
    /// The text couldn't be read as a time.
    error: bool,
    focus: bool,
}

/// A todo being dragged, and where it came from.
#[derive(Clone)]
struct Drag {
    todo: Todo,
    kind: SectionKind,
    position: usize,
}

/// A row as drawn this frame.
struct Spot {
    rect: Rect,
    kind: SectionKind,
    todo: Todo,
    position: usize,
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
    SetTime(Todo, Option<Slot>),
    AskTime(Todo),
    StartDrag(Drag),
    /// A move worked out from a drag.
    Change(Change),
}

impl TodoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        theme::install(&cc.egui_ctx, settings.look);
        let now = Local::now().naive_local();
        let (store, watch, setup_problem) = match folder::prepare() {
            Ok(dir) => {
                let file = dir.join(folder::LIST_FILE);
                let watch = watch::start(dir, file.clone(), cc.egui_ctx.clone());
                (Store::new(file, now), Some(watch), None)
            }
            Err(problem) => (Store::new(Default::default(), now), None, Some(problem)),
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
            timing: None,
            drag: None,
            spots: Vec::new(),
            twelve_hour: theme::uses_12_hour(),
            was_focused: true,
            settings,
            settings_open: false,
        }
    }

    /// Opens a tag's page.
    fn open_tag(&mut self, tag: String) {
        if self.store.filter.as_ref() != Some(&tag) {
            self.store.set_filter(Some(tag));
            self.selected = None;
            self.editing = None;
        }
    }

    fn switch_to(&mut self, screen: Screen) {
        if self.screen != screen || self.store.filter.is_some() {
            self.screen = screen;
            self.store.set_filter(None);
            self.selected = None;
            self.editing = None;
        }
    }

    /// Today is showing (not a tag's page).
    fn on_today(&self) -> bool {
        self.screen == Screen::Today && self.store.filter.is_none()
    }

    /// The sections showing: the screen's, or the tag page's.
    fn shown(&self) -> &[todo_core::Section] {
        match self.store.filter {
            Some(_) => &self.store.tag_page,
            None => self.store.screens.get(self.screen),
        }
    }

    /// The todos on the current screen, in the order they're shown.
    fn visible(&self) -> Vec<&Todo> {
        self.shown()
            .iter()
            .flat_map(|s| &s.rows)
            .map(|r| &self.store.todos[r.todo])
            .collect()
    }

    fn selected_todo(&self) -> Option<Todo> {
        self.selected
            .and_then(|i| self.visible().get(i).map(|t| (*t).clone()))
    }

    /// The todos just before and after a row, in the same section.
    fn neighbours(&self, position: usize) -> (Option<Todo>, Option<Todo>) {
        let mut start = 0;
        for section in self.shown() {
            let end = start + section.rows.len();
            if (start..end).contains(&position) {
                let at = |i: usize| Some(self.store.todos[section.rows[i].todo].clone());
                let i = position - start;
                let before = if i > 0 { at(i - 1) } else { None };
                let after = if i + 1 < section.rows.len() {
                    at(i + 1)
                } else {
                    None
                };
                return (before, after);
            }
            start = end;
        }
        (None, None)
    }

    /// Moves the selected todo up or down within its section (⌥⌘↑ and ⌥⌘↓).
    fn move_selected(&mut self, up: bool) {
        let (Some(position), Some(todo)) = (self.selected, self.selected_todo()) else {
            return;
        };
        let (before, after) = self.neighbours(position);
        let (change, position) = if up {
            (
                before.map(|b| todo.place(Place::before(&b))),
                position.wrapping_sub(1),
            )
        } else {
            (after.map(|a| todo.place(Place::after(&a))), position + 1)
        };
        if let Some(change) = change {
            self.store.change(change);
            self.selected = Some(position);
        }
    }

    /// Today's blocks of time, earliest first.
    fn todays_blocks(&self) -> Vec<Slot> {
        self.store
            .screens
            .today
            .iter()
            .filter_map(|s| match s.kind {
                SectionKind::Block(slot) => Some(slot),
                _ => None,
            })
            .collect()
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
            Action::SetTime(todo, at) => {
                self.store.change(todo.set_time(at, today));
                self.selected = None;
            }
            Action::AskTime(todo) => {
                let text = todo
                    .at
                    .map(|slot| typing_form(slot, self.twelve_hour))
                    .unwrap_or_default();
                self.timing = Some(Timing {
                    todo,
                    text,
                    error: false,
                    focus: true,
                });
            }
            Action::StartDrag(drag) => {
                self.drag = Some(drag);
                self.editing = None;
            }
            Action::Change(change) => {
                self.store.change(change);
                self.selected = None;
            }
            Action::Delete(todo) => {
                self.store.change(todo.delete());
                self.store
                    .say(format!("Deleted “{}” · ⌘Z to undo", todo.plain_title()));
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
        let mut text = self.add_text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        // While only one tag's todos show, a new todo gets that tag.
        if let Some(tag) = &self.store.filter
            && !text
                .split_whitespace()
                .any(|w| todo_core::tag_name(w).as_ref() == Some(tag))
        {
            text.push_str(" #");
            text.push_str(tag);
        }
        let text = text.as_str();
        let today = self.store.today;
        let change = match split_typed_slot(text) {
            // "9-11 Reply to Sam": a time means a day, today unless tomorrow was picked.
            Some((slot, title)) => {
                let day = match self.add_choice.when(today) {
                    Some(When::Day(day)) => day,
                    _ => today,
                };
                Document::add(&title, Some(When::Day(day)), Some(slot))
            }
            None => Document::add(text, self.add_choice.when(today), None),
        };
        self.store.change(change);
        self.add_text.clear();
        self.add_choice = Choice::Today;
    }

    /// Keyboard shortcuts.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.picking.is_some() || self.timing.is_some() || self.settings_open {
            return;
        }
        let cmd_shift = Modifiers {
            shift: true,
            ..Modifiers::COMMAND
        };
        // ⌃⌘S shows or hides the sidebar, as in Apple's apps; ⌘, opens Settings.
        let ctrl_cmd = Modifiers {
            ctrl: true,
            ..Modifiers::COMMAND
        };
        if ctx.input_mut(|i| i.consume_key(ctrl_cmd, Key::S)) {
            self.toggle_sidebar();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Comma)) {
            self.settings_open = true;
            return;
        }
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
        // ⌥⌘↑ and ⌥⌘↓ move the selected todo; Done is in date order, so not there.
        let move_keys = Modifiers {
            alt: true,
            ..Modifiers::COMMAND
        };
        let up = ctx.input_mut(|i| i.consume_key(move_keys, Key::ArrowUp));
        let down = ctx.input_mut(|i| i.consume_key(move_keys, Key::ArrowDown));
        if (up || down) && self.screen != Screen::Done && self.store.filter.is_none() {
            self.move_selected(up);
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

    fn toggle_sidebar(&mut self) {
        self.settings.sidebar = !self.settings.sidebar;
        self.settings.save();
    }

    fn set_look(&mut self, ctx: &egui::Context, look: Look) {
        if self.settings.look != look {
            self.settings.look = look;
            theme::set_look(ctx, look);
            self.settings.save();
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut shown = self.settings.sidebar;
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
            .show_collapsible(ui, &mut shown, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for screen in Screen::ALL {
                    let count = match screen {
                        Screen::Done => 0,
                        _ => self.store.screens.open_count(screen, &self.store.todos),
                    };
                    let chosen = self.screen == screen && self.store.filter.is_none();
                    if sidebar_item(ui, p, screen.name(), count, chosen).clicked() {
                        self.switch_to(screen);
                    }
                }
                // Tags: click one to see only its todos, click it again for all.
                let mut tags = self.store.tags.clone();
                if let Some(tag) = &self.store.filter
                    && !tags.contains(tag)
                {
                    tags.push(tag.clone());
                }
                if !tags.is_empty() {
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Tags").size(11.5).color(p.secondary));
                    });
                    ui.add_space(2.0);
                }
                for tag in tags {
                    let count = self
                        .store
                        .todos
                        .iter()
                        .filter(|t| !t.done && t.has_tag(&tag))
                        .count();
                    let chosen = self.store.filter.as_ref() == Some(&tag);
                    if sidebar_item(ui, p, &format!("#{tag}"), count, chosen).clicked() {
                        self.open_tag(tag);
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if sidebar_item(ui, p, "Settings", 0, self.settings_open).clicked() {
                        self.settings_open = true;
                    }
                });
            });
    }

    /// The button beside the window buttons that shows or hides the sidebar.
    fn sidebar_button(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let window = ui.ctx().content_rect();
        let rect = Rect::from_center_size(window.min + vec2(94.0, 16.0), vec2(28.0, 24.0));
        let response = ui
            .interact(rect, ui.scope_id().with("sidebar-button"), Sense::click())
            .on_hover_text(if self.settings.sidebar {
                "Hide Sidebar (⌃⌘S)"
            } else {
                "Show Sidebar (⌃⌘S)"
            });
        if response.hovered() {
            ui.painter().rect_filled(rect, 6.0, p.hover);
        }
        // A window outline with the sidebar's edge in it.
        let icon = Rect::from_center_size(rect.center(), vec2(17.0, 13.0));
        let stroke = Stroke::new(1.3, p.secondary);
        ui.painter()
            .rect_stroke(icon, 3.0, stroke, egui::StrokeKind::Inside);
        let edge = icon.left() + 6.0;
        ui.painter()
            .vline(edge, (icon.top() + 1.0)..=(icon.bottom() - 1.0), stroke);
        if response.clicked() {
            self.toggle_sidebar();
        }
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
        let sidebar_shift = if self.settings.sidebar {
            SIDEBAR_WIDTH / 2.0
        } else {
            0.0
        };
        egui::Area::new(egui::Id::unique("message"))
            .anchor(Align2::CENTER_BOTTOM, vec2(sidebar_shift, -20.0))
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
                left: 32,
                right: 28,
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
                // A tag's page has the add field too; new todos get the tag.
                let on_today = self.on_today() || self.store.filter.is_some();
                // On Today the add field sits on the right of the title, when
                // there's room; otherwise under it, in line with the rows.
                let beside = on_today && width >= WIDE_HEADER;
                let title = self.header(ui, p, if beside { 10.0 } else { 14.0 });
                if beside {
                    // It takes the room right of the title and date, so it
                    // grows and shrinks as the sidebar hides and shows.
                    let add_width = (width - title.width() - 48.0).clamp(240.0, ADD_WIDTH);
                    let height = ROW_HEIGHT + 4.0;
                    let rect = Rect::from_min_size(
                        pos2(
                            title.left() + width - add_width,
                            title.center().y - height / 2.0,
                        ),
                        vec2(add_width, height),
                    );
                    let mut child = ui.new_child(
                        UiBuilder::new()
                            .max_rect(rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    self.add_row(&mut child, p);
                } else if on_today {
                    indented(ui, GUTTER, |ui| self.add_row(ui, p));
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
                    self.drag_and_drop(ui, p, &mut actions);
                    ui.add_space(32.0);
                });
            for action in actions {
                self.act(action);
            }
        });
    }

    /// The screen's title, and today's date under "Today". Returns the area
    /// they take up.
    fn header(&self, ui: &mut egui::Ui, p: &Palette, space_after: f32) -> Rect {
        let today = self.store.today;
        let name = match &self.store.filter {
            Some(tag) => format!("#{tag}"),
            None => self.screen.name().to_owned(),
        };
        let mut rect = ui
            .label(
                RichText::new(name)
                    .size(26.0)
                    .variation("wght", 700.0)
                    .color(p.text),
            )
            .rect;
        let subtitle = match &self.store.filter {
            Some(tag) => {
                let open = self
                    .store
                    .todos
                    .iter()
                    .filter(|t| !t.done && t.has_tag(tag))
                    .count();
                Some(match open {
                    1 => "1 to do".to_owned(),
                    n => format!("{n} to do"),
                })
            }
            None if self.screen == Screen::Today => Some(today.format("%A %-d %B").to_string()),
            None => None,
        };
        if let Some(subtitle) = subtitle {
            ui.add_space(1.0);
            rect = rect.union(
                ui.label(RichText::new(subtitle).size(13.0).color(p.secondary))
                    .rect,
            );
        }
        ui.add_space(space_after);
        rect
    }

    /// The add field: looks like a row, with a + where the circle goes.
    fn add_row(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT + 4.0), Sense::hover());
        let center = pos2(rect.left() + CIRCLE_X, rect.center().y);

        // The "when" menu on the right. A time typed at the start shows here.
        let typed = split_typed_slot(&self.add_text).map(|(slot, _)| slot);
        let label = match (typed, self.add_choice) {
            (Some(slot), Choice::Tomorrow) => {
                format!("Tomorrow · {}", slot.label(self.twelve_hour))
            }
            (Some(slot), _) => format!("Today · {}", slot.label(self.twelve_hour)),
            (None, Choice::By(date)) => format!("By {}", short_date(date, self.store.today)),
            (None, other) => other.label().to_owned(),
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

    /// Settings: the theme and the accent tone. Changes show straight away.
    fn settings_box(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.settings_open {
            return;
        }
        let dark = ctx.global_style().visuals.dark_mode;
        let system = theme::system_accent(ctx);
        let mut look = self.settings.look;
        let mut done = false;
        let frame = egui::Frame::new()
            .fill(p.elevated)
            .stroke(Stroke::new(1.0, p.separator))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(18))
            .shadow(ctx.global_style().visuals.window_shadow);
        let modal = egui::Modal::new(egui::Id::unique("settings-box"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(SETTINGS_WIDTH);
                ui.label(
                    RichText::new("Settings")
                        .size(15.0)
                        .variation("wght", 600.0)
                        .color(p.text),
                );
                ui.add_space(14.0);
                settings_label(ui, p, "Appearance");
                if let Some(appearance) = segmented(
                    ui,
                    p,
                    &Appearance::ALL.map(Appearance::name),
                    Appearance::ALL
                        .iter()
                        .position(|a| *a == look.appearance)
                        .unwrap_or(0),
                ) {
                    look.appearance = Appearance::ALL[appearance];
                }
                ui.add_space(16.0);
                settings_label(ui, p, "Theme");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for name in ThemeName::ALL {
                        let option = Look {
                            theme: name,
                            ..look
                        };
                        let colors = Palette::new(dark, option, system);
                        if theme_swatch(ui, p, &colors, name.name(), look.theme == name).clicked() {
                            look = option;
                        }
                    }
                });
                ui.add_space(16.0);
                settings_label(ui, p, "Tone");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for tone in Tone::ALL {
                        let color = Palette::new(dark, Look { tone, ..look }, system).accent;
                        if tone_swatch(ui, p, color, tone.name(), look.tone == tone).clicked() {
                            look.tone = tone;
                        }
                    }
                });
                ui.add_space(18.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let button =
                        egui::Button::new(RichText::new("Done").size(13.0).color(p.on_accent))
                            .fill(p.accent)
                            .corner_radius(6);
                    done = ui.add(button).clicked();
                });
            });
        self.set_look(ctx, look);
        if done || modal.should_close() {
            self.settings_open = false;
        }
    }

    fn sections(&mut self, ui: &mut egui::Ui, p: &Palette, actions: &mut Vec<Action>) {
        self.spots.clear();
        let on_today = self.on_today();
        let tag_page = self.store.filter.is_some();
        // Today has a time column on the left.
        let indent = if on_today { GUTTER } else { 0.0 };
        // Borrows only the store, so rows can still change the rest.
        let sections = match self.store.filter {
            Some(_) => &self.store.tag_page[..],
            None => self.store.screens.get(self.screen),
        };
        if sections.is_empty() {
            let empty = match self.screen {
                _ if tag_page => "Nothing with this tag.",
                Screen::Today => "Nothing for today.",
                Screen::Upcoming => "Nothing coming up.",
                Screen::Someday => "Nothing for someday.",
                Screen::Done => "Nothing done yet.",
            };
            ui.add_space(14.0);
            indented(ui, indent, |ui| {
                ui.label(RichText::new(empty).color(p.secondary));
            });
            return;
        }

        let blocks = self.todays_blocks();
        let now = self.store.time;
        let now_line = if on_today {
            now_line_at(sections, now)
        } else {
            None
        };
        let cx = RowCx {
            blocks: &blocks,
            twelve_hour: self.twelve_hour,
            draggable: self.screen != Screen::Done && !tag_page,
            filter: self.store.filter.as_deref(),
        };

        let mut position = 0;
        for (n, section) in sections.iter().enumerate() {
            if on_today {
                ui.add_space(if n == 0 { 4.0 } else { 14.0 });
                if now_line == Some(n) {
                    self.now_line(ui, p);
                    ui.add_space(10.0);
                }
            } else {
                // The screen's own title already says "Someday".
                let titled = section.kind != SectionKind::Someday || tag_page;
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
            }

            let count = section.rows.len();
            let rows =
                indented(ui, indent, |ui| {
                    for (i, row) in section.rows.iter().enumerate() {
                        let todo = &self.store.todos[row.todo];
                        let is_editing = self.editing.as_ref().is_some_and(|e| {
                            e.todo.line == todo.line && e.todo.index == todo.index
                        });
                        if is_editing {
                            edit_row(ui, p, self.editing.as_mut().expect("editing"), actions);
                            position += 1;
                            continue;
                        }
                        // On a later day, a todo's time is its label.
                        let label = row.label.clone().or_else(|| match section.kind {
                            SectionKind::Day(_) => todo.at.map(|slot| slot.label(cx.twelve_hour)),
                            _ => None,
                        });
                        let dragged = self.drag.as_ref().is_some_and(|d| {
                            d.todo.line == todo.line && d.todo.index == todo.index
                        });
                        let state = RowState {
                            selected: self.selected == Some(position),
                            last: i + 1 == count,
                            position,
                        };
                        let response = ui
                            .scope(|ui| {
                                if dragged {
                                    ui.set_opacity(0.35);
                                }
                                todo_row(ui, p, todo, label.as_deref(), state, &cx, actions)
                            })
                            .inner;
                        if cx.draggable && response.drag_started() {
                            actions.push(Action::StartDrag(Drag {
                                todo: todo.clone(),
                                kind: section.kind,
                                position,
                            }));
                        }
                        self.spots.push(Spot {
                            rect: response.rect,
                            kind: section.kind,
                            todo: todo.clone(),
                            position,
                        });
                        position += 1;
                    }
                    // Room under the block's last todo for its end time.
                    if let SectionKind::Block(Slot { end: Some(_), .. }) = section.kind {
                        ui.add_space(14.0);
                    }
                });
            if on_today {
                time_column(
                    ui,
                    p,
                    section.kind,
                    &section.title,
                    rows,
                    now,
                    cx.twelve_hour,
                );
            }
        }
        if now_line == Some(sections.len()) {
            ui.add_space(14.0);
            self.now_line(ui, p);
        }
    }

    /// A line across the list at the time now, between blocks of time.
    fn now_line(&self, ui: &mut egui::Ui, p: &Palette) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
        let y = rect.center().y;
        let painter = ui.painter();
        painter.text(
            pos2(rect.left() + GUTTER - 18.0, y),
            Align2::RIGHT_CENTER,
            clock(self.store.time, self.twelve_hour),
            FontId::proportional(12.0),
            p.accent,
        );
        let x = rect.left() + GUTTER - 10.0;
        painter.circle_filled(pos2(x, y), 3.5, p.accent);
        painter.hline(x..=rect.right(), y, Stroke::new(1.0, p.accent));
    }

    /// While a todo is being dragged: shows where it would go, and moves it
    /// there when it's let go.
    fn drag_and_drop(&mut self, ui: &mut egui::Ui, p: &Palette, actions: &mut Vec<Action>) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let (pointer, released, down, escape) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
                i.key_pressed(Key::Escape),
            )
        });
        if escape {
            self.drag = None;
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let target = pointer
            .filter(|at| ui.clip_rect().contains(*at))
            .and_then(|at| self.drop_target(at, &drag));

        if let Some((i, before)) = target {
            let rect = self.spots[i].rect;
            // Halfway into the gap between rows.
            let y = if before {
                rect.top() - 2.0
            } else {
                rect.bottom() + 2.0
            };
            let left = rect.left() + 2.0;
            let painter = ui.painter();
            painter.circle_stroke(pos2(left + 3.0, y), 3.0, Stroke::new(1.5, p.accent));
            painter.hline((left + 6.0)..=rect.right(), y, Stroke::new(2.0, p.accent));
        }
        if let Some(at) = pointer {
            egui::Area::new(egui::Id::unique("dragged-todo"))
                .order(egui::Order::Tooltip)
                .fixed_pos(at + vec2(14.0, -12.0))
                .interactable(false)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(p.elevated)
                        .stroke(Stroke::new(1.0, p.separator))
                        .corner_radius(6)
                        .inner_margin(egui::Margin::symmetric(10, 5))
                        .shadow(ui.style().visuals.popup_shadow)
                        .show(ui, |ui| {
                            ui.label(RichText::new(drag.todo.plain_title()).size(13.0).color(p.text));
                        });
                });
        }

        if released || !down {
            if released && let Some((i, before)) = target {
                actions.push(Action::Change(self.drop_change(&drag, i, before)));
            }
            self.drag = None;
        }
    }

    /// The row nearest the pointer that the dragged todo can go next to, and
    /// whether it goes before it. It can be reordered within its section, and
    /// on Today it can also go into any block of time, or Anytime.
    fn drop_target(&self, at: egui::Pos2, drag: &Drag) -> Option<(usize, bool)> {
        let allowed = |kind: SectionKind| {
            kind == drag.kind
                || (self.screen == Screen::Today
                    && matches!(kind, SectionKind::Block(_) | SectionKind::Anytime))
        };
        let distance = |rect: Rect| {
            if at.y < rect.top() {
                rect.top() - at.y
            } else {
                (at.y - rect.bottom()).max(0.0)
            }
        };
        let (i, spot) = self
            .spots
            .iter()
            .enumerate()
            .filter(|(_, s)| allowed(s.kind))
            .min_by(|(_, a), (_, b)| distance(a.rect).total_cmp(&distance(b.rect)))?;
        let before = at.y < spot.rect.center().y;
        // Next to where it already is changes nothing.
        let same_place = spot.position == drag.position
            || (spot.kind == drag.kind
                && ((before && spot.position == drag.position + 1)
                    || (!before && spot.position + 1 == drag.position)));
        (!same_place).then_some((i, before))
    }

    fn drop_change(&self, drag: &Drag, target: usize, before: bool) -> Change {
        let spot = &self.spots[target];
        let place = if before {
            Place::before(&spot.todo)
        } else {
            Place::after(&spot.todo)
        };
        if spot.kind == drag.kind {
            drag.todo.place(place)
        } else {
            let at = match spot.kind {
                SectionKind::Block(slot) => Some(slot),
                _ => None,
            };
            drag.todo.set_time_and_place(at, self.store.today, place)
        }
    }

    /// The Set Time box, for typing a time or block of time.
    fn time_box(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(timing) = &mut self.timing else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        let frame = egui::Frame::new()
            .fill(p.elevated)
            .stroke(Stroke::new(1.0, p.separator))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(16))
            .shadow(ctx.global_style().visuals.window_shadow);
        let modal = egui::Modal::new(egui::Id::unique("time-box"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(260.0);
                ui.label(
                    RichText::new("Set Time")
                        .size(13.0)
                        .variation("wght", 600.0)
                        .color(p.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(timing.todo.plain_title())
                        .size(12.5)
                        .color(p.secondary),
                );
                ui.add_space(10.0);
                let field = ui.add(
                    TextEdit::singleline(&mut timing.text)
                        .frame(
                            egui::Frame::new()
                                .fill(p.hover)
                                .corner_radius(6)
                                .inner_margin(egui::Margin::symmetric(8, 6)),
                        )
                        .font(FontId::proportional(14.0))
                        .text_color(p.text)
                        .hint_text(RichText::new("9:00, or 9:00–11:00").color(p.tertiary))
                        .desired_width(f32::INFINITY),
                );
                if timing.focus {
                    field.request_focus();
                    timing.focus = false;
                }
                if field.changed() {
                    timing.error = false;
                }
                if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    save = true;
                }
                ui.add_space(6.0);
                let (hint, color) = if timing.error {
                    ("Try a time like 9:00, or a block like 9:00–11:00", p.danger)
                } else {
                    ("Return to set · Esc to cancel", p.tertiary)
                };
                ui.label(RichText::new(hint).size(11.5).color(color));
                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let set = egui::Button::new(RichText::new("Set").size(13.0).color(p.on_accent))
                        .fill(p.accent)
                        .corner_radius(6);
                    save |= ui.add(set).clicked();
                    if ui
                        .add(egui::Button::new(RichText::new("Cancel").size(13.0)).frame(false))
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });

        if save {
            match typed_slot(&timing.text) {
                Some(slot) => {
                    let timing = self.timing.take().expect("timing");
                    self.act(Action::SetTime(timing.todo, Some(slot)));
                }
                None => {
                    timing.error = true;
                    timing.focus = true;
                }
            }
        } else if cancel || modal.should_close() {
            self.timing = None;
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
        // Blocks end and a new day starts at midnight. Checking at each new
        // minute also catches waking from sleep.
        let now = Local::now().naive_local();
        self.store.set_now(now);
        ctx.request_repaint_after(Duration::from_secs(60 - now.second() as u64));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = Palette::of(ui);
        self.shortcuts(&ctx);
        self.sidebar(ui, &p);
        self.main_area(ui, &p);
        self.message(&ctx, &p);
        self.date_picker(&ctx, &p);
        self.time_box(&ctx, &p);
        self.settings_box(&ctx, &p);
        self.title_bar_area(ui);
        self.sidebar_button(ui, &p);
    }
}

/// Where the circle's center and the text start, from a row's left edge.
const CIRCLE_X: f32 = 12.0;
const TEXT_X: f32 = 34.0;
/// A row's height when its text fits on one line.
const ROW_HEIGHT: f32 = 34.0;
const SIDEBAR_WIDTH: f32 = 196.0;
/// Today's time column: times and section names right-aligned in it, with a
/// block's line near its right edge.
const GUTTER: f32 = 76.0;
/// Menus are this wide.
const MENU_WIDTH: f32 = 180.0;
/// The list doesn't get wider than this, so lines stay easy to read.
const MAX_CONTENT_WIDTH: f32 = 960.0;
/// From this width, Today's add field sits beside the title.
const WIDE_HEADER: f32 = 560.0;
/// The add field's widest, beside the title.
const ADD_WIDTH: f32 = 600.0;
const SETTINGS_WIDTH: f32 = 340.0;

struct RowState {
    selected: bool,
    /// The last row in its section: no line under it.
    last: bool,
    position: usize,
}

/// What every row on a screen needs to know.
struct RowCx<'a> {
    /// Today's blocks of time, for the Time menu.
    blocks: &'a [Slot],
    twelve_hour: bool,
    /// Rows can be dragged to reorder them (not on Done).
    draggable: bool,
    /// The tag being filtered on, which rows don't need to repeat.
    filter: Option<&'a str>,
}

/// Lays out `add` with space on its left, and returns the rect it used.
fn indented(ui: &mut egui::Ui, indent: f32, add: impl FnOnce(&mut egui::Ui)) -> Rect {
    ui.horizontal_top(|ui| {
        ui.add_space(indent);
        ui.vertical(add).response.rect
    })
    .inner
}

/// Where the now line goes among Today's sections: before the next block, or
/// after the last. None when there are no blocks, or one is on now (it shows
/// a dot on its line instead).
fn now_line_at(sections: &[todo_core::Section], now: chrono::NaiveTime) -> Option<usize> {
    let blocks: Vec<(usize, Slot)> = sections
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s.kind {
            SectionKind::Block(slot) => Some((i, slot)),
            _ => None,
        })
        .collect();
    if blocks
        .iter()
        .any(|(_, slot)| slot.start <= now && now < slot.over_at())
    {
        return None;
    }
    blocks
        .iter()
        .find(|(_, slot)| slot.start > now)
        .map(|(i, _)| *i)
        .or_else(|| blocks.last().map(|(i, _)| i + 1))
}

/// Today's time column beside a section: a block's start and end with a line
/// between, or the section's name.
fn time_column(
    ui: &egui::Ui,
    p: &Palette,
    kind: SectionKind,
    title: &str,
    rows: Rect,
    now: chrono::NaiveTime,
    twelve_hour: bool,
) {
    let painter = ui.painter();
    let left = rows.left() - GUTTER;
    let text_x = left + GUTTER - 18.0;
    let line_x = left + GUTTER - 10.0;
    let first_y = rows.top() + ROW_HEIGHT / 2.0;
    let font = FontId::proportional(12.0);
    let SectionKind::Block(slot) = kind else {
        painter.text(
            pos2(text_x, first_y),
            Align2::RIGHT_CENTER,
            title,
            font,
            p.secondary,
        );
        return;
    };
    let over = slot.over_at() <= now;
    let on_now = slot.start <= now && !over;
    let color = if over {
        p.tertiary
    } else if on_now {
        p.text
    } else {
        p.secondary
    };
    painter.text(
        pos2(text_x, first_y),
        Align2::RIGHT_CENTER,
        clock(slot.start, twelve_hour),
        font.clone(),
        color,
    );
    if let Some(end) = slot.end {
        painter.text(
            pos2(text_x, rows.bottom() - 8.0),
            Align2::RIGHT_CENTER,
            clock(end, twelve_hour),
            font,
            color,
        );
    }
    let (top, bottom) = (rows.top() + 6.0, rows.bottom() - 6.0);
    let line = if on_now {
        p.accent
    } else if over {
        p.separator
    } else {
        p.circle.gamma_multiply(0.5)
    };
    painter.line_segment(
        [pos2(line_x, top), pos2(line_x, bottom)],
        Stroke::new(2.0, line),
    );
    if on_now {
        // A dot on the line where now is.
        let length = slot
            .over_at()
            .signed_duration_since(slot.start)
            .num_seconds();
        let gone = now.signed_duration_since(slot.start).num_seconds();
        let y = top + (bottom - top) * (gone as f32 / length.max(1) as f32).clamp(0.0, 1.0);
        painter.circle_filled(pos2(line_x, y), 5.0, p.content);
        painter.circle_filled(pos2(line_x, y), 3.5, p.accent);
    }
}

/// A slot written so the Set Time box can read it back: "9:00-11:00", or
/// "9:00am-11:00am" on a 12-hour Mac.
fn typing_form(slot: Slot, twelve_hour: bool) -> String {
    let one = |time: chrono::NaiveTime| {
        if twelve_hour {
            clock(time, true).replace(' ', "").to_lowercase()
        } else {
            clock(time, false)
        }
    };
    match slot.end {
        Some(end) => format!("{}-{}", one(slot.start), one(end)),
        None => one(slot.start),
    }
}

/// One todo: a circle to tick it off, its text, its label, and its note.
fn todo_row(
    ui: &mut egui::Ui,
    p: &Palette,
    todo: &Todo,
    label: Option<&str>,
    state: RowState,
    cx: &RowCx,
    actions: &mut Vec<Action>,
) -> egui::Response {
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
    // Its tags, in a quieter colour, before the label.
    let tags: Vec<String> = todo
        .tags()
        .into_iter()
        .filter(|t| Some(t.as_str()) != cx.filter)
        .map(|t| format!("#{t}"))
        .collect();
    let mut label_job = egui::text::LayoutJob::default();
    let font = FontId::proportional(12.5);
    if !tags.is_empty() {
        label_job.append(
            &tags.join(" "),
            0.0,
            egui::TextFormat::simple(font.clone(), p.secondary),
        );
    }
    if !label_text.is_empty() {
        label_job.append(
            label_text,
            if tags.is_empty() { 0.0 } else { 10.0 },
            egui::TextFormat::simple(font, label_color),
        );
    }
    let label_galley = ui.fonts_mut(|f| f.layout_job(label_job));
    let text_width = (width - TEXT_X - label_galley.size().x - right_pad - 16.0).max(80.0);

    let full_title = todo.plain_title();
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

    let sense = if cx.draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let (rect, row) = ui.allocate_exact_size(vec2(width, height), sense);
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
        ui.painter().line(tick, Stroke::new(1.6, p.on_accent));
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
        ui.menu_button("Time", |ui| {
            ui.set_min_width(MENU_WIDTH);
            for slot in cx.blocks {
                if menu_item(ui, &slot.label(cx.twelve_hour), todo.at == Some(*slot)).clicked() {
                    actions.push(Action::SetTime(todo.clone(), Some(*slot)));
                    ui.close();
                }
            }
            if !cx.blocks.is_empty() {
                ui.separator();
            }
            if menu_item(ui, "Other Time…", false).clicked() {
                actions.push(Action::AskTime(todo.clone()));
                ui.close();
            }
            if todo.at.is_some() && menu_item(ui, "No Time", false).clicked() {
                actions.push(Action::SetTime(todo.clone(), None));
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
    row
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
                        egui::Button::new(RichText::new("Save").size(13.0).color(p.on_accent))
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

/// A small grey heading in the Settings box.
fn settings_label(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .size(12.0)
            .variation("wght", 600.0)
            .color(p.secondary),
    );
    ui.add_space(6.0);
}

/// A row of choices side by side, like a Mac segmented control. Returns the
/// one clicked, if any.
fn segmented(ui: &mut egui::Ui, p: &Palette, names: &[&str], chosen: usize) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(SETTINGS_WIDTH, 28.0), Sense::hover());
    ui.painter().rect_filled(rect, 7.0, p.hover);
    let width = rect.width() / names.len() as f32;
    let mut clicked = None;
    for (i, name) in names.iter().enumerate() {
        let part = Rect::from_min_size(
            pos2(rect.left() + width * i as f32, rect.top()),
            vec2(width, rect.height()),
        );
        let response = ui.interact(part, ui.scope_id().with(("segment", i)), Sense::click());
        if i == chosen {
            ui.painter().rect_filled(part.shrink(2.0), 5.0, p.elevated);
            ui.painter().rect_stroke(
                part.shrink(2.0),
                5.0,
                Stroke::new(1.0, p.separator),
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            ui.painter().rect_filled(part.shrink(2.0), 5.0, p.hover);
        }
        ui.painter().text(
            part.center(),
            Align2::CENTER_CENTER,
            *name,
            FontId::proportional(12.5),
            if i == chosen { p.text } else { p.secondary },
        );
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A small picture of a theme: its sidebar, a page with two lines of text
/// and a ticked circle, and its name under it.
fn theme_swatch(
    ui: &mut egui::Ui,
    p: &Palette,
    colors: &Palette,
    name: &str,
    selected: bool,
) -> egui::Response {
    let width = (SETTINGS_WIDTH - 24.0) / 3.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 86.0), Sense::click());
    let picture = Rect::from_min_size(rect.min, vec2(width, 62.0));
    let painter = ui.painter();
    painter.rect_filled(picture, 8.0, colors.content);
    let side = Rect::from_min_size(picture.min, vec2(26.0, picture.height()));
    painter.rect_filled(
        side,
        egui::CornerRadius {
            nw: 8,
            sw: 8,
            ne: 0,
            se: 0,
        },
        colors.sidebar,
    );
    for (i, (length, color)) in [(0.55, colors.text), (0.4, colors.secondary)]
        .into_iter()
        .enumerate()
    {
        let y = picture.top() + 20.0 + i as f32 * 14.0;
        let x = side.right() + 22.0;
        painter.circle_filled(pos2(side.right() + 12.0, y), 3.5, colors.accent);
        painter.hline(
            x..=x + (picture.right() - x - 8.0) * length / 0.55,
            y,
            Stroke::new(2.5, color),
        );
    }
    let ring = if selected {
        Stroke::new(2.0, p.accent)
    } else if response.hovered() {
        Stroke::new(1.0, p.circle)
    } else {
        Stroke::new(1.0, p.separator)
    };
    painter.rect_stroke(picture, 8.0, ring, egui::StrokeKind::Outside);
    painter.text(
        pos2(rect.center().x, picture.bottom() + 14.0),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(12.5),
        if selected { p.text } else { p.secondary },
    );
    response
}

/// A circle of a tone's color with its name under it.
fn tone_swatch(
    ui: &mut egui::Ui,
    p: &Palette,
    color: Color32,
    name: &str,
    selected: bool,
) -> egui::Response {
    let width = (SETTINGS_WIDTH - 24.0) / 5.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 52.0), Sense::click());
    let center = pos2(rect.center().x, rect.top() + 14.0);
    if selected {
        ui.painter()
            .circle_stroke(center, 14.0, Stroke::new(2.0, p.text));
    } else if response.hovered() {
        ui.painter()
            .circle_stroke(center, 14.0, Stroke::new(1.0, p.circle));
    }
    ui.painter().circle_filled(center, 10.5, color);
    ui.painter().text(
        pos2(rect.center().x, rect.top() + 40.0),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(11.5),
        if selected { p.text } else { p.secondary },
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
