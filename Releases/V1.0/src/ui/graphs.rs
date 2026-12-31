//! Comparing study time, as bars, lines, areas, candles or pies, drawn
//! straight onto the screen.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::TAU;

use egui::{
    Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::app::App;
use crate::model::{Category, Id};
use crate::theme::{self, muted, strong};

/// How a graph is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bars,
    Line,
    Area,
    Candles,
    Pie,
}

impl Kind {
    const ALL: [Kind; 5] = [
        Kind::Bars,
        Kind::Line,
        Kind::Area,
        Kind::Candles,
        Kind::Pie,
    ];

    fn name(self) -> &'static str {
        match self {
            Kind::Bars => "Bars",
            Kind::Line => "Line",
            Kind::Area => "Area",
            Kind::Candles => "Candles",
            Kind::Pie => "Pie",
        }
    }

    /// What the data file stores.
    fn key(self) -> &'static str {
        match self {
            Kind::Bars => "bars",
            Kind::Line => "line",
            Kind::Area => "area",
            Kind::Candles => "candles",
            Kind::Pie => "pie",
        }
    }

    fn from_key(key: &str) -> Kind {
        Kind::ALL
            .into_iter()
            .find(|k| k.key() == key)
            .unwrap_or(Kind::Bars)
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum View {
    #[default]
    Week,
    Month,
    Quarter,
    Weeks,
    Subjects,
}

impl View {
    fn allows(self, kind: Kind) -> bool {
        match kind {
            Kind::Bars => true,
            Kind::Line => self != View::Subjects,
            Kind::Area => matches!(self, View::Week | View::Month | View::Quarter),
            Kind::Candles => self == View::Quarter,
            Kind::Pie => self != View::Weeks,
        }
    }

    /// The chosen graph, or bars where the choice doesn't suit this view.
    fn draws(self, chosen: Kind) -> Kind {
        if self.allows(chosen) { chosen } else { Kind::Bars }
    }
}

pub struct State {
    view: View,
    /// How many weeks back each side of "Week against week" is.
    weeks_ago: [u16; 2],
    numbers: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            view: View::default(),
            weeks_ago: [0, 1],
            numbers: false,
        }
    }
}

type Days = BTreeMap<Date, [u32; 4]>;

/// One place along a graph: a day, or a week.
struct Point {
    /// Under the axis. Not every point has room for one.
    tick: Option<String>,
    title: String,
    split: [u32; 4],
    /// Today, or the week still going.
    current: bool,
}

impl Point {
    fn total(&self) -> u32 {
        self.split.iter().sum()
    }
}

/// A week of daily totals: where it began, where it ended, the best day and
/// the lightest.
#[derive(Debug, PartialEq)]
struct Candle {
    open: u32,
    close: u32,
    high: u32,
    low: u32,
}

fn candle(totals: &[u32]) -> Option<Candle> {
    Some(Candle {
        open: *totals.first()?,
        close: *totals.last()?,
        high: *totals.iter().max()?,
        low: *totals.iter().min()?,
    })
}

const WEEKS: u16 = 12;
const WEEKDAYS: [&str; 7] = [
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
];

fn back(day: Date, days: i64) -> Date {
    day.checked_sub(days.days()).unwrap_or(day)
}

fn monday(day: Date) -> Date {
    back(day, i64::from(day.weekday().to_monday_zero_offset()))
}

fn parts(days: &Days, day: Date) -> [u32; 4] {
    days.get(&day).copied().unwrap_or_default()
}

fn total(days: &Days, day: Date) -> u32 {
    parts(days, day).iter().sum()
}

/// The last `count` days, oldest first.
fn daily(days: &Days, today: Date, count: i64) -> Vec<Point> {
    (0..count)
        .rev()
        .map(|ago| {
            let day = back(today, ago);
            let tick = if count <= 7 {
                Some(day.strftime("%a %-d").to_string())
            } else {
                (ago % 5 == 0).then(|| day.strftime("%-d %b").to_string())
            };
            Point {
                tick,
                title: theme::date(day),
                split: parts(days, day),
                current: ago == 0,
            }
        })
        .collect()
}

/// The last twelve weeks, Monday to Sunday, the current one as far as today.
fn weekly(days: &Days, today: Date) -> Vec<(Point, Vec<u32>)> {
    (0..WEEKS)
        .rev()
        .map(|ago| {
            let start = back(monday(today), 7 * i64::from(ago));
            let mut split = [0; 4];
            let mut totals = Vec::new();
            for i in 0..7 {
                let day = back(start, -i);
                if day > today {
                    break;
                }
                for (sum, minutes) in split.iter_mut().zip(parts(days, day)) {
                    *sum += minutes;
                }
                totals.push(total(days, day));
            }
            let point = Point {
                tick: Some(start.strftime("%-d %b").to_string()),
                title: format!("Week of {}", theme::date(start)),
                split,
                current: ago == 0,
            };
            (point, totals)
        })
        .collect()
}

