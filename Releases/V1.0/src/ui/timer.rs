//! The study timer: its controls in each layout, its own full page, and the box
//! that asks what the timed session was for.

use std::time::Duration;

use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::log_form::LogForm;
use crate::app::{App, Tab};
use crate::model::Timer;
use crate::sound::{self, Cue};
use crate::theme::{self, muted, strong};

#[derive(Default)]
pub struct State {
    /// Present while the save box is open.
    form: Option<LogForm>,
    /// Discard needs a second click, so a slip can't lose an hour of study.
    discard_armed: bool,
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

fn clock(seconds: u64) -> String {
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn chime(app: &App, cue: Cue) {
    if app.data.sounds {
        sound::play(cue);
    }
}

fn open_save_box(app: &mut App) {
    let Some(timer) = &app.data.timer else { return };
    let mut form = LogForm::new(timer.started.min(app.today));
    form.minutes = timer.minutes(now());
    form.category = app.log.category;
    app.timer = State {
        form: Some(form),
        discard_armed: false,
    };
}

/// What the timer is doing, with the text that goes with it.
enum Status {
    Idle,
    Running(String),
    Paused(String),
    /// Stopped, and waiting for a topic.
    Unsaved(String),
}

#[derive(Clone, Copy)]
enum Action {
    Start,
    Pause,
    Resume,
    Stop,
    Save,
}

fn status(app: &App) -> Status {
    let at = now();
    match &app.data.timer {
        None => Status::Idle,
        Some(t) if t.stopped => Status::Unsaved(theme::minutes(t.minutes(at))),
        Some(t) if t.running_since.is_some() => Status::Running(clock(t.elapsed(at))),
        Some(t) => Status::Paused(clock(t.elapsed(at))),
    }
}

fn act(app: &mut App, ctx: &egui::Context, action: Action) {
    let at = now();
    let mut cue = None;
    match (action, &mut app.data.timer) {
        (Action::Start, None) => {
            app.data.timer = Some(Timer::start(app.today, at));
            app.full_timer = true;
            cue = Some(Cue::Start);
        }
        (Action::Pause, Some(timer)) => {
            timer.pause(at);
            cue = Some(Cue::Stop);
        }
        (Action::Resume, Some(timer)) => {
            timer.resume(at);
            cue = Some(Cue::Start);
        }
        (Action::Stop, Some(timer)) => {
            timer.stop(at);
            cue = Some(Cue::Stop);
        }
        _ => {}
    }
    if let Some(cue) = cue {
        chime(app, cue);
        app.changed = true;
    }
    if matches!(action, Action::Stop | Action::Save) {
        open_save_box(app);
    }
    ctx.request_repaint();
}

fn dark_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(strong(text).color(theme::colors().on_accent))
}

/// A dark button short enough to sit in a row.
fn row_button(ui: &mut Ui, text: &str, width: f32) -> egui::Response {
    let button = dark_button(text).min_size(vec2(width, 26.0));
    theme::filled(ui, theme::colors().accent, |ui| ui.add(button))
}

/// Fills the width of a side panel, with its text in the middle.
fn wide_button(ui: &mut Ui, text: &str, width: f32) -> egui::Response {
    theme::filled(ui, theme::colors().accent, |ui| {
        ui.add_sized(vec2(width, 32.0), dark_button(text))
    })
}

/// One line, drawn from right to left.
pub fn controls(app: &mut App, ui: &mut Ui) {
    let mut action = None;
    match status(app) {
        Status::Idle => {
            if row_button(ui, "Start timer", 72.0).clicked() {
                action = Some(Action::Start);
            }
        }
        Status::Unsaved(time) => {
            if row_button(ui, "Save it", 72.0).clicked() {
                action = Some(Action::Save);
            }
            ui.label(strong(format!("{time} not saved yet")));
        }
        Status::Running(time) => {
            if row_button(ui, "Stop", 72.0).clicked() {
                action = Some(Action::Stop);
            }
            if ui.button("Pause").clicked() {
                action = Some(Action::Pause);
            }
            open_page_button(app, ui);
            ui.label(strong(time).size(20.0));
            ui.label(muted("Timing"));
        }
        Status::Paused(time) => {
            if row_button(ui, "Stop", 72.0).clicked() {
                action = Some(Action::Stop);
            }
            if ui.button("Resume").clicked() {
                action = Some(Action::Resume);
            }
            open_page_button(app, ui);
            ui.label(strong(time).size(20.0).color(theme::colors().muted));
            ui.label(muted("Paused"));
        }
    }
    if let Some(action) = action {
        act(app, ui.ctx(), action);
    }
}

/// Stacked, for a side panel.
pub fn block(app: &mut App, ui: &mut Ui) {
    let width = ui.available_width();
    let half = (width - ui.spacing().item_spacing.x) / 2.0;
    let mut action = None;
    let mut open = false;
    let mut running = |ui: &mut Ui, label: &str, time: RichText, other: &str, then: Action| {
        let top = ui.cursor().top();
        ui.vertical_centered(|ui| {
            ui.label(muted(label));
            ui.label(time.size(30.0));
        });
        // In the corner, so it takes no height of its own.
        let right = ui.max_rect().right();
        open = expand(ui, Rect::from_min_size(pos2(right - 24.0, top), vec2(24.0, 24.0)));
        ui.horizontal(|ui| {
            let second = egui::Button::new(other).min_size(vec2(half, 26.0));
            if ui.add(second).clicked() {
                action = Some(then);
            }
            if row_button(ui, "Stop", half).clicked() {
                action = Some(Action::Stop);
            }
        });
    };
    match status(app) {
        Status::Running(time) => running(ui, "Timing", strong(time), "Pause", Action::Pause),
        Status::Paused(time) => {
            let time = strong(time).color(theme::colors().muted);
            running(ui, "Paused", time, "Resume", Action::Resume);
        }
        Status::Idle => {
            if wide_button(ui, "Start timer", width).clicked() {
                action = Some(Action::Start);
            }
        }
        Status::Unsaved(time) => {
            ui.label(strong(format!("{time} not saved yet")));
            if wide_button(ui, "Save it", width).clicked() {
                action = Some(Action::Save);
            }
        }
    }
    if open {
        show_page(app, ui.ctx());
    }
    if let Some(action) = action {
        act(app, ui.ctx(), action);
    }
}

/// The round button in the middle of the bottom bar. It starts, pauses and
/// resumes; Stop sits beside it.
pub fn dock(app: &mut App, ui: &mut Ui, center: Pos2) {
    const RADIUS: f32 = 35.0;
    let status = status(app);
    let circle = Rect::from_center_size(center, vec2(2.0 * RADIUS, 2.0 * RADIUS));
    let response = ui.interact(circle, ui.id().with("dock-timer"), Sense::click());
    let painter = ui.painter();
    let p = theme::colors();
    if response.hovered() {
        painter.circle_filled(center, RADIUS, theme::lit(p.accent));
        let ring = Stroke::new(4.0_f32, p.glow.gamma_multiply(0.55));
        painter.circle_stroke(center, RADIUS + 3.0, ring);
    } else {
        painter.circle_filled(center, RADIUS, p.accent);
    }

    let ink = p.on_accent;
    let play = |at: Pos2| {
        painter.add(Shape::convex_polygon(
            vec![at + vec2(-6.0, -9.0), at + vec2(10.0, 0.0), at + vec2(-6.0, 9.0)],
            ink,
            Stroke::NONE,
        ));
    };
    let text = |at: Pos2, value: &str, size: f32| {
        painter.text(
            at,
            Align2::CENTER_CENTER,
            value,
            FontId::new(size, theme::semibold()),
            ink,
        );
    };
    let above = center - vec2(0.0, 8.0);
    let below = center + vec2(0.0, 14.0);
    let (action, hint, side) = match &status {
        Status::Idle => {
            play(above);
            text(below, "Start", 13.0);
            (Action::Start, "Start timer", None)
        }
        Status::Running(time) => {
            text(above, time, 14.0);
            for x in [-5.0, 5.0] {
                let bar = Rect::from_center_size(below + vec2(x, -1.0), vec2(4.0, 14.0));
                painter.rect_filled(bar, 1.0, ink);
            }
            (Action::Pause, "Pause", Some("Timing"))
        }
        Status::Paused(time) => {
            text(above, time, 14.0);
            play(below);
            (Action::Resume, "Resume", Some("Paused"))
        }
        Status::Unsaved(time) => {
            text(above, time, 13.0);
            text(below, "Save", 13.0);
            (Action::Save, "Save your timed session", None)
        }
    };
    let mut chosen = response.on_hover_text(hint).clicked().then_some(action);

    if let Some(label) = side {
        let text = painter.text(
            pos2(center.x - RADIUS - 14.0, center.y),
            Align2::RIGHT_CENTER,
            label,
            FontId::proportional(13.5),
            p.muted,
        );
        let corner = pos2(text.left() - 30.0, center.y - 12.0);
        if expand(ui, Rect::from_min_size(corner, vec2(24.0, 24.0))) {
            show_page(app, ui.ctx());
        }
        let stop = Rect::from_min_size(
            pos2(center.x + RADIUS + 14.0, center.y - 16.0),
            vec2(66.0, 32.0),
        );
        if ui.put(stop, egui::Button::new("Stop")).clicked() {
            chosen = Some(Action::Stop);
        }
    }
    if let Some(action) = chosen {
        act(app, ui.ctx(), action);
    }
}

fn show_page(app: &mut App, ctx: &egui::Context) {
    app.full_timer = true;
    ctx.request_repaint();
}

/// Four corners, drawn: the way to the timer page.
fn expand(ui: &mut Ui, rect: Rect) -> bool {
    let response = ui.interact(rect, ui.id().with("open-timer"), Sense::click());
    let p = theme::colors();
    if response.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
        let edge = Stroke::new(1.0_f32, p.glow);
        ui.painter()
            .rect_stroke(rect, 6.0, edge, egui::StrokeKind::Inside);
    }
    let line = Stroke::new(1.6_f32, p.ink);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = rect.center() + vec2(x * 6.5, y * 6.5);
        ui.painter().add(Shape::line(
            vec![corner - vec2(x * 4.0, 0.0), corner, corner - vec2(0.0, y * 4.0)],
            line,
        ));
    }
    response.on_hover_text("Open the timer page").clicked()
}

