//! Everything logged, newest first.

use egui::{Align, Layout, Ui};
use jiff::civil::Date;

use super::log_form::{LogForm, Outcome};
use crate::app::{App, Deletion};
use crate::model::{Category, Data, Id, Session};
use crate::theme::{self, muted, strong};

const PAGE: usize = 100;

pub struct State {
    subject: Option<Id>,
    category: Option<Category>,
    search: String,
    limit: usize,
    editing: Option<LogForm>,
}

impl Default for State {
    fn default() -> Self {
        State {
            subject: None,
            category: None,
            search: String::new(),
            limit: PAGE,
            editing: None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum RowAction {
    Edit(Id),
    Delete(Id),
}

pub fn start_editing(app: &mut App, id: Id) {
    if let Some(session) = app.data.sessions.iter().find(|s| s.id == id) {
        app.journal = State {
            editing: Some(LogForm::from_session(session, &app.data)),
            ..State::default()
        };
    }
}

pub fn session_row(ui: &mut Ui, data: &Data, session: &Session) -> Option<RowAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        theme::chip(ui, session.category);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Delete").clicked() {
                action = Some(RowAction::Delete(session.id));
            }
            if ui.small_button("Edit").clicked() {
                action = Some(RowAction::Edit(session.id));
            }
            ui.label(strong(theme::minutes(session.minutes)));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(data.topic_label(session.topic_id)).truncate());
            });
        });
    });
    if !session.notes.is_empty() {
        ui.add(egui::Label::new(muted(&session.notes)).wrap().selectable(true));
    }
    ui.add_space(2.0);
    action
}

pub fn show(app: &mut App, ui: &mut Ui) {
    filters(app, ui);

    let state = &app.journal;
    let needle = state.search.trim().to_lowercase();
    let mut matches: Vec<&Session> = app
        .data
        .sessions
        .iter()
        .filter(|s| state.category.is_none_or(|c| s.category == c))
        .filter(|s| {
            state.subject.is_none_or(|id| {
                app.data
                    .find_topic(s.topic_id)
                    .is_some_and(|(subject, _)| subject.id == id)
            })
        })
        .filter(|s| {
            needle.is_empty()
                || s.notes.to_lowercase().contains(&needle)
                || app.data.topic_label(s.topic_id).to_lowercase().contains(&needle)
        })
        .collect();
    matches.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));

    let total: u32 = matches.iter().map(|s| s.minutes).sum();
    ui.label(muted(format!(
        "{}, {} in total",
        theme::plural(matches.len(), "session"),
        theme::minutes(total)
    )));

    let shown: Vec<Session> = matches.iter().take(app.journal.limit).map(|&s| s.clone()).collect();
    let remaining = matches.len() - shown.len();
    let mut day_totals: std::collections::HashMap<Date, u32> = Default::default();
    for s in &matches {
        *day_totals.entry(s.date).or_default() += s.minutes;
    }

    let mut action = None;
    let mut outcome = Outcome::Editing;
    egui::ScrollArea::vertical()
        .id_salt("journal")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if app.data.sessions.is_empty() {
                ui.label("Your study sessions will collect here.");
            } else if shown.is_empty() {
                ui.label("No sessions match those filters.");
            }
            let mut current = None;
            for session in &shown {
                if current != Some(session.date) {
                    current = Some(session.date);
                    let day = theme::date(session.date);
                    let sum = theme::minutes(day_totals[&session.date]);
                    theme::heading(ui, &format!("{day}  ({sum})"));
                }
                ui.push_id(session.id, |ui| {
                    match &mut app.journal.editing {
                        Some(form) if form.id == session.id => {
                            egui::Frame::group(ui.style())
                                .fill(theme::colors().surface)
                                .show(ui, |ui| {
                                    ui.set_max_width(520.0);
                                    outcome = form.show(ui, &app.data, app.today);
                                });
                        }
                        _ => action = session_row(ui, &app.data, session).or(action),
                    }
                });
            }
            if remaining > 0 && ui.button(format!("Show older ({remaining} more)")).clicked() {
                app.journal.limit += PAGE;
            }
        });

    match outcome {
        Outcome::Submit => {
            if let Some(session) = app.journal.editing.as_ref().and_then(LogForm::session) {
                match app.data.save_session(session, app.today) {
                    Ok(_) => {
                        app.changed = true;
                        app.journal.editing = None;
                        app.say("Session updated.");
                    }
                    Err(e) => app.complain(e),
                }
            }
        }
        Outcome::Cancel => app.journal.editing = None,
        Outcome::Editing => {}
    }
    match action {
        Some(RowAction::Edit(id)) => {
            let session = app.data.sessions.iter().find(|s| s.id == id);
            app.journal.editing = session.map(|s| LogForm::from_session(s, &app.data));
        }
        Some(RowAction::Delete(id)) => app.confirm = Some(Deletion::Session(id)),
        None => {}
    }
    if action.is_some() || outcome != Outcome::Editing {
        ui.ctx().request_repaint();
    }
}

fn filters(app: &mut App, ui: &mut Ui) {
    let state = &mut app.journal;
    ui.horizontal_wrapped(|ui| {
        let subject = state.subject.and_then(|id| app.data.subject(id));
        egui::ComboBox::from_id_salt("journal-subject")
            .width(170.0)
            .truncate()
            .selected_text(subject.map_or("All subjects", |s| s.name.as_str()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.subject, None, "All subjects");
                for s in &app.data.subjects {
                    ui.selectable_value(&mut state.subject, Some(s.id), &s.name);
                }
            });
        egui::ComboBox::from_id_salt("journal-category")
            .width(120.0)
            .selected_text(state.category.map_or("All types", Category::name))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.category, None, "All types");
                for c in Category::ALL {
                    ui.selectable_value(&mut state.category, Some(c), c.name());
                }
            });
        ui.add(
            egui::TextEdit::singleline(&mut state.search)
                .desired_width(260.0)
                .hint_text("Search topics"),
        );
    });
}