/// "1h 20m more than the 7 days before".
fn compared(ui: &mut Ui, now: u32, before: u32, than: &str) {
    let p = theme::colors();
    let (text, color) = match now.cmp(&before) {
        std::cmp::Ordering::Greater => (
            format!("{} more than {than}", theme::minutes(now - before)),
            p.success,
        ),
        std::cmp::Ordering::Less => (
            format!("{} less than {than}", theme::minutes(before - now)),
            p.danger,
        ),
        std::cmp::Ordering::Equal => (format!("The same as {than}"), p.muted),
    };
    ui.label(egui::RichText::new(text).color(color));
}

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        let view = &mut app.calendar.graphs.view;
        for (value, name) in [
            (View::Week, "7 days"),
            (View::Month, "30 days"),
            (View::Quarter, "12 weeks"),
            (View::Weeks, "Week against week"),
            (View::Subjects, "By subject"),
        ] {
            ui.selectable_value(view, value, name);
        }
        ui.add_space(12.0);
        ui.checkbox(&mut app.calendar.graphs.numbers, "Show numbers");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(muted("Graph type"));
        let view = app.calendar.graphs.view;
        let drawn = view.draws(Kind::from_key(&app.data.graph));
        for kind in Kind::ALL {
            // Candles can always be picked: choosing them goes to the weeks.
            let enabled = view.allows(kind) || kind == Kind::Candles;
            let button = egui::Button::selectable(drawn == kind, kind.name());
            let response = ui
                .add_enabled(enabled, button)
                .on_disabled_hover_text("This view can't be drawn that way.");
            if response.clicked() {
                if app.data.graph != kind.key() {
                    app.data.graph = kind.key().to_owned();
                    app.changed = true;
                }
                if kind == Kind::Candles {
                    app.calendar.graphs.view = View::Quarter;
                }
            }
        }
    });
    ui.add_space(4.0);
    let days = app.data.minutes_by_day();
    egui::ScrollArea::vertical()
        .id_salt("graphs")
        .auto_shrink([false, false])
        .show(ui, |ui| match app.calendar.graphs.view {
            View::Week => recent_days(app, ui, &days, 7),
            View::Month => recent_days(app, ui, &days, 30),
            View::Quarter => quarter(app, ui, &days),
            View::Weeks => weeks(app, ui, &days),
            View::Subjects => subjects(app, ui),
        });
}

/// The small graph of the last 7 days on the Today screen. It follows the
/// graph type chosen on the Calendar.
pub fn last_week(app: &App, ui: &mut Ui) {
    let points = daily(&app.data.minutes_by_day(), app.today, 7);
    let target = app.data.daily_target_minutes;
    match View::Week.draws(Kind::from_key(&app.data.graph)) {
        Kind::Pie => types_pie(ui, "today-pie", &points, 150.0),
        kind => {
            let width = ui.available_width().min(620.0);
            let (rect, _) = ui.allocate_exact_size(vec2(width, 170.0), Sense::hover());
            plot(ui, "today-graph", rect, &points, kind, target);
        }
    }
}

/// Grid lines and their times. Returns the plot area and the minutes at its top.
fn axis(ui: &Ui, rect: Rect, biggest: u32) -> (Rect, f32) {
    let step = [15, 30, 60, 120, 180, 240, 360, 600, 1200, 1800]
        .into_iter()
        .find(|s| biggest.div_ceil(*s) <= 5)
        .unwrap_or(3600);
    let lines = biggest.div_ceil(step).max(1);
    let top = (lines * step) as f32;
    let plot = Rect::from_min_max(rect.min + vec2(52.0, 18.0), rect.max - vec2(4.0, 22.0));
    let p = theme::colors();
    for i in 0..=lines {
        let y = plot.bottom() - plot.height() * (i * step) as f32 / top;
        ui.painter()
            .hline(plot.x_range(), y, Stroke::new(1.0_f32, p.rule));
        ui.painter().text(
            pos2(plot.left() - 8.0, y),
            Align2::RIGHT_CENTER,
            theme::minutes(i * step),
            FontId::proportional(11.5),
            p.muted,
        );
    }
    (plot, top)
}

/// The space left for a graph, within sensible limits, keeping room `below`.
fn graph_area(ui: &mut Ui, below: f32) -> Rect {
    let height = (ui.available_height() - below).clamp(170.0, 380.0);
    let width = ui.available_width() - 8.0;
    ui.allocate_exact_size(vec2(width, height), Sense::hover()).0
}

/// A bar standing on `bottom`, rounded at its far end only.
fn bar(ui: &Ui, left: f32, width: f32, bottom: f32, height: f32, color: Color32, rounded: bool) {
    let r = if rounded { 4 } else { 0 };
    let corners = CornerRadius {
        nw: r,
        ne: r,
        sw: 0,
        se: 0,
    };
    let rect = Rect::from_min_max(pos2(left, bottom - height), pos2(left + width, bottom));
    ui.painter().rect_filled(rect, corners, color);
}

fn value_label(ui: &Ui, at: Pos2, minutes: u32) {
    let p = theme::colors();
    let galley = ui.painter().layout_no_wrap(
        theme::minutes(minutes),
        FontId::proportional(11.5),
        p.ink,
    );
    let corner = at - vec2(galley.size().x / 2.0, galley.size().y + 3.0);
    let behind = Rect::from_min_size(corner, galley.size()).expand2(vec2(3.0, 0.0));
    // So it stays readable where a line runs through it.
    ui.painter().rect_filled(behind, 3.0, p.paper);
    ui.painter().galley(corner, galley, p.ink);
}

