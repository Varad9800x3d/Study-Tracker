//! Scheduling exams and tests across several subjects and topics.

use std::collections::HashMap;

use egui::{Align, Layout, RichText, Ui, vec2};
use egui_extras::DatePickerButton;
use jiff::ToSpan;
use jiff::civil::Date;

use super::import;
use crate::app::{App, Deletion, Tab};
use crate::model::{Data, Exam, ExamKind, Id, Portion, TopicStats, days_between};
use crate::theme::{self, muted, strong};

#[derive(Default)]
pub struct State {
    form: Option<Exam>,
}

enum Action {
    Edit(Id),
    Delete(Id),
    SetCompleted(Id, bool),
}

fn blank(today: Date) -> Exam {
    Exam {
        id: 0,
        name: String::new(),
        kind: ExamKind::Exam,
        date: today.checked_add(7.days()).unwrap_or(today),
        portions: Vec::new(),
        notes: String::new(),
        completed: false,
        result: String::new(),
    }
}

/// Opens the editor for an exam that is already there.
pub fn open(app: &mut App, id: Id) {
    app.exams.form = app.data.exams.iter().find(|e| e.id == id).cloned();
    app.tab = Tab::Exams;
}

/// Starts a new exam on a day picked in the calendar.
pub fn schedule_on(app: &mut App, date: Date) {
    let mut exam = blank(app.today);
    exam.date = date;
    app.exams.form = Some(exam);
    app.tab = Tab::Exams;
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.exams.form.is_some() {
        form(app, ui);
        return;
    }
    let mut schedule = false;
    ui.horizontal(|ui| {
        if !app.data.subjects.is_empty() {
            schedule = theme::primary_button(ui, true, "Schedule exam or test").clicked();
        }
        import::button(app, ui);
    });
    if schedule {
        app.exams.form = Some(blank(app.today));
        ui.ctx().request_repaint();
        return;
    }
    if app.data.subjects.is_empty() {
        ui.label("Add your subjects and topics first, then schedule exams that cover them.");
        if ui.button("Go to Subjects").clicked() {
            app.tab = Tab::Subjects;
        }
        if app.data.exams.is_empty() {
            return;
        }
    }

    let stats: HashMap<Id, TopicStats> = app
        .data
        .topic_stats(app.today)
        .into_iter()
        .map(|t| (t.topic_id, t))
        .collect();
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("exams")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let upcoming = app.data.upcoming_exams(app.today);
            theme::heading(ui, "Upcoming");
            if upcoming.is_empty() {
                ui.label(muted("Nothing scheduled."));
            }
            for exam in upcoming {
                card(ui, &app.data, &stats, exam, app.today, &mut action);
            }
            let past = app.data.past_exams(app.today);
            if !past.is_empty() {
                ui.add_space(12.0);
                theme::heading(ui, "Past and completed");
                for exam in past {
                    card(ui, &app.data, &stats, exam, app.today, &mut action);
                }
            }
        });

    match action {
        Some(Action::Edit(id)) => {
            app.exams.form = app.data.exams.iter().find(|e| e.id == id).cloned();
        }
        Some(Action::Delete(id)) => app.confirm = Some(Deletion::Exam(id)),
        Some(Action::SetCompleted(id, value)) => {
            if let Some(exam) = app.data.exams.iter_mut().find(|e| e.id == id) {
                exam.completed = value;
                app.changed = true;
            }
        }
        None => return,
    }
    ui.ctx().request_repaint();
}

