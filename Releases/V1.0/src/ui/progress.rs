//! Today's progress towards the target: the animated bar and ring, and the
//! moment the target is reached.

use std::f32::consts::TAU;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use jiff::civil::Date;

use crate::app::App;
use crate::model::Category;
use crate::theme::{self, muted, strong};

const FILL_SECONDS: f64 = 1.2;
const GAIN_SECONDS: f64 = 2.0;

/// What the bar is showing, which trails the real total while it fills.
#[derive(Default)]
pub struct Motion {
    day: Option<Date>,
    from: [f32; 4],
    to: [u32; 4],
    shown: [f32; 4],
    start: f64,
    /// Minutes just added, and when, for the "+25m" that floats up.
    gain: Option<(u32, f64)>,
    filled_pending: bool,
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

impl Motion {
    /// Moves the animation on. Returns true once, when the bar has finished
    /// filling to a target it was short of. Opening the app on a day that is
    /// already complete, or lowering the target, doesn't count.
    pub fn update(&mut self, day: Date, minutes: [u32; 4], target: u32, time: f64) -> bool {
        let sum = |m: &[u32; 4]| m.iter().sum::<u32>();
        if self.day != Some(day) {
            *self = Motion {
                day: Some(day),
                to: minutes,
                start: time,
                ..Motion::default()
            };
        } else if self.to != minutes {
            let (before, after) = (sum(&self.to), sum(&minutes));
            self.gain = (after > before).then(|| (after - before, time));
            self.filled_pending = before < target && after >= target;
            self.from = self.shown;
            self.to = minutes;
            self.start = time;
        }
        let t = self.fill_fraction(time);
        for i in 0..4 {
            self.shown[i] = self.from[i] + (self.to[i] as f32 - self.from[i]) * ease_out(t);
        }
        if t >= 1.0 && self.filled_pending {
            self.filled_pending = false;
            return sum(&self.to) >= target;
        }
        false
    }

    fn fill_fraction(&self, time: f64) -> f32 {
        ((time - self.start) / FILL_SECONDS).clamp(0.0, 1.0) as f32
    }

    pub fn moving(&self, time: f64) -> bool {
        self.fill_fraction(time) < 1.0 || self.gain.is_some_and(|(_, at)| time - at < GAIN_SECONDS)
    }

    fn total(&self) -> f32 {
        self.shown.iter().sum()
    }
}

fn target(app: &App) -> u32 {
    app.data.daily_target_minutes.max(1)
}

/// "45% done, 1h 6m to go", or how far past the target you are.
fn status(app: &App, ui: &mut Ui) {
    let done: u32 = app.data.minutes_on(app.today).iter().sum();
    let target = target(app);
    if done >= target {
        let text = match done - target {
            0 => "Target reached".to_owned(),
            extra => format!("Target reached, {} extra", theme::minutes(extra)),
        };
        ui.label(strong(text).color(theme::colors().success));
    } else {
        ui.label(format!(
            "{}% done, {} to go",
            done * 100 / target,
            theme::minutes(target - done)
        ));
    }
}

/// Hours and minutes boxes for the daily target.
fn target_inputs(app: &mut App, ui: &mut Ui, right_to_left: bool) {
    let target = target(app);
    let mut hours = target / 60;
    let mut mins = target % 60;
    let label = |ui: &mut Ui| {
        ui.label("Daily target")
            .on_hover_text("Click a number to type it, or drag it sideways.");
    };
    let minute_box = |ui: &mut Ui, mins: &mut u32| {
        ui.add(egui::DragValue::new(mins).range(0..=59).speed(0.25).suffix(" min"))
            .changed()
    };
    let hour_box = |ui: &mut Ui, hours: &mut u32| {
        ui.add(egui::DragValue::new(hours).range(0..=16).speed(0.05).suffix(" h"))
            .changed()
    };
    let changed = if right_to_left {
        let m = minute_box(ui, &mut mins);
        let h = hour_box(ui, &mut hours);
        label(ui);
        m | h
    } else {
        label(ui);
        let h = hour_box(ui, &mut hours);
        let m = minute_box(ui, &mut mins);
        h | m
    };
    if changed {
        app.data.daily_target_minutes = (hours * 60 + mins).clamp(5, 16 * 60);
        app.changed = true;
    }
}

/// A flame, grey until today counts towards the streak.
pub fn flame(painter: &egui::Painter, center: Pos2, height: f32, lit: bool) {
    // A circle drawn out to a point at the top.
    let drop = |center: Pos2, height: f32, color: Color32| {
        let radius = height * 0.36;
        let middle = center + vec2(0.0, height / 2.0 - radius);
        let tip = center - vec2(0.0, height / 2.0);
        let open = (radius / (middle.y - tip.y)).acos();
        let (from, to) = (-TAU / 4.0 + open, TAU * 0.75 - open);
        let mut points: Vec<Pos2> = (0..=20)
            .map(|i| {
                let a = from + (to - from) * i as f32 / 20.0;
                middle + vec2(a.cos(), a.sin()) * radius
            })
            .collect();
        points.push(tip);
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let (outer, inner) = if lit {
        (
            Color32::from_rgb(0xF2, 0x66, 0x1B),
            Color32::from_rgb(0xFF, 0xC9, 0x3C),
        )
    } else {
        (theme::colors().muted, theme::colors().surface)
    };
    drop(center, height, outer);
    drop(center + vec2(0.0, height * 0.2), height * 0.5, inner);
}

/// The flame and the number of days in a row.
pub fn streak(app: &App, ui: &mut Ui, long: bool) {
    let streak = app.data.streak(app.today);
    let text = if long {
        format!("{} day streak", streak.current)
    } else {
        theme::plural(streak.current as usize, "day")
    };
    let response = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            // At the right-hand end of a row things are placed backwards.
            let backwards = ui.layout().prefer_right_to_left();
            if backwards {
                ui.label(strong(text.as_str()));
            }
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
            flame(ui.painter(), rect.center(), 19.0, streak.today);
            if !backwards {
                ui.label(strong(text.as_str()));
            }
        })
        .response;
    let rule = if app.data.streak_needs_target {
        "reach your daily target"
    } else {
        "study"
    };
    let nudge = if streak.today {
        "Today is counted.".to_owned()
    } else {
        format!("To count today, {rule}.")
    };
    response.on_hover_text(format!(
        "Days in a row. Best so far: {}. {nudge}",
        theme::plural(streak.best as usize, "day")
    ));
}

