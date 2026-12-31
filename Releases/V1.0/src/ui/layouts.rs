//! The four ways of arranging the app: where the tabs, the progress and the
//! timer sit. The screens themselves are the same in all of them.

use egui::{
    Align, Align2, Color32, FontId, Layout, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::{progress, timer};
use crate::app::{App, Tab};
use crate::theme::{self, muted, strong};

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Tabs,
    Sidebar,
    Dock,
    Ring,
}

impl Style {
    pub const ALL: [Style; 4] = [Style::Tabs, Style::Sidebar, Style::Dock, Style::Ring];

    /// What is saved in the data file.
    pub fn key(self) -> &'static str {
        match self {
            Style::Tabs => "tabs",
            Style::Sidebar => "sidebar",
            Style::Dock => "bottom",
            Style::Ring => "ring",
        }
    }

    /// A name this version doesn't know gives the first layout.
    pub fn from_key(key: &str) -> Style {
        Style::ALL
            .into_iter()
            .find(|s| s.key() == key)
            .unwrap_or(Style::Tabs)
    }

    pub fn name(self) -> &'static str {
        match self {
            Style::Tabs => "Top tabs",
            Style::Sidebar => "Sidebar",
            Style::Dock => "Bottom bar",
            Style::Ring => "Progress ring",
        }
    }
}

/// Tab, full name, short name.
const TABS: [(Tab, &str, &str); 6] = [
    (Tab::Today, "Today", "Today"),
    (Tab::Journal, "Journal", "Journal"),
    (Tab::Topics, "Topic progress", "Progress"),
    (Tab::Calendar, "Calendar", "Calendar"),
    (Tab::Exams, "Exams and tests", "Exams"),
    (Tab::Subjects, "Subjects", "Subjects"),
];

fn bar_frame(top: i8, bottom: i8) -> egui::Frame {
    egui::Frame::new()
        .fill(theme::colors().surface)
        .inner_margin(egui::Margin {
            left: 20,
            right: 20,
            top,
            bottom,
        })
}

pub fn show(app: &mut App, ui: &mut Ui) {
    match Style::from_key(&app.data.layout) {
        Style::Tabs => {
            egui::Panel::top("header")
                .frame(bar_frame(14, 0))
                .show_inside(ui, |ui| {
                    progress::header(app, ui, true);
                    ui.add_space(4.0);
                    tab_row(app, ui, timer::controls);
                });
        }
        Style::Sidebar => {
            egui::Panel::left("side")
                .exact_size(184.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme::colors().surface)
                        .inner_margin(egui::Margin::same(10)),
                )
                .show_inside(ui, |ui| sidebar(app, ui));
            egui::Panel::top("side-header")
                .frame(bar_frame(12, 8))
                .show_inside(ui, |ui| progress::header(app, ui, false));
        }
        Style::Dock => {
            egui::Panel::top("dock-header")
                .frame(bar_frame(14, 8))
                .show_inside(ui, |ui| progress::header(app, ui, true));
            egui::Panel::bottom("dock")
                .exact_size(84.0)
                .frame(egui::Frame::new().fill(theme::colors().surface))
                .show_inside(ui, |ui| dock(app, ui));
        }
        Style::Ring => {
            let narrow = ui.available_width() < 900.0;
            egui::Panel::right(if narrow { "ring-narrow" } else { "ring" })
                .exact_size(if narrow { 226.0 } else { 262.0 })
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme::colors().surface)
                        .inner_margin(egui::Margin::same(14)),
                )
                .show_inside(ui, |ui| ring_panel(app, ui));
            egui::Panel::top("ring-tabs")
                .frame(bar_frame(8, 0))
                .show_inside(ui, |ui| {
                    tab_row(app, ui, |app, ui| app.settings_button(ui));
                });
        }
    }

    let frame = egui::Frame::new()
        .fill(theme::colors().paper)
        .inner_margin(egui::Margin::symmetric(20, 10));
    egui::CentralPanel::default()
        .frame(frame)
        .show_inside(ui, |ui| app.content(ui));
}

