//! The syllabus: subjects and the topics inside them.

use egui::{Align, Layout, Ui, vec2};

use super::setup;
use crate::app::{App, Deletion};
use crate::model::Id;
use crate::theme::{self, muted, strong};

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Subject(Id),
    Topic(Id),
}

#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    new_subject: String,
    new_topic: String,
    renaming: Option<(Target, String)>,
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if app
        .subjects
        .selected
        .and_then(|id| app.data.subject(id))
        .is_none()
    {
        app.subjects.selected = app.data.subjects.first().map(|s| s.id);
    }
    let folder = app.data_folder();
    let height = ui.available_height() - 28.0;

    // The list of subjects gives up room in a narrow window.
    let side = if ui.available_width() < 700.0 { 180.0 } else { 230.0 };
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(side, height), Layout::top_down(Align::Min), |ui| {
            ui.set_width(side);
            subject_list(app, ui);
        });
        ui.add_space(20.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), height),
            Layout::top_down(Align::Min),
            |ui| topic_list(app, ui),
        );
    });
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.label(muted(format!("Your data is saved in {folder}")).small());
    });
}

/// A text box with an Add button. Returns true on Enter or click.
fn add_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> bool {
    let mut add = false;
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(text)
                .desired_width(width)
                .hint_text(hint),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if entered {
            // Stay in the box so several can be typed in a row.
            field.request_focus();
        }
        add = entered || ui.button("Add").clicked();
    });
    add && !text.trim().is_empty()
}

fn subject_list(app: &mut App, ui: &mut Ui) {
    theme::heading(ui, "Subjects");
    if ui.button("Add from a syllabus…").clicked() {
        setup::open(app, false);
    }
    let width = ui.available_width() - 70.0;
    if add_field(ui, &mut app.subjects.new_subject, "New subject", width) {
        match app.data.add_subject(&app.subjects.new_subject) {
            Ok(id) => {
                app.subjects.selected = Some(id);
                app.subjects.new_subject.clear();
                app.changed = true;
            }
            Err(e) => app.complain(e),
        }
        ui.ctx().request_repaint();
    }
    egui::ScrollArea::vertical()
        .id_salt("subjects")
        .show(ui, |ui| {
            for subject in &app.data.subjects {
                let selected = app.subjects.selected == Some(subject.id);
                let text = format!("{} ({})", subject.name, subject.topics.len());
                let button = egui::Button::selectable(selected, text)
                    .truncate()
                    .min_size(vec2(ui.available_width(), 30.0));
                if ui.add(button).clicked() {
                    app.subjects.selected = Some(subject.id);
                    app.subjects.renaming = None;
                    ui.ctx().request_repaint();
                }
            }
        });
}

/// Shows the rename box. Returns true when it's finished with.
fn rename_box(app: &mut App, ui: &mut Ui) -> bool {
    let Some((target, text)) = &mut app.subjects.renaming else {
        return true;
    };
    let target = *target;
    let width = (ui.available_width() - 140.0).clamp(90.0, 240.0);
    let field = ui.add(egui::TextEdit::singleline(text).desired_width(width));
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let save = entered || ui.button("Save").clicked();
    let cancel = ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
    if save {
        let result = match target {
            Target::Subject(id) => app.data.rename_subject(id, text),
            Target::Topic(id) => app.data.rename_topic(id, text),
        };
        match result {
            Ok(()) => app.changed = true,
            Err(e) => {
                app.complain(e);
                return false;
            }
        }
    }
    save || cancel
}

fn topic_list(app: &mut App, ui: &mut Ui) {
    let Some(subject) = app.subjects.selected.and_then(|id| app.data.subject(id)) else {
        theme::heading(ui, "Topics");
        ui.label("Add your first subject on the left, for example Physics or History.");
        return;
    };
    let (subject_id, subject_name) = (subject.id, subject.name.clone());
    let stats: Vec<_> = app
        .data
        .topic_stats(app.today)
        .into_iter()
        .filter(|t| t.subject_id == subject_id)
        .collect();

    theme::heading(ui, &format!("Topics in {subject_name}"));
    let mut finished = false;
    ui.horizontal(|ui| {
        if matches!(app.subjects.renaming, Some((Target::Subject(id), _)) if id == subject_id) {
            finished = rename_box(app, ui);
        } else {
            if ui.button("Rename subject").clicked() {
                app.subjects.renaming = Some((Target::Subject(subject_id), subject_name.clone()));
                ui.ctx().request_repaint();
            }
            if ui.button("Delete subject").clicked() {
                app.confirm = Some(Deletion::Subject(subject_id));
                ui.ctx().request_repaint();
            }
        }
    });
    let width = (ui.available_width() - 70.0).min(280.0);
    if add_field(ui, &mut app.subjects.new_topic, "New topic", width) {
        match app
            .data
            .add_topic(subject_id, &app.subjects.new_topic, app.today)
        {
            Ok(_) => {
                app.subjects.new_topic.clear();
                app.changed = true;
            }
            Err(e) => app.complain(e),
        }
        ui.ctx().request_repaint();
    }

    egui::ScrollArea::vertical()
        .id_salt("topic-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if stats.is_empty() {
                ui.label(muted("No topics yet. Type one above and press Enter."));
            }
            for s in &stats {
                let Some((_, topic)) = app.data.find_topic(s.topic_id) else {
                    continue;
                };
                let (id, name) = (topic.id, topic.name.clone());
                ui.push_id(id, |ui| {
                    ui.horizontal(|ui| {
                        if matches!(app.subjects.renaming, Some((Target::Topic(t), _)) if t == id) {
                            finished |= rename_box(app, ui);
                            return;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Delete").clicked() {
                                app.confirm = Some(Deletion::Topic(id));
                                ui.ctx().request_repaint();
                            }
                            if ui.small_button("Rename").clicked() {
                                app.subjects.renaming = Some((Target::Topic(id), name.clone()));
                                ui.ctx().request_repaint();
                            }
                            let total = format!(
                                "{}, {}",
                                theme::plural(s.total_sessions() as usize, "session"),
                                theme::minutes(s.total_minutes())
                            );
                            // When space is short the totals move to the hover text.
                            if ui.available_width() >= 300.0 {
                                ui.label(muted(&total));
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(strong(&name)).truncate())
                                    .on_hover_text(format!("{name}: {total}"));
                            });
                        });
                    });
                });
                ui.separator();
            }
        });

    if finished {
        app.subjects.renaming = None;
        ui.ctx().request_repaint();
    }
}
