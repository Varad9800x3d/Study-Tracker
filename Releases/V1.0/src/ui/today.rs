//! The home screen: log study, see what's coming and what's being ignored.

use egui::{Align, Layout, Ui, vec2};

use super::graphs;
use super::journal::{self, RowAction};
use super::log_form::Outcome;
use super::setup;
use crate::app::{App, Tab};
use crate::model::{Session, days_between};
use crate::theme::{self, muted, strong};

pub fn show(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .id_salt("today")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if app.data.topic_count() == 0 {
                getting_started(app, ui);
                return;
            }
            // Two columns when the form fits beside the lists.
            let width = ui.available_width();
            if width >= 795.0 {
                const GAP: f32 = 30.0;
                let left = ((width - GAP) / 2.0).max(440.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let column = |ui: &mut Ui, width: f32, content: &mut dyn FnMut(&mut Ui)| {
                        ui.allocate_ui_with_layout(
                            vec2(width, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(width);
                                ui.spacing_mut().item_spacing.x = 8.0;
                                content(ui);
                            },
                        );
                    };
                    column(ui, left, &mut |ui| log_section(app, ui));
                    ui.add_space(GAP);
                    column(ui, width - GAP - left, &mut |ui| {
                        coming_up(app, ui);
                        attention(app, ui);
                    });
                });
            } else {
                log_section(app, ui);
                coming_up(app, ui);
                attention(app, ui);
            }
            ui.add_space(10.0);
            todays_sessions(app, ui);
            ui.add_space(10.0);
            theme::heading(ui, "Last 7 days");
            graphs::last_week(app, ui);
        });
}

fn getting_started(app: &mut App, ui: &mut Ui) {
    let (title, intro, button) = if app.data.subjects.is_empty() {
        (
            "Start with your syllabus",
            "Add a subject, then the topics inside it. After that you can:",
            "Add a subject",
        )
    } else {
        (
            "Add your topics",
            "Open a subject and add what you're studying in it. After that you can:",
            "Add topics",
        )
    };
    theme::heading(ui, title);
    ui.label(intro);
    for line in [
        "log each study session under concepts, formulas, questions or revision",
        "schedule exams and tests that cover several subjects",
        "see which topics you haven't touched in a while",
    ] {
        ui.horizontal(|ui| {
            theme::swatch(ui, theme::colors().muted);
            ui.label(line);
        });
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if theme::primary_button(ui, true, "Use a ready-made list").clicked() {
            setup::open(app, false);
        }
        if ui.button(button).clicked() {
            app.tab = Tab::Subjects;
        }
    });
}

fn log_section(app: &mut App, ui: &mut Ui) {
    theme::heading(ui, "Log a study session");
    if app.log.show(ui, &app.data, app.today) != Outcome::Submit {
        return;
    }
    let Some(session) = app.log.session() else {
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
            app.changed = true;
            app.say(summary);
            ui.ctx().request_repaint();
        }
        Err(e) => app.complain(e),
    }
}

fn coming_up(app: &mut App, ui: &mut Ui) {
    theme::heading(ui, "Coming up");
    let exams = app.data.upcoming_exams(app.today);
    let mut open = false;
    if exams.is_empty() {
        ui.label(muted("No exams or tests scheduled."));
        open = ui.button("Schedule one").clicked();
    }
    for exam in exams.iter().take(3) {
        let (done, total) = app.data.exam_coverage(exam);
        let soon = days_between(app.today, exam.date) <= 3;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let when = theme::relative(exam.date, app.today);
                let color = if soon { theme::colors().danger } else { theme::colors().ink };
                ui.label(strong(when).color(color));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(strong(&exam.name)).truncate());
                });
            });
        });
        let progress = if total == 0 {
            "no topics ticked yet".to_owned()
        } else {
            format!("{done} of {} started", theme::plural(total, "topic"))
        };
        ui.label(muted(format!(
            "{} on {}, {progress}",
            exam.kind.name(),
            theme::date(exam.date)
        )));
    }
    if !exams.is_empty() {
        open = ui.button("All exams and tests").clicked();
    }
    if open {
        app.tab = Tab::Exams;
    }
    ui.add_space(8.0);
}

fn attention(app: &mut App, ui: &mut Ui) {
    theme::heading(ui, "Needs attention");
    let neglected = app.data.neglected(app.today);
    if neglected.is_empty() {
        ui.label(muted(format!(
            "Every topic has been studied in the last {}.",
            theme::plural(app.data.neglect_after_days as usize, "day")
        )));
        return;
    }
    let mut chosen = None;
    let mut see_all = false;
    for stats in neglected.iter().take(5) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Log").clicked() {
                    chosen = Some(stats.topic_id);
                }
                let idle = match stats.last_studied {
                    None => "not started".to_owned(),
                    Some(_) => format!("{} days", stats.idle_days),
                };
                ui.label(strong(idle).color(theme::colors().danger));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(app.data.topic_label(stats.topic_id)).truncate());
                });
            });
        });
    }
    if neglected.len() > 5 {
        see_all = ui
            .button(format!("See all {}", neglected.len()))
            .clicked();
    }
    if let Some(topic) = chosen {
        app.log_topic(topic);
        ui.ctx().request_repaint();
    }
    if see_all {
        app.topics.only_flagged = true;
        app.tab = Tab::Topics;
    }
}

fn todays_sessions(app: &mut App, ui: &mut Ui) {
    theme::heading(ui, "Today's sessions");
    let sessions: Vec<Session> = app
        .data
        .sessions
        .iter()
        .rev()
        .filter(|s| s.date == app.today)
        .cloned()
        .collect();
    if sessions.is_empty() {
        ui.label(muted("Nothing logged yet today."));
    }
    let mut action = None;
    for session in &sessions {
        action = journal::session_row(ui, &app.data, session).or(action);
    }
    match action {
        Some(RowAction::Edit(id)) => {
            journal::start_editing(app, id);
            app.tab = Tab::Journal;
        }
        Some(RowAction::Delete(id)) => app.confirm = Some(crate::app::Deletion::Session(id)),
        None => {}
    }
    if action.is_some() {
        ui.ctx().request_repaint();
    }
}