/// Text under the axis, nudged inwards where it would run off the edge.
fn tick(ui: &Ui, rect: Rect, x: f32, y: f32, text: &str, current: bool) {
    let p = theme::colors();
    let color = if current { p.ink } else { p.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(11.5), color);
    let half = galley.size().x / 2.0;
    let x = x.min(rect.right() - half).max(rect.left() + half);
    ui.painter().galley(pos2(x - half, y), galley, color);
}

fn dashed_target(ui: &Ui, plot: Rect, y: f32) {
    let line = Stroke::new(1.5_f32, theme::colors().ink);
    ui.painter().extend(Shape::dashed_line(
        &[pos2(plot.left(), y), pos2(plot.right(), y)],
        line,
        6.0,
        4.0,
    ));
}

/// A column to hover over, lit while the pointer is in it.
fn column(ui: &mut Ui, id: egui::Id, plot: Rect, bottom: f32, i: usize, slot: f32) -> egui::Response {
    let left = plot.left() + slot * i as f32;
    let area = Rect::from_min_max(pos2(left, plot.top()), pos2(left + slot, bottom));
    let response = ui.interact(area, id.with(i), Sense::hover());
    if response.hovered() {
        ui.painter().rect_filled(area, 4.0, theme::colors().faint);
    }
    response
}

/// The time studied, and how it divides into the four types.
fn breakdown(ui: &mut Ui, title: &str, split: [u32; 4]) {
    ui.label(strong(title));
    ui.label(format!("{} studied", theme::minutes(split.iter().sum())));
    for c in Category::ALL {
        if split[c.index()] > 0 {
            ui.horizontal(|ui| {
                theme::swatch(ui, theme::color(c));
                ui.label(format!("{} {}", c.name(), theme::minutes(split[c.index()])));
            });
        }
    }
}

/// A dot on a line, with a ring of background round it.
fn marker(ui: &Ui, at: Pos2, color: Color32) {
    ui.painter().circle_filled(at, 6.0, theme::colors().paper);
    ui.painter().circle_filled(at, 4.0, color);
}

/// Totals as bars (split into the four types), a line or an area, with the
/// target across them.
fn plot(ui: &mut Ui, id: &str, rect: Rect, points: &[Point], kind: Kind, target: u32) {
    let best = points.iter().map(Point::total).max().unwrap_or(0);
    let (plot, top) = axis(ui, rect, best.max(target));
    let scale = plot.height() / top;
    let slot = plot.width() / points.len() as f32;
    let width = (slot * 0.62).clamp(3.0, 44.0);
    let id = ui.id().with(id);
    let p = theme::colors();
    let middle = |i: usize| plot.left() + slot * (i as f32 + 0.5);

    let responses: Vec<_> = (0..points.len())
        .map(|i| column(ui, id, plot, rect.bottom(), i, slot))
        .collect();

    if kind != Kind::Bars {
        let tops: Vec<Pos2> = points
            .iter()
            .enumerate()
            .map(|(i, point)| pos2(middle(i), plot.bottom() - point.total() as f32 * scale))
            .collect();
        if kind == Kind::Area {
            // The shape under each stretch of line, as triangles. None may be
            // flat: the renderer takes a flat one beside a right-angled one
            // for a whole rectangle, and shades above the line.
            let shade = p.accent.gamma_multiply(0.22);
            let mut mesh = Mesh::default();
            let mut triangle = |corners: [Pos2; 3]| {
                let first = mesh.vertices.len() as u32;
                for at in corners {
                    mesh.colored_vertex(at, shade);
                }
                mesh.add_triangle(first, first + 1, first + 2);
            };
            for pair in tops.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let below = |at: Pos2| pos2(at.x, plot.bottom());
                if b.y < plot.bottom() {
                    triangle([a, b, below(b)]);
                }
                if a.y < plot.bottom() {
                    triangle([a, below(b), below(a)]);
                }
            }
            ui.painter().add(Shape::mesh(mesh));
        }
        ui.painter()
            .add(Shape::line(tops.clone(), Stroke::new(2.0_f32, p.accent)));
        for (i, &at) in tops.iter().enumerate() {
            // Crowded dots would hide the line, so then only two show.
            if slot >= 14.0 || points[i].current || responses[i].hovered() {
                marker(ui, at, p.accent);
            }
        }
    }

    let current = points.iter().position(|point| point.current);
    for (i, point) in points.iter().enumerate() {
        let minutes = point.total();
        if kind == Kind::Bars {
            let x = middle(i) - width / 2.0;
            let last = point.split.iter().rposition(|&m| m > 0);
            let mut bottom = plot.bottom();
            for c in Category::ALL {
                let value = point.split[c.index()];
                if value == 0 {
                    continue;
                }
                let height = value as f32 * scale;
                let end = Some(c.index()) == last;
                // A sliver of background keeps neighbouring types apart.
                let gap = if end { 0.0 } else { 2.0 };
                bar(ui, x, width, bottom, (height - gap).max(1.0), theme::color(c), end);
                bottom -= height;
            }
        }
        // Name only the best and the current one; the rest is a hover away.
        let apart = current.is_none_or(|c| c == i || c.abs_diff(i) as f32 * slot > 52.0);
        if minutes > 0 && (point.current || (minutes == best && apart)) && slot >= 14.0 {
            let y = plot.bottom() - minutes as f32 * scale;
            let lift = if kind == Kind::Bars { 0.0 } else { 4.0 };
            value_label(ui, pos2(middle(i), y - lift), minutes);
        }
    }

    if target > 0 {
        dashed_target(ui, plot, plot.bottom() - target as f32 * scale);
    }

    // Skip labels that would sit on top of each other.
    let every = (48.0 / slot).ceil().max(1.0) as usize;
    let spaced = points.iter().filter(|point| point.tick.is_some()).count() == points.len();
    for (i, (point, response)) in points.iter().zip(responses).enumerate() {
        if let Some(text) = &point.tick
            && (!spaced || (points.len() - 1 - i).is_multiple_of(every))
        {
            tick(ui, rect, middle(i), plot.bottom() + 6.0, text, point.current);
        }
        response.on_hover_ui_at_pointer(|ui| breakdown(ui, &point.title, point.split));
    }
}

