//! A month at a glance: exams, tests and how long you studied each day.

use std::collections::BTreeMap;

use egui::{
    Align, Align2, CornerRadius, FontId, Layout, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use jiff::ToSpan;
use jiff::civil::Date;

use super::{exams, graphs, import, progress};
use crate::app::App;
use crate::model::{Category, Exam, Id};
use crate::theme::{self, muted, strong};

#[derive(Default)]
pub struct State {
    /// The first day of the month on show. `None` follows today.
    month: Option<Date>,
    selected: Option<Date>,
    /// Showing the graphs instead of the month.
    compare: bool,
    pub graphs: graphs::State,
}

impl State {
    /// Opens the month that holds this day, with the day picked.
    pub fn go_to(&mut self, day: Date) {
        self.month = Some(day.first_of_month());
        self.selected = Some(day);
        self.compare = false;
    }
}

enum Action {
    Select(Date),
    Edit(Id),
    Schedule(Date),
}

/// The narrowest the screen can be with the day's details beside the month.
const BESIDE: f32 = 700.0;
const SIDE: f32 = 240.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.calendar.compare, false, "Month");
        ui.selectable_value(&mut app.calendar.compare, true, "Compare study time");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            import::button(app, ui);
        });
    });
    ui.add_space(4.0);
    if app.calendar.compare {
        graphs::show(app, ui);
    } else {
        month(app, ui);
    }
}

fn month(app: &mut App, ui: &mut Ui) {
    let today = app.today;
    let selected = app.calendar.selected.unwrap_or(today);
    let mut first = app.calendar.month.unwrap_or(today.first_of_month());

    ui.horizontal(|ui| {
        let step = |date: Date, months: i64| date.checked_add(months.months()).unwrap_or(date);
        if ui.button("<").on_hover_text("Previous month").clicked() {
            first = step(first, -1);
            app.calendar.month = Some(first);
        }
        ui.add_sized(
            vec2(140.0, 20.0),
            egui::Label::new(strong(first.strftime("%B %Y").to_string()).size(16.0)),
        );
        if ui.button(">").on_hover_text("Next month").clicked() {
            first = step(first, 1);
            app.calendar.month = Some(first);
        }
        if ui.button("Today").clicked() {
            first = today.first_of_month();
            app.calendar.month = None;
            app.calendar.selected = None;
            ui.ctx().request_repaint();
        }
        // Only as much as fits in what is left of the row.
        let room = ui.available_width();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if room >= 280.0 {
                let best = app.data.streak(today).best;
                ui.label(muted(format!(
                    "Best streak: {}",
                    theme::plural(best as usize, "day")
                )));
                ui.add_space(8.0);
            }
            if room >= 120.0 {
                progress::streak(app, ui, true);
            }
        });
    });
    ui.add_space(4.0);

    let mut action = None;
    if ui.available_width() >= BESIDE {
        ui.horizontal_top(|ui| {
            let size = vec2(ui.available_width() - SIDE - 16.0, ui.available_height());
            ui.allocate_ui(size, |ui| {
                // Only scrolls in a very short window.
                egui::ScrollArea::vertical()
                    .id_salt("month")
                    .show(ui, |ui| grid(app, ui, first, selected, size, &mut action));
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .id_salt("day")
                    .auto_shrink([false, false])
                    .show(ui, |ui| details(app, ui, selected, &mut action));
            });
        });
    } else {
        egui::ScrollArea::vertical()
            .id_salt("calendar")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let size = vec2(ui.available_width(), 330.0);
                grid(app, ui, first, selected, size, &mut action);
                ui.add_space(8.0);
                details(app, ui, selected, &mut action);
            });
    }

    match action {
        Some(Action::Select(day)) => app.calendar.go_to(day),
        Some(Action::Edit(id)) => exams::open(app, id),
        Some(Action::Schedule(day)) => exams::schedule_on(app, day),
        None => return,
    }
    ui.ctx().request_repaint();
}

