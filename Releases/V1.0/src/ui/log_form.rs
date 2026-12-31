//! The form for logging, editing or saving a timed study session.

use egui::{Align, Layout, Ui, vec2};
use egui_extras::DatePickerButton;
use jiff::civil::Date;

use crate::model::{Category, Data, Id, MAX_SESSION_MINUTES, Session};
use crate::theme::{self, strong};

pub struct LogForm {
    /// 0 for a new session.
    pub id: Id,
    pub subject: Option<Id>,
    pub topic: Option<Id>,
    pub category: Category,
    pub minutes: u32,
    pub date: Date,
    /// Notes written in an earlier version, kept when a session is edited.
    pub notes: String,
}

#[derive(PartialEq)]
pub enum Outcome {
    Editing,
    Submit,
    Cancel,
}

impl LogForm {
    pub fn new(today: Date) -> Self {
        LogForm {
            id: 0,
            subject: None,
            topic: None,
            category: Category::Concepts,
            minutes: 30,
            date: today,
            notes: String::new(),
        }
    }

    pub fn from_session(session: &Session, data: &Data) -> Self {
        LogForm {
            id: session.id,
            subject: data.find_topic(session.topic_id).map(|(s, _)| s.id),
            topic: Some(session.topic_id),
            category: session.category,
            minutes: session.minutes,
            date: session.date,
            notes: session.notes.clone(),
        }
    }

    pub fn session(&self) -> Option<Session> {
        Some(Session {
            id: self.id,
            date: self.date,
            topic_id: self.topic?,
            category: self.category,
            minutes: self.minutes,
            notes: self.notes.clone(),
        })
    }

    /// Drops choices that point at things since deleted, and picks the only option.
    fn tidy(&mut self, data: &Data) {
        if self.subject.and_then(|id| data.subject(id)).is_none() {
            self.subject = match data.subjects.as_slice() {
                [only] => Some(only.id),
                _ => None,
            };
        }
        let topics = self
            .subject
            .and_then(|id| data.subject(id))
            .map(|s| s.topics.as_slice())
            .unwrap_or_default();
        if !topics.iter().any(|t| Some(t.id) == self.topic) {
            self.topic = match topics {
                [only] => Some(only.id),
                _ => None,
            };
        }
    }

    /// The inputs without any buttons. A timed session already knows its date
    /// and length, so it hides the date and the quick time choices.
    pub fn fields(&mut self, ui: &mut Ui, data: &Data, today: Date, timed: bool) {
        self.tidy(data);
        let subject = self.subject.and_then(|id| data.subject(id));

        row(ui, "Subject", |ui| {
            egui::ComboBox::from_id_salt("log-subject")
                .width(260.0)
                .truncate()
                .selected_text(subject.map_or("Choose a subject", |s| s.name.as_str()))
                .show_ui(ui, |ui| {
                    for s in &data.subjects {
                        ui.selectable_value(&mut self.subject, Some(s.id), &s.name);
                    }
                });
        });
        row(ui, "Topic", |ui| {
            let chosen = self.topic.and_then(|id| data.find_topic(id));
            let placeholder = match subject {
                None => "Choose a subject first",
                Some(s) if s.topics.is_empty() => "This subject has no topics yet",
                Some(_) => "Choose a topic",
            };
            egui::ComboBox::from_id_salt("log-topic")
                .width(260.0)
                .truncate()
                .selected_text(chosen.map_or(placeholder, |(_, t)| t.name.as_str()))
                .show_ui(ui, |ui| {
                    for t in subject.iter().flat_map(|s| &s.topics) {
                        ui.selectable_value(&mut self.topic, Some(t.id), &t.name);
                    }
                });
        });
        row(ui, "Type", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for c in Category::ALL {
                let selected = self.category == c;
                let tint = theme::color(c);
                let response = if selected {
                    let button =
                        egui::Button::new(strong(c.name()).color(theme::colors().on_fill));
                    theme::filled(ui, tint, |ui| ui.add(button))
                } else {
                    ui.add(egui::Button::new(
                        egui::RichText::new(c.name()).color(tint),
                    ))
                };
                if response.clicked() {
                    self.category = c;
                }
            }
        });
        row(ui, "Time", |ui| {
            ui.add(
                egui::DragValue::new(&mut self.minutes)
                    .range(1..=MAX_SESSION_MINUTES)
                    .suffix(" min"),
            )
            .on_hover_text("Click to type a number");
            ui.spacing_mut().item_spacing.x = 4.0;
            let presets: &[u32] = if timed { &[] } else { &[15, 30, 45, 60, 90] };
            for &preset in presets {
                if ui
                    .selectable_label(self.minutes == preset, preset.to_string())
                    .clicked()
                {
                    self.minutes = preset;
                }
            }
        });
        if !timed {
            row(ui, "Date", |ui| {
                ui.add(
                    DatePickerButton::new(&mut self.date)
                        .id_salt("log-date")
                        .format("%a %-d %b %Y")
                        .calendar_week(false)
                        .highlight_weekends(false)
                        .start_end_years(today.year() - 10..=today.year() + 1),
                );
            });
        }
    }

    pub fn show(&mut self, ui: &mut Ui, data: &Data, today: Date) -> Outcome {
        self.fields(ui, data, today, false);
        let mut outcome = Outcome::Editing;
        let problem = if self.topic.is_none() {
            Some("Choose a topic to log it.")
        } else if self.date > today {
            Some("That date is in the future.")
        } else {
            None
        };
        ui.horizontal(|ui| {
            let label = if self.id == 0 {
                "Log session"
            } else {
                "Save changes"
            };
            if theme::primary_button(ui, problem.is_none(), label).clicked() {
                outcome = Outcome::Submit;
            }
            if self.id != 0 && ui.button("Cancel").clicked() {
                outcome = Outcome::Cancel;
            }
            if let Some(problem) = problem {
                ui.label(theme::muted(problem));
            }
        });
        outcome
    }
}

fn row(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(58.0, 28.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(58.0);
            ui.label(label);
        });
        content(ui);
    });
}