/// The wide header: total, target, bar and the four types.
pub fn header(app: &mut App, ui: &mut Ui, with_settings: bool) {
    let shown = app.motion.total().round() as u32;
    ui.horizontal(|ui| {
        ui.label(strong(theme::minutes(shown)).size(30.0));
        ui.label(muted(format!(
            "studied today, of {}",
            theme::minutes(target(app))
        )));
        ui.add_space(8.0);
        // Room is needed on the right for the target and maybe Settings.
        let spare = ui.available_width() - if with_settings { 300.0 } else { 210.0 };
        streak(app, ui, spare >= 110.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if with_settings {
                app.settings_button(ui);
                ui.add_space(12.0);
            }
            target_inputs(app, ui, true);
        });
    });

    bar(app, ui, 20.0);

    let by_category = app.data.minutes_on(app.today);
    let legend = |ui: &mut Ui, gap: f32| {
        for c in Category::ALL {
            theme::swatch(ui, theme::color(c));
            ui.label(c.name());
            ui.label(strong(theme::minutes(by_category[c.index()])));
            ui.add_space(gap);
        }
    };
    if ui.available_width() >= 660.0 {
        ui.horizontal(|ui| {
            legend(ui, 12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| status(app, ui));
        });
    } else {
        ui.horizontal_wrapped(|ui| legend(ui, 2.0));
        status(app, ui);
    }
}

/// The straight bar. A light runs along its leading edge while it fills.
fn bar(app: &App, ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let time = ui.input(|i| i.time);
    let motion = &app.motion;
    let full = target(app) as f32;
    let total = motion.total();
    let scale = rect.width() / full.max(total);
    let radius = 6u8;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, theme::colors().track);

    let mut left = rect.left();
    let last = motion.shown.iter().rposition(|&v| v > 0.0);
    let mut first = true;
    for c in Category::ALL {
        let value = motion.shown[c.index()];
        if value <= 0.0 {
            continue;
        }
        let right = (left + value * scale).min(rect.right());
        let at_end = Some(c.index()) == last && total >= full - 0.01;
        let corners = CornerRadius {
            nw: if first { radius } else { 0 },
            sw: if first { radius } else { 0 },
            ne: if at_end { radius } else { 0 },
            se: if at_end { radius } else { 0 },
        };
        let segment = Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.bottom()));
        painter.rect_filled(segment, corners, theme::color(c));
        left = right;
        first = false;
    }

    let filling = motion.fill_fraction(time);
    let edge = (rect.left() + total * scale).min(rect.right());
    if filling < 1.0 && total > 0.0 {
        const STRIPS: usize = 8;
        for i in 0..STRIPS {
            let x = edge - (STRIPS - i) as f32 * 7.0;
            if x < rect.left() {
                continue;
            }
            let strength = (i + 1) as f32 / STRIPS as f32 * (1.0 - filling * filling);
            let strip = Rect::from_min_max(pos2(x, rect.top()), pos2(x + 7.0, rect.bottom()));
            painter.rect_filled(
                strip,
                0.0,
                Color32::from_white_alpha((strength * 150.0) as u8),
            );
        }
    }
    if total >= full - 0.01 {
        painter.rect_stroke(
            rect.expand(2.0),
            radius + 2,
            Stroke::new(2.0_f32, theme::colors().success),
            StrokeKind::Middle,
        );
    }
    gain_badge(app, ui, pos2(edge.clamp(rect.left() + 26.0, rect.right() - 26.0), rect.top()));
}