fn target_note(ui: &mut Ui, text: &str, minutes: u32) {
    ui.label(muted(format!("Dashed line: {text} of {}", theme::minutes(minutes))));
}

fn type_legend(ui: &mut Ui) {
    for c in Category::ALL {
        theme::swatch(ui, theme::color(c));
        ui.label(c.name());
        ui.add_space(8.0);
    }
}

/// Every point as a row of a table, newest first.
fn numbers(ui: &mut Ui, heading: &str, points: &[Point]) {
    ui.add_space(8.0);
    egui::Grid::new("numbers")
        .num_columns(6)
        .striped(true)
        .spacing(vec2(20.0, 4.0))
        .show(ui, |ui| {
            ui.label(strong(heading));
            for c in Category::ALL {
                ui.label(strong(c.name()));
            }
            ui.label(strong("Total"));
            ui.end_row();
            for point in points.iter().rev() {
                ui.label(&point.title);
                for minutes in point.split {
                    ui.label(theme::minutes(minutes));
                }
                ui.label(strong(theme::minutes(point.total())));
                ui.end_row();
            }
        });
}

/// Total, daily average and the change on the same stretch before it.
fn summary(ui: &mut Ui, days: &Days, today: Date, count: i64) {
    let sum: u32 = (0..count).map(|i| total(days, back(today, i))).sum();
    let before: u32 = (count..count * 2)
        .map(|i| total(days, back(today, i)))
        .sum();
    ui.horizontal_wrapped(|ui| {
        ui.label(strong(format!("{} studied", theme::minutes(sum))).size(18.0));
        ui.label(muted(format!(
            "{} a day on average.",
            theme::minutes(sum / count as u32)
        )));
        compared(ui, sum, before, &format!("the {count} days before"));
    });
}

/// The last 7 or 30 days.
fn recent_days(app: &App, ui: &mut Ui, days: &Days, count: i64) {
    summary(ui, days, app.today, count);
    let target = app.data.daily_target_minutes;
    let points = daily(days, app.today, count);
    let view = if count <= 7 { View::Week } else { View::Month };
    let kind = view.draws(Kind::from_key(&app.data.graph));
    if kind == Kind::Pie {
        let height = (ui.available_height() - 40.0).clamp(170.0, 300.0);
        types_pie(ui, "days-pie", &points, height);
    } else {
        let rect = graph_area(ui, 40.0);
        plot(ui, "days", rect, &points, kind, target);
        ui.horizontal_wrapped(|ui| {
            if kind == Kind::Bars {
                type_legend(ui);
            }
            target_note(ui, "daily target", target);
        });
    }
    if app.calendar.graphs.numbers {
        numbers(ui, "Day", &points);
    }
}

/// Twelve weeks: weekly totals, or a candle for how each week went.
fn quarter(app: &App, ui: &mut Ui, days: &Days) {
    let today = app.today;
    let target = app.data.daily_target_minutes;
    let (points, totals): (Vec<Point>, Vec<Vec<u32>>) = weekly(days, today).into_iter().unzip();
    let kind = View::Quarter.draws(Kind::from_key(&app.data.graph));
    let sum: u32 = points.iter().map(Point::total).sum();
    let so_far = u32::from(today.weekday().to_monday_zero_offset() as u8) + 1;
    let count = 7 * u32::from(WEEKS - 1) + so_far;
    ui.horizontal_wrapped(|ui| {
        ui.label(strong(format!("{} studied", theme::minutes(sum))).size(18.0));
        ui.label(muted(format!(
            "{} a week on average.",
            theme::minutes(sum * 7 / count)
        )));
    });
    match kind {
        Kind::Candles => {
            let shapes: Vec<Option<Candle>> = totals.iter().map(|t| candle(t)).collect();
            let rect = graph_area(ui, 80.0);
            candles(ui, rect, &points, &shapes, target);
            candle_legend(ui, target);
            if app.calendar.graphs.numbers {
                candle_numbers(ui, &points, &shapes);
            }
            return;
        }
        Kind::Pie => {
            let height = (ui.available_height() - 40.0).clamp(170.0, 300.0);
            types_pie(ui, "weeks-pie", &points, height);
        }
        _ => {
            let rect = graph_area(ui, 40.0);
            plot(ui, "quarter", rect, &points, kind, target * 7);
            ui.horizontal_wrapped(|ui| {
                if kind == Kind::Bars {
                    type_legend(ui);
                }
                target_note(ui, "a week at your daily target,", target * 7);
            });
        }
    }
    if app.calendar.graphs.numbers {
        numbers(ui, "Week", &points);
    }
}