/// Tabs along the top, with something else at the right-hand end.
fn tab_row(app: &mut App, ui: &mut Ui, end: impl FnOnce(&mut App, &mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        // The long names don't fit beside the ring or timer in a small window.
        let short = ui.available_width() < 820.0;
        for (tab, name, brief) in TABS {
            let selected = app.tab == tab;
            let name = if short { brief } else { name };
            let text = if selected { strong(name) } else { muted(name) };
            let button = egui::Button::new(text)
                .frame(false)
                .min_size(vec2(0.0, 32.0));
            let glow = ui.painter().add(Shape::Noop);
            let response = ui.add(button);
            if response.hovered() {
                let patch = response.rect.expand2(vec2(7.0, 0.0));
                let p = theme::colors();
                let edge = Stroke::new(1.0_f32, p.glow);
                ui.painter().set(
                    glow,
                    egui::epaint::RectShape::new(patch, 7.0, p.hover, edge, StrokeKind::Inside),
                );
            }
            if selected {
                let mut line = response.rect;
                line.min.y = line.max.y - 3.0;
                ui.painter().rect_filled(line, 0.0, theme::colors().ink);
            }
            if response.clicked() {
                app.tab = tab;
            }
            ui.add_space(if short { 4.0 } else { 12.0 });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| end(app, ui));
    });
}

fn sidebar(app: &mut App, ui: &mut Ui) {
    ui.add_space(4.0);
    ui.label(strong("Study Tracker").size(18.0));
    ui.add_space(10.0);
    for (tab, name, _) in TABS {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
        let selected = app.tab == tab;
        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 7.0, theme::colors().selection);
        } else if response.hovered() {
            painter.rect_filled(rect, 7.0, theme::colors().hover);
        }
        if response.hovered() {
            let edge = Stroke::new(1.5_f32, theme::colors().glow);
            painter.rect_stroke(rect, 7.0, edge, StrokeKind::Inside);
        }
        let ink = if selected || response.hovered() {
            theme::colors().ink
        } else {
            theme::colors().muted
        };
        icon(painter, pos2(rect.left() + 19.0, rect.center().y), tab, ink);
        let font = if selected {
            FontId::new(14.5, theme::semibold())
        } else {
            FontId::proportional(14.5)
        };
        painter.text(
            pos2(rect.left() + 37.0, rect.center().y),
            Align2::LEFT_CENTER,
            name,
            font,
            ink,
        );
        if response.clicked() {
            app.tab = tab;
        }
    }
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        app.settings_button(ui);
        ui.add_space(8.0);
        ui.with_layout(Layout::top_down(Align::Min), |ui| timer::block(app, ui));
    });
}

/// Tabs on a bar along the bottom, with the timer in the middle.
fn dock(app: &mut App, ui: &mut Ui) {
    let area = ui.max_rect();
    ui.painter().hline(
        area.x_range(),
        area.top(),
        Stroke::new(1.0_f32, theme::colors().rule),
    );
    /// Room kept in the middle for the timer and the buttons beside it.
    const MIDDLE: f32 = 280.0;
    let side = (area.width() - MIDDLE) / 2.0;
    let groups = [
        (area.left(), &TABS[..3]),
        (area.right() - side, &TABS[3..]),
    ];
    for (left, tabs) in groups {
        let width = (side / tabs.len() as f32).min(96.0);
        let start = left + (side - width * tabs.len() as f32) / 2.0;
        for (i, &(tab, name, brief)) in tabs.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(start + width * i as f32 + 2.0, area.top() + 10.0),
                vec2(width - 4.0, 62.0),
            );
            let response = ui.interact(rect, ui.id().with(brief), Sense::click());
            let selected = app.tab == tab;
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 10.0, theme::colors().selection);
            } else if response.hovered() {
                painter.rect_filled(rect, 10.0, theme::colors().hover);
            }
            if response.hovered() {
                let edge = Stroke::new(1.5_f32, theme::colors().glow);
                painter.rect_stroke(rect, 10.0, edge, StrokeKind::Inside);
            }
            let ink = if selected || response.hovered() {
                theme::colors().ink
            } else {
                theme::colors().muted
            };
            icon(painter, pos2(rect.center().x, rect.top() + 22.0), tab, ink);
            painter.text(
                pos2(rect.center().x, rect.bottom() - 14.0),
                Align2::CENTER_CENTER,
                brief,
                FontId::proportional(12.5),
                ink,
            );
            if response.on_hover_text(name).clicked() {
                app.tab = tab;
            }
        }
    }
    timer::dock(app, ui, area.center());
}

fn ring_panel(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .id_salt("ring-panel")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Leave room underneath for the timer's buttons in a short window.
            let diameter = (ui.available_width() - 16.0)
                .min(ui.available_height() - 330.0)
                .clamp(130.0, 200.0);
            progress::ring(app, ui, diameter);
            ui.separator();
            timer::block(app, ui);
        });
}