fn card(
    ui: &mut Ui,
    data: &Data,
    stats: &HashMap<Id, TopicStats>,
    exam: &Exam,
    today: Date,
    action: &mut Option<Action>,
) {
    let upcoming = exam.is_upcoming(today);
    let (done, total) = data.exam_coverage(exam);
    ui.push_id(exam.id, |ui| {
        egui::Frame::group(ui.style())
            .fill(theme::colors().surface)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let when = theme::relative(exam.date, today);
                        let urgent = upcoming && days_between(today, exam.date) <= 3;
                        let color = if urgent { theme::colors().danger } else { theme::colors().ink };
                        ui.label(strong(when).color(color));
                        ui.label(theme::date(exam.date));
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&exam.name).heading()).truncate(),
                            );
                        });
                    });
                });
                let subjects: Vec<&str> = exam
                    .portions
                    .iter()
                    .filter_map(|p| data.subject(p.subject_id))
                    .map(|s| s.name.as_str())
                    .collect();
                let covers = if subjects.is_empty() {
                    "no subjects chosen yet. Use Edit to add what it covers".to_owned()
                } else {
                    subjects.join(", ")
                };
                ui.label(muted(format!("{}: {covers}", exam.kind.name())));
                ui.horizontal(|ui| {
                    if subjects.is_empty() {
                        return;
                    }
                    if total == 0 {
                        ui.label("No topics ticked yet. Use Edit to tick what's on it.");
                        return;
                    }
                    theme::segmented_bar(
                        ui,
                        vec2(220.0, 10.0),
                        &[(done as u32, theme::colors().ink)],
                        total.max(1) as u32,
                    );
                    ui.label(format!(
                        "{done} of {} started, {} studied",
                        theme::plural(total, "topic"),
                        theme::minutes(data.exam_minutes(exam))
                    ));
                });
                if !exam.result.is_empty() {
                    ui.label(format!("Result: {}", exam.result));
                }
                if !exam.notes.is_empty() {
                    ui.label(muted(&exam.notes));
                }
                if total > 0 {
                    egui::CollapsingHeader::new("Topics and progress")
                        .id_salt("topics")
                        .show(ui, |ui| syllabus(ui, data, stats, exam));
                }
                ui.horizontal(|ui| {
                    if ui.button("Edit").clicked() {
                        *action = Some(Action::Edit(exam.id));
                    }
                    if exam.completed {
                        if ui.button("Mark as not done").clicked() {
                            *action = Some(Action::SetCompleted(exam.id, false));
                        }
                    } else if ui.button("Mark as done").clicked() {
                        *action = Some(Action::SetCompleted(exam.id, true));
                    }
                    if ui.button("Delete").clicked() {
                        *action = Some(Action::Delete(exam.id));
                    }
                });
            });
    });
}

fn syllabus(ui: &mut Ui, data: &Data, stats: &HashMap<Id, TopicStats>, exam: &Exam) {
    for portion in &exam.portions {
        let Some(subject) = data.subject(portion.subject_id) else {
            continue;
        };
        ui.label(strong(&subject.name));
        let topics: Vec<_> = subject
            .topics
            .iter()
            .filter(|t| portion.topic_ids.contains(&t.id))
            .collect();
        if topics.is_empty() {
            ui.label(muted("No topics selected."));
            continue;
        }
        egui::Grid::new(("syllabus", subject.id))
            .num_columns(4)
            .striped(true)
            .spacing(vec2(24.0, 4.0))
            .show(ui, |ui| {
                for topic in topics {
                    ui.label(&topic.name);
                    let Some(s) = stats.get(&topic.id) else {
                        ui.end_row();
                        continue;
                    };
                    ui.label(theme::plural(s.total_sessions() as usize, "session"));
                    ui.label(theme::minutes(s.total_minutes()));
                    match s.last_studied {
                        None => ui.label(RichText::new("Not started").color(theme::colors().danger)),
                        Some(_) if s.idle_days == 0 => ui.label("Studied today"),
                        Some(_) => ui.label(format!(
                            "Studied {} ago",
                            theme::plural(s.idle_days as usize, "day")
                        )),
                    };
                    ui.end_row();
                }
            });
    }
}