/// Hollow and green for a week that ended higher than it began, solid and red
/// for one that ended lower.
fn candle_body(ui: &Ui, rect: Rect, rose: bool) {
    let p = theme::colors();
    if rose {
        ui.painter().rect(
            rect,
            2.0,
            p.paper,
            Stroke::new(2.0_f32, p.success),
            StrokeKind::Inside,
        );
    } else {
        ui.painter().rect_filled(rect, 2.0, p.danger);
    }
}

fn candles(
    ui: &mut Ui,
    rect: Rect,
    points: &[Point],
    shapes: &[Option<Candle>],
    target: u32,
) {
    let best = shapes.iter().flatten().map(|c| c.high).max().unwrap_or(0);
    let (plot, top) = axis(ui, rect, best.max(target));
    let scale = plot.height() / top;
    let slot = plot.width() / points.len() as f32;
    let width = (slot * 0.5).clamp(5.0, 26.0);
    let id = ui.id().with("candles");
    let y = |minutes: u32| plot.bottom() - minutes as f32 * scale;
    let every = (48.0 / slot).ceil().max(1.0) as usize;
    let p = theme::colors();

    if target > 0 {
        dashed_target(ui, plot, y(target));
    }
    for (i, (point, shape)) in points.iter().zip(shapes).enumerate() {
        let response = column(ui, id, plot, rect.bottom(), i, slot);
        let x = plot.left() + slot * (i as f32 + 0.5);
        if (points.len() - 1 - i).is_multiple_of(every)
            && let Some(text) = &point.tick
        {
            tick(ui, rect, x, plot.bottom() + 6.0, text, point.current);
        }
        let Some(c) = shape.as_ref().filter(|c| c.high > 0) else {
            response.on_hover_ui_at_pointer(|ui| {
                ui.label(strong(&point.title));
                ui.label("Nothing studied");
            });
            continue;
        };
        let rose = c.close >= c.open;
        let color = if rose { p.success } else { p.danger };
        let (upper, lower) = (y(c.open.max(c.close)), y(c.open.min(c.close)));
        let line = Stroke::new(2.0_f32, color);
        ui.painter().vline(x, y(c.high)..=upper, line);
        ui.painter().vline(x, lower..=y(c.low), line);
        // A week that began and ended alike still shows a sliver.
        let body = Rect::from_min_max(
            pos2(x - width / 2.0, upper),
            pos2(x + width / 2.0, lower.max(upper + 3.0)),
        );
        candle_body(ui, body, rose);
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(strong(&point.title));
            ui.label(format!("Monday: {}", theme::minutes(c.open)));
            let end = if point.current { "Today" } else { "Sunday" };
            ui.label(format!("{end}: {}", theme::minutes(c.close)));
            ui.label(format!("Best day: {}", theme::minutes(c.high)));
            ui.label(format!("Lightest day: {}", theme::minutes(c.low)));
        });
    }
}

fn candle_legend(ui: &mut Ui, target: u32) {
    ui.horizontal_wrapped(|ui| {
        for (rose, text) in [(true, "Ended higher than Monday"), (false, "Ended lower")] {
            let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
            candle_body(ui, rect, rose);
            ui.label(text);
            ui.add_space(8.0);
        }
        target_note(ui, "daily target", target);
    });
    ui.label(muted(
        "One candle is one week. The box runs from Monday's study time to Sunday's (today's, \
         this week). The thin line reaches from your lightest day to your best.",
    ));
}

fn candle_numbers(ui: &mut Ui, points: &[Point], shapes: &[Option<Candle>]) {
    ui.add_space(8.0);
    egui::Grid::new("candle-numbers")
        .num_columns(5)
        .striped(true)
        .spacing(vec2(20.0, 4.0))
        .show(ui, |ui| {
            for heading in ["Week", "Monday", "Sunday or today", "Best day", "Lightest day"] {
                ui.label(strong(heading));
            }
            ui.end_row();
            for (point, shape) in points.iter().zip(shapes).rev() {
                let Some(c) = shape else { continue };
                ui.label(&point.title);
                for minutes in [c.open, c.close, c.high, c.low] {
                    ui.label(theme::minutes(minutes));
                }
                ui.end_row();
            }
        });
}

struct Slice {
    name: String,
    minutes: u32,
    color: Color32,
}