fn open_page_button(app: &mut App, ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
    if expand(ui, rect) {
        show_page(app, ui.ctx());
    }
}

/// A line round part of a circle, starting at the top.
fn sweep(center: Pos2, radius: f32, part: f32, stroke: Stroke) -> Shape {
    let steps = (part * 240.0).ceil().max(2.0) as usize;
    let points = (0..=steps)
        .map(|i| {
            let a = std::f32::consts::TAU * (part * i as f32 / steps as f32 - 0.25);
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    Shape::line(points, stroke)
}

/// The timer on a screen of its own, with the time in the middle and today's
/// progress going round it.
pub fn page(app: &mut App, ui: &mut Ui) {
    let at = now();
    let Some(timer) = &app.data.timer else { return };
    // Logged today, plus what is on the clock.
    let logged: u32 = app.data.minutes_on(app.today).iter().sum();
    let total = logged + (timer.elapsed(at) / 60) as u32;
    let target = app.data.daily_target_minutes.max(1);
    let status = status(app);
    let free = app.timer.form.is_none() && app.confirm.is_none();
    let mut back = free && ui.input(|i| i.key_pressed(egui::Key::Escape));
    let mut action = None;

    let p = theme::colors();
    let frame = egui::Frame::new()
        .fill(p.paper)
        .inner_margin(egui::Margin::same(16));
    egui::CentralPanel::default().frame(frame).show_inside(ui, |ui| {
        let area = ui.max_rect();
        let button = egui::Button::new("Back to app").min_size(vec2(100.0, 28.0));
        back |= ui
            .add(button)
            .on_hover_text("The timer carries on. Esc does the same.")
            .clicked();

        // The ring sits dead centre, with room kept below it for the buttons.
        let diameter = (area.height() - 210.0)
            .min(area.width() - 60.0)
            .clamp(200.0, 440.0);
        let center = area.center();
        let radius = diameter / 2.0 - 8.0;
        let part = (total as f32 / target as f32).min(1.0);
        let painter = ui.painter();
        painter.circle_stroke(center, radius, Stroke::new(12.0_f32, p.track));
        if part > 0.0 {
            let color = if total >= target { p.success } else { p.accent };
            painter.add(sweep(center, radius, part, Stroke::new(12.0_f32, color)));
        }
        let (time, state, color) = match &status {
            Status::Running(time) => (time.as_str(), "Studying", p.ink),
            Status::Paused(time) => (time.as_str(), "Paused", p.muted),
            Status::Unsaved(time) => (time.as_str(), "Not saved yet", p.ink),
            Status::Idle => ("0:00:00", "", p.muted),
        };
        painter.text(
            center - vec2(0.0, diameter * 0.03),
            Align2::CENTER_CENTER,
            time,
            FontId::new(diameter * 0.18, theme::semibold()),
            color,
        );
        painter.text(
            center + vec2(0.0, diameter * 0.15),
            Align2::CENTER_CENTER,
            state,
            FontId::proportional(17.0),
            p.muted,
        );
        let below = center.y + diameter / 2.0;
        painter.text(
            pos2(center.x, below + 16.0),
            Align2::CENTER_CENTER,
            format!(
                "Today: {} of {}, counting this session",
                theme::minutes(total),
                theme::minutes(target)
            ),
            FontId::proportional(14.5),
            p.muted,
        );

        let size = vec2(132.0, 40.0);
        let row = below + 40.0;
        let left = Rect::from_min_size(pos2(center.x - size.x - 6.0, row), size);
        let right = Rect::from_min_size(pos2(center.x + 6.0, row), size);
        let primary = |ui: &mut Ui, rect: Rect, text: &str| {
            theme::filled(ui, p.accent, |ui| ui.put(rect, dark_button(text))).clicked()
        };
        match &status {
            Status::Running(_) => {
                if ui.put(left, egui::Button::new("Pause")).clicked() {
                    action = Some(Action::Pause);
                }
                if primary(ui, right, "Stop") {
                    action = Some(Action::Stop);
                }
            }
            Status::Paused(_) => {
                if ui.put(left, egui::Button::new("Resume")).clicked() {
                    action = Some(Action::Resume);
                }
                if primary(ui, right, "Stop") {
                    action = Some(Action::Stop);
                }
            }
            Status::Unsaved(_) => {
                let middle = Rect::from_center_size(pos2(center.x, row + 20.0), size);
                if primary(ui, middle, "Save it") {
                    action = Some(Action::Save);
                }
            }
            Status::Idle => {}
        }
    });

    if back {
        app.full_timer = false;
        ui.ctx().request_repaint();
    }
    if let Some(action) = action {
        act(app, ui.ctx(), action);
    }
}

/// Redraws once a second while the timer runs, and not at all otherwise.
pub fn keep_ticking(app: &App, ctx: &egui::Context) {
    if app
        .data
        .timer
        .as_ref()
        .is_some_and(|t| t.running_since.is_some())
    {
        let past_second = jiff::Timestamp::now().subsec_millisecond().max(0) as u64;
        ctx.request_repaint_after(Duration::from_millis(1030 - past_second.min(999)));
    }
}

enum Choice {
    Log,
    KeepTiming,
    Discard,
    AddTopics,
}

pub fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(form) = &mut app.timer.form else {
        return;
    };
    let data = &app.data;
    let today = app.today;
    let armed = app.timer.discard_armed;
    let mut choice = None;

    let modal = egui::Modal::new(egui::Id::new("timed-session")).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.label(RichText::new("Save your timed session").heading());
        if form.date != today {
            ui.label(muted(format!(
                "It will be dated {}, when you started.",
                theme::date(form.date)
            )));
        }
        let has_topics = data.topic_count() > 0;
        if has_topics {
            form.fields(ui, data, today, true);
        } else {
            ui.label("Add a topic to one of your subjects first. Your time is kept until then.");
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if has_topics {
                if theme::primary_button(ui, form.topic.is_some(), "Log session").clicked() {
                    choice = Some(Choice::Log);
                }
            } else if theme::primary_button(ui, true, "Go to Subjects").clicked() {
                choice = Some(Choice::AddTopics);
            }
            if ui.button("Keep timing").clicked() {
                choice = Some(Choice::KeepTiming);
            }
            let discard = if armed {
                let button = egui::Button::new(
                    strong("Yes, discard it").color(theme::colors().on_fill),
                );
                theme::filled(ui, theme::colors().danger, |ui| ui.add(button))
            } else {
                ui.button("Discard")
            };
            if discard.clicked() {
                choice = Some(Choice::Discard);
            }
        });
        if has_topics && form.topic.is_none() {
            ui.label(muted("Choose a subject and topic to log it."));
        }
    });

    match choice {
        Some(Choice::Log) => {
            let Some(session) = app.timer.form.as_ref().and_then(LogForm::session) else {
                return;
            };
            let summary = format!(
                "Logged {} of {} on {}.",
                theme::minutes(session.minutes),
                session.category.name().to_lowercase(),
                app.data.topic_label(session.topic_id)
            );
            match app.data.save_session(session, app.today) {
                Ok(_) => {
                    app.data.timer = None;
                    app.timer = State::default();
                    app.changed = true;
                    app.say(summary);
                }
                Err(e) => app.complain(e),
            }
        }
        Some(Choice::KeepTiming) => {
            if let Some(timer) = &mut app.data.timer {
                timer.resume(now());
                app.changed = true;
                chime(app, Cue::Start);
            }
            app.timer = State::default();
        }
        Some(Choice::Discard) if armed => {
            app.data.timer = None;
            app.timer = State::default();
            app.changed = true;
            app.say("Timed session discarded.");
        }
        Some(Choice::Discard) => app.timer.discard_armed = true,
        Some(Choice::AddTopics) => {
            app.timer = State::default();
            app.tab = Tab::Subjects;
        }
        // Escape or a click outside closes the box. The time stays.
        None if modal.should_close() => app.timer = State::default(),
        None => return,
    }
    ctx.request_repaint();
}