/// "+25m" rising from where the progress was added.
fn gain_badge(app: &App, ui: &Ui, from: Pos2) {
    let time = ui.input(|i| i.time);
    let Some((minutes, at)) = app.motion.gain else {
        return;
    };
    let t = ((time - at) / GAIN_SECONDS) as f32;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let alpha = 1.0 - t * t * t;
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("gain"),
    ));
    let text = painter.layout_no_wrap(
        format!("+{}", theme::minutes(minutes)),
        FontId::new(15.0, theme::semibold()),
        theme::colors().on_accent.gamma_multiply(alpha),
    );
    let center = from - vec2(0.0, 8.0 + 22.0 * ease_out(t));
    let pill = Rect::from_center_size(center, text.size() + vec2(16.0, 6.0));
    painter.rect_filled(pill, 10.0, theme::colors().accent.gamma_multiply(alpha));
    painter.galley(pill.min + vec2(8.0, 3.0), text, theme::colors().on_accent);
}

fn arc(center: Pos2, radius: f32, from: f32, to: f32, stroke: Stroke) -> Shape {
    let steps = ((to - from) / TAU * 180.0).ceil().max(2.0) as usize;
    let points = (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    Shape::line(points, stroke)
}

/// The same progress as a ring, with the types listed under it.
pub fn ring(app: &mut App, ui: &mut Ui, diameter: f32) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), diameter), Sense::hover());
    let center = rect.center();
    let radius = diameter / 2.0 - 11.0;
    let motion = &app.motion;
    let full = target(app) as f32;
    let total = motion.total();
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(15.0_f32, theme::colors().track));

    let mut angle = -TAU / 4.0;
    for c in Category::ALL {
        let sweep = motion.shown[c.index()] / full.max(total) * TAU;
        if sweep > 0.001 {
            let stroke = Stroke::new(15.0_f32, theme::color(c));
            painter.add(arc(center, radius, angle, angle + sweep, stroke));
            angle += sweep;
        }
    }
    if total >= full - 0.01 {
        let stroke = Stroke::new(2.0_f32, theme::colors().success);
        painter.circle_stroke(center, radius + 10.5, stroke);
    }
    painter.text(
        center - vec2(0.0, 9.0),
        Align2::CENTER_CENTER,
        theme::minutes(total.round() as u32),
        FontId::new((diameter * 0.16).min(30.0), theme::semibold()),
        theme::colors().ink,
    );
    painter.text(
        center + vec2(0.0, 17.0),
        Align2::CENTER_CENTER,
        format!("of {}", theme::minutes(target(app))),
        FontId::proportional(13.5),
        theme::colors().muted,
    );
    gain_badge(app, ui, center - vec2(0.0, diameter * 0.2));

    ui.vertical_centered(|ui| status(app, ui));
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - 100.0) / 2.0).max(0.0));
        streak(app, ui, true);
    });
    let by_category = app.data.minutes_on(app.today);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().item_spacing.y = 5.0;
        for c in Category::ALL {
            ui.horizontal(|ui| {
                theme::swatch(ui, theme::color(c));
                ui.label(c.name());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(strong(theme::minutes(by_category[c.index()])));
                });
            });
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| target_inputs(app, ui, false));
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    /// Plays the animation to its end and reports whether it celebrated.
    fn settle(m: &mut Motion, day: Date, minutes: u32, target: u32, at: f64) -> bool {
        let started = m.update(day, [minutes, 0, 0, 0], target, at);
        let midway = m.update(day, [minutes, 0, 0, 0], target, at + 0.5);
        let ended = m.update(day, [minutes, 0, 0, 0], target, at + 2.0);
        let later = m.update(day, [minutes, 0, 0, 0], target, at + 3.0);
        assert!(!started && !midway && !later, "only when the bar gets there");
        ended
    }

    #[test]
    fn celebrates_only_when_study_fills_the_bar() {
        let day = date(2026, 12, 29);
        let mut m = Motion::default();
        assert!(!settle(&mut m, day, 30, 60, 0.0), "opening the app");
        assert!(!settle(&mut m, day, 45, 60, 10.0), "still short");
        assert!(settle(&mut m, day, 60, 60, 20.0), "reached");
        assert!(!settle(&mut m, day, 90, 60, 30.0), "already full");

        let mut full = Motion::default();
        assert!(!settle(&mut full, day, 90, 60, 0.0), "opened already full");
        let mut lowered = Motion::default();
        settle(&mut lowered, day, 30, 60, 0.0);
        assert!(!settle(&mut lowered, day, 30, 20, 10.0), "target lowered");
    }

    #[test]
    fn the_bar_eases_towards_the_new_total() {
        let day = date(2026, 12, 29);
        let mut m = Motion::default();
        settle(&mut m, day, 20, 120, 0.0);
        m.update(day, [60, 0, 0, 0], 120, 10.0);
        assert_eq!(m.total(), 20.0);
        m.update(day, [60, 0, 0, 0], 120, 10.6);
        assert!(m.total() > 40.0 && m.total() < 60.0 && m.moving(10.6));
        m.update(day, [60, 0, 0, 0], 120, 13.0);
        assert_eq!(m.total(), 60.0);
        assert!(!m.moving(13.0), "no redraws once it has settled");
    }
}