/// A ring cut into shares, with the total in the middle and a list beside it.
fn pie(ui: &mut Ui, id: &str, slices: &[Slice], height: f32) {
    let sum: u32 = slices.iter().map(|s| s.minutes).sum();
    if sum == 0 {
        ui.label(muted("Nothing studied in this stretch yet."));
        return;
    }
    let p = theme::colors();
    let share = |minutes: u32| (u64::from(minutes) * 100 + u64::from(sum) / 2) / u64::from(sum);
    ui.horizontal(|ui| {
        let side = height.min(ui.available_width() * 0.5);
        let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let center = rect.center();
        let outer = side / 2.0 - 6.0;
        let thick = outer * 0.38;
        let radius = outer - thick / 2.0;
        let at = |turn: f32, r: f32| {
            let a = TAU * (turn - 0.25);
            center + vec2(a.cos(), a.sin()) * r
        };

        // Which share the pointer is on, as a part of a turn from the top.
        let pointed = response.hover_pos().and_then(|pos| {
            let v = pos - center;
            let from_middle = v.length();
            (from_middle >= outer - thick - 4.0 && from_middle <= outer + 6.0)
                .then(|| (v.y.atan2(v.x) / TAU + 0.25).rem_euclid(1.0))
        });

        let mut start = 0.0;
        let mut edges = Vec::new();
        let mut hovered = None;
        for (i, slice) in slices.iter().enumerate() {
            if slice.minutes == 0 {
                continue;
            }
            let part = slice.minutes as f32 / sum as f32;
            let end = start + part;
            let lit = pointed.is_some_and(|t| t >= start && t < end);
            if lit {
                hovered = Some(i);
            }
            let steps = (part * 180.0).ceil().max(2.0) as usize;
            let points = (0..=steps)
                .map(|s| at(start + part * s as f32 / steps as f32, radius))
                .collect();
            let grow = if lit { 8.0 } else { 0.0 };
            ui.painter()
                .add(Shape::line(points, Stroke::new(thick + grow, slice.color)));
            edges.push(start);
            start = end;
        }
        // Gaps of background between neighbours.
        if edges.len() > 1 {
            for turn in edges {
                ui.painter().line_segment(
                    [at(turn, outer - thick - 5.0), at(turn, outer + 5.0)],
                    Stroke::new(2.0_f32, p.paper),
                );
            }
        }
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            theme::minutes(sum),
            FontId::new((side * 0.1).clamp(14.0, 24.0), theme::semibold()),
            p.ink,
        );
        if let Some(slice) = hovered.map(|i| &slices[i]) {
            response.on_hover_ui_at_pointer(|ui| {
                ui.label(strong(&slice.name));
                ui.label(format!(
                    "{}, {}%",
                    theme::minutes(slice.minutes),
                    share(slice.minutes)
                ));
            });
        }

        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.add_space((side / 2.0 - 13.0 * slices.len() as f32).max(0.0));
            egui::Grid::new(id)
                .num_columns(3)
                .spacing(vec2(14.0, 4.0))
                .show(ui, |ui| {
                    for slice in slices {
                        ui.horizontal(|ui| {
                            theme::swatch(ui, slice.color);
                            ui.label(&slice.name);
                        });
                        ui.label(strong(theme::minutes(slice.minutes)));
                        ui.label(muted(format!("{}%", share(slice.minutes))));
                        ui.end_row();
                    }
                });
        });
    });
}

/// The share of each type of study over the points given.
fn types_pie(ui: &mut Ui, id: &str, points: &[Point], height: f32) {
    let slices: Vec<Slice> = Category::ALL
        .into_iter()
        .map(|c| Slice {
            name: c.name().to_owned(),
            minutes: points.iter().map(|p| p.split[c.index()]).sum(),
            color: theme::color(c),
        })
        .collect();
    pie(ui, id, &slices, height);
}