/// Small line drawings for the six screens, about 18 points across.
fn icon(painter: &egui::Painter, c: Pos2, tab: Tab, color: Color32) {
    let line = Stroke::new(1.7_f32, color);
    let at = |x: f32, y: f32| c + vec2(x, y);
    let path = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            line,
        ));
    };
    match tab {
        // A house.
        Tab::Today => {
            path(&[(-9.0, -1.0), (0.0, -9.0), (9.0, -1.0)]);
            path(&[(-6.5, -2.0), (-6.5, 8.0), (6.5, 8.0), (6.5, -2.0)]);
        }
        // An open book.
        Tab::Journal => {
            path(&[(0.0, -6.0), (0.0, 8.0)]);
            path(&[(0.0, -6.0), (-4.0, -8.0), (-9.0, -7.0), (-9.0, 6.0), (-4.0, 5.5), (0.0, 8.0)]);
            path(&[(0.0, -6.0), (4.0, -8.0), (9.0, -7.0), (9.0, 6.0), (4.0, 5.5), (0.0, 8.0)]);
        }
        // Three bars.
        Tab::Topics => {
            for (x, top) in [(-6.5, 1.0), (0.0, -8.0), (6.5, -3.0)] {
                painter.rect_filled(Rect::from_min_max(at(x - 2.0, top), at(x + 2.0, 8.0)), 1.0, color);
            }
        }
        // A clipboard with a tick.
        Tab::Exams => {
            painter.rect_stroke(
                Rect::from_min_max(at(-7.0, -7.0), at(7.0, 9.0)),
                2.0,
                line,
                StrokeKind::Middle,
            );
            painter.rect_filled(Rect::from_min_max(at(-3.5, -9.0), at(3.5, -5.0)), 1.0, color);
            path(&[(-3.5, 2.0), (-1.0, 4.5), (4.0, -1.0)]);
        }
        // A calendar page.
        Tab::Calendar => {
            painter.rect_stroke(
                Rect::from_min_max(at(-8.0, -6.0), at(8.0, 8.0)),
                2.0,
                line,
                StrokeKind::Middle,
            );
            path(&[(-8.0, -1.5), (8.0, -1.5)]);
            path(&[(-4.0, -9.0), (-4.0, -4.0)]);
            path(&[(4.0, -9.0), (4.0, -4.0)]);
            for (x, y) in [(-4.0, 2.0), (0.0, 2.0), (4.0, 2.0), (-4.0, 5.0), (0.0, 5.0)] {
                painter.circle_filled(at(x, y), 1.1, color);
            }
        }
        // A list.
        Tab::Subjects => {
            for y in [-6.0, 0.0, 6.0] {
                painter.circle_filled(at(-7.0, y), 1.6, color);
                path(&[(-2.0, y), (9.0, y)]);
            }
        }
    }
}

/// A thumbnail of a layout for the settings menu.
pub fn sample(ui: &mut Ui, style: Style) {
    let (rect, _): (Rect, Response) = ui.allocate_exact_size(vec2(36.0, 24.0), Sense::hover());
    let painter = ui.painter();
    let p = theme::colors();
    painter.rect(rect, 3.0, p.paper, Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
    let inner = rect.shrink(3.0);
    let block = |x0: f32, y0: f32, x1: f32, y1: f32, color: Color32| {
        let r = Rect::from_min_max(
            inner.min + vec2(x0 * inner.width(), y0 * inner.height()),
            inner.min + vec2(x1 * inner.width(), y1 * inner.height()),
        );
        painter.rect_filled(r, 1.0, color);
    };
    match style {
        Style::Tabs => {
            block(0.0, 0.0, 1.0, 0.17, p.success);
            block(0.0, 0.3, 1.0, 0.46, p.muted);
        }
        Style::Sidebar => {
            block(0.0, 0.0, 0.28, 1.0, p.muted);
            block(0.38, 0.0, 1.0, 0.18, p.success);
        }
        Style::Dock => {
            block(0.0, 0.0, 1.0, 0.18, p.success);
            block(0.0, 0.74, 1.0, 1.0, p.muted);
            painter.circle_filled(pos2(inner.center().x, inner.bottom() - 4.0), 4.0, p.accent);
        }
        Style::Ring => {
            block(0.0, 0.0, 0.55, 0.18, p.muted);
            painter.circle_stroke(
                pos2(inner.right() - 6.5, inner.center().y - 1.0),
                5.0,
                Stroke::new(2.5_f32, p.success),
            );
        }
    }
}