fn form(app: &mut App, ui: &mut Ui) {
    let Some(exam) = &mut app.exams.form else {
        return;
    };
    let data = &app.data;
    let today = app.today;
    let mut save = false;
    let mut cancel = false;

    egui::ScrollArea::vertical()
        .id_salt("exam-form")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::heading(
                ui,
                if exam.id == 0 {
                    "Schedule an exam or test"
                } else {
                    "Edit exam or test"
                },
            );
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(
                    egui::TextEdit::singleline(&mut exam.name)
                        .desired_width(320.0)
                        .hint_text("Mid-term, unit test 2, finals"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Kind");
                ui.radio_value(&mut exam.kind, ExamKind::Exam, "Exam");
                ui.radio_value(&mut exam.kind, ExamKind::Test, "Test");
                ui.add_space(16.0);
                ui.label("Date");
                ui.add(
                    DatePickerButton::new(&mut exam.date)
                        .id_salt("exam-date")
                        .format("%a %-d %b %Y")
                        .calendar_week(false)
                        .highlight_weekends(false)
                        .start_end_years(today.year() - 10..=today.year() + 10),
                );
                ui.label(muted(theme::relative(exam.date, today)));
            });

            ui.add_space(6.0);
            ui.label(strong("What it covers"));
            ui.label(muted(
                "Tick a subject, then tick the topics that are on it.",
            ));
            for subject in &data.subjects {
                ui.push_id(subject.id, |ui| {
                    let position = exam
                        .portions
                        .iter()
                        .position(|p| p.subject_id == subject.id);
                    let mut included = position.is_some();
                    if ui.checkbox(&mut included, strong(&subject.name)).changed() {
                        match position {
                            Some(i) => {
                                exam.portions.remove(i);
                            }
                            None => exam.portions.push(Portion {
                                subject_id: subject.id,
                                topic_ids: Vec::new(),
                            }),
                        }
                    }
                    let Some(portion) = exam
                        .portions
                        .iter_mut()
                        .find(|p| p.subject_id == subject.id)
                    else {
                        return;
                    };
                    ui.indent("topics", |ui| {
                        if subject.topics.is_empty() {
                            ui.label(muted("No topics yet. Add them under Subjects."));
                        } else {
                            ui.horizontal(|ui| {
                                let ticked = subject
                                    .topics
                                    .iter()
                                    .filter(|t| portion.topic_ids.contains(&t.id))
                                    .count();
                                ui.label(muted(format!(
                                    "{ticked} of {} ticked",
                                    subject.topics.len()
                                )));
                                if ui.small_button("Tick all").clicked() {
                                    portion.topic_ids =
                                        subject.topics.iter().map(|t| t.id).collect();
                                }
                                if ui.small_button("Tick none").clicked() {
                                    portion.topic_ids.clear();
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for topic in &subject.topics {
                                let mut on = portion.topic_ids.contains(&topic.id);
                                if ui.checkbox(&mut on, &topic.name).changed() {
                                    if on {
                                        portion.topic_ids.push(topic.id);
                                    } else {
                                        portion.topic_ids.retain(|&t| t != topic.id);
                                    }
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                });
            }

            ui.add_space(6.0);
            ui.label("Notes");
            ui.add(
                egui::TextEdit::multiline(&mut exam.notes)
                    .desired_rows(2)
                    .desired_width(520.0)
                    .hint_text("Room, time, pattern, marks"),
            );
            if exam.id != 0 || exam.date < today {
                ui.checkbox(&mut exam.completed, "Completed");
                ui.horizontal(|ui| {
                    ui.label("Result or score");
                    ui.add(egui::TextEdit::singleline(&mut exam.result).desired_width(200.0));
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if exam.id == 0 {
                    "Schedule"
                } else {
                    "Save changes"
                };
                let needs_subject = exam.id == 0 && exam.portions.is_empty();
                let ready = !exam.name.trim().is_empty() && !needs_subject;
                save = theme::primary_button(ui, ready, label).clicked();
                cancel = ui.button("Cancel").clicked();
                if !ready {
                    ui.label(muted(if exam.id == 0 {
                        "Needs a name and at least one subject."
                    } else {
                        "Needs a name."
                    }));
                }
            });
        });

    if save {
        let exam = exam.clone();
        match app.data.save_exam(exam) {
            Ok(_) => {
                app.changed = true;
                app.exams.form = None;
                app.say("Exam saved.");
            }
            Err(e) => app.complain(e),
        }
    } else if cancel {
        app.exams.form = None;
    }
    if save || cancel {
        ui.ctx().request_repaint();
    }
}