/// Colours that stay apart from one another, for subjects.
fn subject_color(i: usize) -> Color32 {
    const LIGHT: [u32; 8] = [
        0x257DE0, 0xF47230, 0x00B894, 0xF2A600, 0xEE7FAC, 0x008A17, 0x6A4CE2, 0xEC4647,
    ];
    const DARK: [u32; 8] = [
        0x338CED, 0xE76624, 0x00A888, 0xD28E05, 0xE24D8B, 0x0AAC23, 0x9887EF, 0xEB6263,
    ];
    let hex = if theme::colors().dark { DARK } else { LIGHT }[i % 8];
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Each subject's share of the last 30 days, the smallest gathered together
/// when there are too many to tell apart.
fn subject_slices(app: &App, now: &HashMap<Id, u32>) -> Vec<Slice> {
    let subjects = &app.data.subjects;
    let mut studied: Vec<(usize, u32)> = subjects
        .iter()
        .enumerate()
        .filter_map(|(i, s)| now.get(&s.id).map(|&m| (i, m)))
        .filter(|&(_, m)| m > 0)
        .collect();
    let mut rest = 0;
    if studied.len() > 8 {
        studied.sort_by_key(|&(_, m)| std::cmp::Reverse(m));
        rest = studied.split_off(7).iter().map(|&(_, m)| m).sum();
        studied.sort_by_key(|&(i, _)| i);
    }
    let mut slices: Vec<Slice> = studied
        .iter()
        .enumerate()
        .map(|(shown, &(i, minutes))| Slice {
            name: subjects[i].name.clone(),
            minutes,
            // A subject keeps its colour as long as there are enough to go round.
            color: subject_color(if subjects.len() <= 8 { i } else { shown }),
        })
        .collect();
    if rest > 0 {
        slices.push(Slice {
            name: "Other".to_owned(),
            minutes: rest,
            color: theme::colors().muted,
        });
    }
    slices
}

fn week_name(weeks_ago: u16, start: Date) -> String {
    match weeks_ago {
        0 => "This week".into(),
        1 => "Last week".into(),
        _ => format!("Week of {}", start.strftime("%-d %b")),
    }
}

/// Two chosen weeks, day by day.
fn weeks(app: &mut App, ui: &mut Ui, days: &Days) {
    let today = app.today;
    let p = theme::colors();
    let kind = View::Weeks.draws(Kind::from_key(&app.data.graph));
    let colors = [p.accent, p.muted.lerp_to_gamma(p.paper, 0.45)];
    let start = |ago: u16| back(monday(today), 7 * i64::from(ago));

    // The choosers double as the legend.
    ui.horizontal_wrapped(|ui| {
        for (side, color) in colors.into_iter().enumerate() {
            let ago = &mut app.calendar.graphs.weeks_ago[side];
            theme::swatch(ui, color);
            if ui.button("<").on_hover_text("An earlier week").clicked() {
                *ago = (*ago + 1).min(520);
            }
            let name = week_name(*ago, start(*ago));
            ui.add_sized(vec2(110.0, 20.0), egui::Label::new(strong(name)));
            if ui
                .add_enabled(*ago > 0, egui::Button::new(">"))
                .on_hover_text("A later week")
                .clicked()
            {
                *ago -= 1;
            }
            if side == 0 {
                ui.add_space(8.0);
                ui.label(muted("against"));
                ui.add_space(8.0);
            }
        }
    });

    let ago = app.calendar.graphs.weeks_ago;
    let starts = ago.map(start);
    let week = |from: Date| -> [u32; 7] {
        std::array::from_fn(|i| total(days, back(from, -(i as i64))))
    };
    let values = starts.map(week);
    let names = [week_name(ago[0], starts[0]), week_name(ago[1], starts[1])];
    let sums = values.map(|v| v.iter().sum::<u32>());
    let so_far = usize::from(today.weekday().to_monday_zero_offset() as u8) + 1;
    ui.horizontal_wrapped(|ui| {
        for side in 0..2 {
            ui.label(strong(format!(
                "{}: {}",
                names[side],
                theme::minutes(sums[side])
            )));
            ui.add_space(12.0);
        }
        // A week still going is fairest compared up to the same weekday.
        if ago.contains(&0) && ago[0] != ago[1] {
            let [a, b] = values.map(|v| v[..so_far].iter().sum::<u32>());
            let day = today.strftime("%A").to_string();
            compared(ui, a, b, &format!("{} by {day}", names[1].to_lowercase()));
        } else {
            compared(ui, sums[0], sums[1], &names[1].to_lowercase());
        }
    });

    let biggest = values.iter().flatten().copied().max().unwrap_or(0);
    let rect = graph_area(ui, 40.0);
    let (plot, top) = axis(ui, rect, biggest.max(60));
    let scale = plot.height() / top;
    let slot = plot.width() / 7.0;
    let width = (slot * 0.34).min(30.0);
    let id = ui.id().with("weekdays");
    let responses: Vec<_> = (0..7)
        .map(|i| column(ui, id, plot, rect.bottom(), i, slot))
        .collect();
    let at = |side: usize, i: usize| {
        pos2(
            plot.left() + slot * (i as f32 + 0.5),
            plot.bottom() - values[side][i] as f32 * scale,
        )
    };
    if kind == Kind::Line {
        // The earlier choice goes underneath.
        for side in [1, 0] {
            // Days still to come are not zeros.
            let days_in = if ago[side] == 0 { so_far } else { 7 };
            let line: Vec<Pos2> = (0..days_in).map(|i| at(side, i)).collect();
            ui.painter()
                .add(Shape::line(line.clone(), Stroke::new(2.0_f32, colors[side])));
            for point in line {
                marker(ui, point, colors[side]);
            }
        }
    }
    for (i, response) in responses.into_iter().enumerate() {
        let middle = plot.left() + slot * (i as f32 + 0.5);
        if kind == Kind::Bars {
            for side in 0..2 {
                let x = if side == 0 { middle - width - 1.0 } else { middle + 1.0 };
                let height = values[side][i] as f32 * scale;
                if height > 0.0 {
                    bar(ui, x, width, plot.bottom(), height, colors[side], true);
                    if slot >= 100.0 {
                        let at = pos2(x + width / 2.0, plot.bottom() - height);
                        value_label(ui, at, values[side][i]);
                    }
                }
            }
        }
        let name = &WEEKDAYS[i][..3];
        tick(ui, rect, middle, plot.bottom() + 6.0, name, false);
        response.on_hover_ui_at_pointer(|ui| {
            for side in 0..2 {
                let day = back(starts[side], -(i as i64));
                ui.horizontal(|ui| {
                    theme::swatch(ui, colors[side]);
                    ui.label(format!(
                        "{}: {}",
                        theme::date(day),
                        theme::minutes(values[side][i])
                    ));
                });
            }
        });
    }

    if app.calendar.graphs.numbers {
        ui.add_space(8.0);
        egui::Grid::new("week-numbers")
            .num_columns(3)
            .striped(true)
            .spacing(vec2(24.0, 4.0))
            .show(ui, |ui| {
                ui.label(strong("Day"));
                ui.label(strong(&names[0]));
                ui.label(strong(&names[1]));
                ui.end_row();
                for (i, day) in WEEKDAYS.iter().enumerate() {
                    ui.label(*day);
                    ui.label(theme::minutes(values[0][i]));
                    ui.label(theme::minutes(values[1][i]));
                    ui.end_row();
                }
            });
    }
}

/// Each subject, the last 30 days against the 30 before.
fn subjects(app: &App, ui: &mut Ui) {
    let today = app.today;
    let now = app.data.subject_minutes(back(today, 29), today);
    let before = app.data.subject_minutes(back(today, 59), back(today, 30));
    if View::Subjects.draws(Kind::from_key(&app.data.graph)) == Kind::Pie {
        ui.label(muted("Each subject's share of the last 30 days."));
        ui.add_space(4.0);
        let height = (ui.available_height() - 16.0).clamp(170.0, 300.0);
        pie(ui, "subject-pie", &subject_slices(app, &now), height);
        return;
    }
    let mut rows: Vec<(&str, u32, u32)> = app
        .data
        .subjects
        .iter()
        .map(|s| {
            let get = |m: &HashMap<Id, u32>| m.get(&s.id).copied().unwrap_or(0);
            (s.name.as_str(), get(&now), get(&before))
        })
        .filter(|r| r.1 > 0 || r.2 > 0)
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse((r.1, r.2)));
    if rows.is_empty() {
        ui.label(muted(
            "No study logged in the last 60 days. Log a session or use the timer and it shows up here.",
        ));
        return;
    }
    let p = theme::colors();
    let colors = [p.accent, p.muted.lerp_to_gamma(p.paper, 0.45)];
    ui.horizontal_wrapped(|ui| {
        theme::swatch(ui, colors[0]);
        ui.label("Last 30 days");
        ui.add_space(8.0);
        theme::swatch(ui, colors[1]);
        ui.label("The 30 days before");
    });
    ui.add_space(4.0);
    let biggest = rows.iter().map(|r| r.1.max(r.2)).max().unwrap_or(1) as f32;
    for (name, a, b) in rows {
        let size = vec2(ui.available_width() - 8.0, 40.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter();
        let p = theme::colors();
        if response.hovered() {
            painter.rect_filled(rect, 4.0, p.faint);
        }
        painter
            .with_clip_rect(Rect::from_min_size(rect.min, vec2(142.0, rect.height())))
            .text(
                rect.left_center() + vec2(4.0, 0.0),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.5),
                p.ink,
            );
        let from = rect.left() + 150.0;
        let room = (rect.width() - 150.0 - 150.0).max(40.0);
        for (i, (value, color)) in [(a, colors[0]), (b, colors[1])].into_iter().enumerate() {
            let top = rect.top() + 9.0 + 12.0 * i as f32;
            let length = (value as f32 / biggest * room).max(if value > 0 { 2.0 } else { 0.0 });
            let corners = CornerRadius {
                nw: 0,
                sw: 0,
                ne: 4,
                se: 4,
            };
            let bar = Rect::from_min_size(pos2(from, top), vec2(length, 10.0));
            painter.rect_filled(bar, corners, color);
        }
        let right = from + a.max(b) as f32 / biggest * room + 8.0;
        painter.text(
            pos2(right, rect.center().y),
            Align2::LEFT_CENTER,
            format!("{}, was {}", theme::minutes(a), theme::minutes(b)),
            FontId::proportional(12.0),
            p.ink,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_graph_type_that_does_not_suit_a_view_falls_back_to_bars() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_key(kind.key()), kind);
        }
        assert_eq!(Kind::from_key("something newer"), Kind::Bars);
        assert_eq!(View::Quarter.draws(Kind::Candles), Kind::Candles);
        assert_eq!(View::Week.draws(Kind::Candles), Kind::Bars);
        assert_eq!(View::Week.draws(Kind::Line), Kind::Line);
        assert_eq!(View::Weeks.draws(Kind::Pie), Kind::Bars);
        assert_eq!(View::Subjects.draws(Kind::Pie), Kind::Pie);
    }

    #[test]
    fn weeks_run_monday_to_today() {
        // A Wednesday, so this week has three days so far.
        let today = date(2026, 12, 30);
        let mut days = Days::new();
        days.insert(date(2026, 12, 28), [20, 0, 0, 0]);
        days.insert(date(2026, 12, 29), [0, 90, 0, 0]);
        days.insert(date(2026, 12, 30), [0, 0, 45, 0]);
        days.insert(date(2026, 12, 27), [0, 0, 0, 30]);
        let all = weekly(&days, today);
        assert_eq!(all.len(), usize::from(WEEKS));
        let (this, totals) = &all[11];
        assert_eq!(this.split, [20, 90, 45, 0]);
        assert!(this.current);
        assert_eq!(
            candle(totals),
            Some(Candle {
                open: 20,
                close: 45,
                high: 90,
                low: 20
            })
        );
        // Sunday belongs to the week before.
        let (last, totals) = &all[10];
        assert_eq!(last.total(), 30);
        assert_eq!(totals.len(), 7);
        assert_eq!(candle(&[]), None);
    }
}