fn grid(
    app: &App,
    ui: &mut Ui,
    first: Date,
    selected: Date,
    size: egui::Vec2,
    action: &mut Option<Action>,
) {
    const GAP: f32 = 4.0;
    const HEADER: f32 = 18.0;
    let blanks = first.weekday().to_monday_zero_offset() as usize;
    let length = first.days_in_month() as usize;
    let weeks = (blanks + length).div_ceil(7);
    let width = (size.x - 6.0 * GAP) / 7.0;
    let height = ((size.y - HEADER - weeks as f32 * GAP) / weeks as f32).clamp(38.0, 100.0);
    let (area, _) = ui.allocate_exact_size(
        vec2(size.x, HEADER + weeks as f32 * (height + GAP)),
        Sense::hover(),
    );
    let p = theme::colors();
    for (i, name) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        .into_iter()
        .enumerate()
    {
        ui.painter().text(
            area.min + vec2(i as f32 * (width + GAP) + width / 2.0, 0.0),
            Align2::CENTER_TOP,
            name,
            FontId::proportional(12.0),
            p.muted,
        );
    }

    let studied = app.data.minutes_by_day();
    let mut on: BTreeMap<Date, Vec<&Exam>> = BTreeMap::new();
    for exam in &app.data.exams {
        on.entry(exam.date).or_default().push(exam);
    }
    let target = app.data.daily_target_minutes.max(1);

    for number in 0..length {
        let day = first.checked_add((number as i64).days()).unwrap_or(first);
        let cell = blanks + number;
        let corner = area.min
            + vec2(
                (cell % 7) as f32 * (width + GAP),
                HEADER + (cell / 7) as f32 * (height + GAP),
            );
        let rect = Rect::from_min_size(corner, vec2(width, height));
        let response = ui.interact(rect, ui.id().with(("cell", number)), Sense::click());
        let painter = ui.painter().with_clip_rect(rect.expand(1.0));
        let fill = if day == selected {
            p.selection
        } else if response.hovered() {
            p.hover
        } else {
            p.surface
        };
        let edge = if response.hovered() {
            Stroke::new(1.5_f32, p.glow)
        } else if day == app.today {
            Stroke::new(2.0_f32, p.ink)
        } else {
            Stroke::new(1.0_f32, p.rule)
        };
        painter.rect(rect, 6.0, fill, edge, StrokeKind::Inside);
        painter.text(
            rect.min + vec2(6.0, 4.0),
            Align2::LEFT_TOP,
            (number + 1).to_string(),
            FontId::new(13.0, theme::semibold()),
            p.ink,
        );

        let exams = on.get(&day).map(Vec::as_slice).unwrap_or_default();
        let minutes: u32 = studied.get(&day).map(|m| m.iter().sum()).unwrap_or(0);
        // As many names as fit between the date and the study time.
        let room = ((height - 40.0) / 16.0).max(0.0) as usize;
        if room == 0 && !exams.is_empty() {
            painter.circle_filled(rect.right_top() + vec2(-10.0, 11.0), 4.0, p.accent);
        }
        for (i, exam) in exams.iter().take(room).enumerate() {
            let pill = Rect::from_min_size(
                rect.min + vec2(4.0, 21.0 + 16.0 * i as f32),
                vec2(width - 8.0, 14.0),
            );
            let (fill, ink) = if exam.is_upcoming(app.today) {
                (p.accent, p.on_accent)
            } else {
                (p.track, p.ink)
            };
            painter.rect_filled(pill, 4.0, fill);
            let text = if i + 1 == room && exams.len() > room {
                format!("{} exams", exams.len())
            } else {
                exam.name.clone()
            };
            painter.with_clip_rect(pill.shrink2(vec2(3.0, 0.0))).text(
                pill.left_center() + vec2(4.0, 0.0),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(11.0),
                ink,
            );
        }
        if minutes > 0 {
            painter.text(
                pos2(rect.left() + 6.0, rect.bottom() - 7.0),
                Align2::LEFT_BOTTOM,
                theme::minutes(minutes),
                FontId::proportional(11.5),
                p.ink,
            );
            // How far the day got towards the target.
            let full = width - 12.0;
            let done = (minutes as f32 / target as f32).min(1.0) * full;
            let color = if minutes >= target { p.success } else { p.accent };
            let base = pos2(rect.left() + 6.0, rect.bottom() - 6.0);
            painter.rect_filled(Rect::from_min_size(base, vec2(full, 3.0)), 1.5, p.track);
            painter.rect_filled(
                Rect::from_min_size(base, vec2(done.max(3.0), 3.0)),
                CornerRadius::same(1),
                color,
            );
        }
        if response.clicked() {
            *action = Some(Action::Select(day));
        }
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(strong(theme::date(day)));
            ui.label(format!("{} studied", theme::minutes(minutes)));
            for exam in exams {
                ui.label(format!("{}: {}", exam.kind.name(), exam.name));
            }
        });
    }
}

/// Everything about the picked day, then what's coming up.
fn details(app: &App, ui: &mut Ui, day: Date, action: &mut Option<Action>) {
    let today = app.today;
    ui.label(strong(day.strftime("%A %-d %B").to_string()).size(16.0));
    ui.label(muted(theme::relative(day, today)));
    ui.add_space(6.0);

    for exam in app.data.exams.iter().filter(|e| e.date == day) {
        ui.push_id(exam.id, |ui| {
            ui.label(strong(&exam.name));
            ui.horizontal(|ui| {
                ui.label(muted(exam.kind.name()));
                if ui.button("Open").clicked() {
                    *action = Some(Action::Edit(exam.id));
                }
            });
        });
    }
    if !app.data.subjects.is_empty() && ui.button("Schedule on this day").clicked() {
        *action = Some(Action::Schedule(day));
    }
    ui.add_space(8.0);

    let split = app.data.minutes_on(day);
    let sum: u32 = split.iter().sum();
    if sum == 0 {
        ui.label(muted(if day > today {
            "No study yet."
        } else {
            "No study logged."
        }));
    } else {
        ui.label(strong(format!("{} studied", theme::minutes(sum))));
        for c in Category::ALL {
            if split[c.index()] > 0 {
                ui.horizontal(|ui| {
                    theme::swatch(ui, theme::color(c));
                    ui.label(format!("{} {}", c.name(), theme::minutes(split[c.index()])));
                });
            }
        }
        ui.add_space(4.0);
        for s in app.data.sessions.iter().filter(|s| s.date == day) {
            ui.label(format!(
                "{}, {}",
                app.data.topic_label(s.topic_id),
                theme::minutes(s.minutes)
            ));
        }
    }

    let coming = app.data.upcoming_exams(today);
    if !coming.is_empty() {
        ui.add_space(10.0);
        ui.label(strong("Coming up"));
        for exam in coming.into_iter().take(6) {
            let text = format!("{}  {}", exam.date.strftime("%-d %b"), exam.name);
            if ui
                .add(egui::Button::new(text).truncate())
                .on_hover_text(format!("{}, {}", exam.name, theme::relative(exam.date, today)))
                .clicked()
            {
                *action = Some(Action::Select(exam.date));
            }
        }
    }
}
