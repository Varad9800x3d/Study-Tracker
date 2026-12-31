//! Sessions and time for every topic, and which ones are being ignored.

use egui::{Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};

use crate::app::{App, Tab};
use crate::model::{Category, Id, TopicStats};
use crate::theme::{self, muted, strong};

#[derive(Clone, Copy, PartialEq, Default)]
enum Sort {
    #[default]
    Ignored,
    LeastTime,
    MostTime,
    ExamSoonest,
    Subject,
}

impl Sort {
    const ALL: [Sort; 5] = [
        Sort::Ignored,
        Sort::LeastTime,
        Sort::MostTime,
        Sort::ExamSoonest,
        Sort::Subject,
    ];

    fn name(self) -> &'static str {
        match self {
            Sort::Ignored => "Longest ignored",
            Sort::LeastTime => "Least time",
            Sort::MostTime => "Most time",
            Sort::ExamSoonest => "Exam soonest",
            Sort::Subject => "Subject",
        }
    }
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    pub only_flagged: bool,
    subject: Option<Id>,
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.data.topic_count() == 0 {
        ui.label("Add subjects and topics to see your progress on each one.");
        if ui.button("Go to Subjects").clicked() {
            app.tab = Tab::Subjects;
        }
        return;
    }
    controls(app, ui);

    let limit = app.data.neglect_after_days;
    let exams = app.data.days_to_exam(app.today);
    let mut rows = app.data.topic_stats(app.today);
    let flagged = rows.iter().filter(|t| t.needs_attention(limit)).count();
    let all = rows.len();
    rows.retain(|t| app.topics.subject.is_none_or(|id| t.subject_id == id));
    rows.retain(|t| !app.topics.only_flagged || t.needs_attention(limit));
    let unstarted_first = |t: &TopicStats| (t.last_studied.is_some(), -t.idle_days);
    match app.topics.sort {
        Sort::Ignored => rows.sort_by_key(unstarted_first),
        Sort::LeastTime => rows.sort_by_key(TopicStats::total_minutes),
        Sort::MostTime => rows.sort_by_key(|t| std::cmp::Reverse(t.total_minutes())),
        Sort::ExamSoonest => rows.sort_by_key(|t| {
            (
                exams.get(&t.topic_id).copied().unwrap_or(i64::MAX),
                unstarted_first(t),
            )
        }),
        Sort::Subject => {}
    }

    ui.label(muted(format!(
        "{flagged} of {} not studied in {} or more. Category columns count sessions; hover for time.",
        theme::plural(all, "topic"),
        theme::plural(limit as usize, "day"),
    )));

    let mut chosen = None;
    // In a narrow window the four types share one column.
    let narrow = ui.available_width() < 750.0;
    // In the narrowest, the session total goes too: the types already show it.
    let tight = ui.available_width() < 560.0;
    let mut table = TableBuilder::new(ui)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(130.0).clip(true));
    if narrow {
        table = table.column(Column::exact(96.0));
    } else {
        for _ in Category::ALL {
            table = table.column(Column::exact(68.0));
        }
    }
    if !tight {
        table = table.column(Column::exact(58.0));
    }
    table
        .column(Column::exact(62.0))
        .column(Column::exact(100.0))
        .column(Column::exact(48.0))
        .auto_shrink([false, false])
        .header(28.0, |mut header| {
            header.col(|ui| {
                ui.label(strong("Topic"));
            });
            if narrow {
                header.col(|ui| {
                    ui.label(strong("By type"));
                });
            } else {
                for c in Category::ALL {
                    header.col(|ui| {
                        ui.label(strong(c.name()).color(theme::color(c)));
                    });
                }
            }
            let titles = ["Sessions", "Time", "Last studied", ""];
            for &title in titles.iter().skip(usize::from(tight)) {
                header.col(|ui| {
                    ui.label(strong(title));
                });
            }
        })
        .body(|body| {
            body.rows(44.0, rows.len(), |mut row| {
                let stats = &rows[row.index()];
                let Some((subject, topic)) = app.data.find_topic(stats.topic_id) else {
                    return;
                };
                row.col(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(3.0);
                        ui.add(egui::Label::new(&topic.name).truncate());
                        let mut under = subject.name.clone();
                        if let Some(days) = exams.get(&topic.id) {
                            under.push_str(&match days {
                                0 => ", exam today".to_owned(),
                                1 => ", exam tomorrow".to_owned(),
                                n => format!(", exam in {n} days"),
                            });
                        }
                        ui.add(egui::Label::new(muted(under).small()).truncate());
                    });
                });
                let count = |ui: &mut Ui, c: Category| {
                    let count = stats.sessions[c.index()];
                    if count == 0 {
                        ui.label(muted("0"));
                    } else {
                        ui.label(strong(count.to_string()).color(theme::color(c)))
                            .on_hover_text(format!(
                                "{} of {}",
                                theme::minutes(stats.minutes[c.index()]),
                                c.name().to_lowercase()
                            ));
                    }
                };
                if narrow {
                    row.col(|ui| {
                        for c in Category::ALL {
                            count(ui, c);
                        }
                    });
                } else {
                    for c in Category::ALL {
                        row.col(|ui| count(ui, c));
                    }
                }
                if !tight {
                    row.col(|ui| {
                        ui.label(stats.total_sessions().to_string());
                    });
                }
                row.col(|ui| {
                    ui.label(theme::minutes(stats.total_minutes()));
                });
                row.col(|ui| {
                    let text = match stats.last_studied {
                        None => "Not started".to_owned(),
                        Some(_) if stats.idle_days == 0 => "Today".to_owned(),
                        Some(_) if stats.idle_days == 1 => "Yesterday".to_owned(),
                        Some(_) => format!("{} days ago", stats.idle_days),
                    };
                    let text = RichText::new(text);
                    ui.label(if stats.needs_attention(limit) {
                        text.color(theme::colors().danger)
                    } else {
                        text
                    });
                });
                row.col(|ui| {
                    if ui.small_button("Log").clicked() {
                        chosen = Some(stats.topic_id);
                    }
                });
            });
        });

    if let Some(topic) = chosen {
        app.log_topic(topic);
        ui.ctx().request_repaint();
    }
}

fn controls(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        let subject = app.topics.subject.and_then(|id| app.data.subject(id));
        egui::ComboBox::from_id_salt("topics-subject")
            .width(150.0)
            .truncate()
            .selected_text(subject.map_or("All subjects", |s| s.name.as_str()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.topics.subject, None, "All subjects");
                for s in &app.data.subjects {
                    ui.selectable_value(&mut app.topics.subject, Some(s.id), &s.name);
                }
            });
        ui.label("Sort by");
        egui::ComboBox::from_id_salt("topics-sort")
            .width(130.0)
            .selected_text(app.topics.sort.name())
            .show_ui(ui, |ui| {
                for sort in Sort::ALL {
                    ui.selectable_value(&mut app.topics.sort, sort, sort.name());
                }
            });
        ui.add_space(10.0);
        ui.label("Flag after");
        let days = egui::DragValue::new(&mut app.data.neglect_after_days)
            .range(1..=365)
            .speed(0.1)
            .suffix(" days");
        if ui.add(days).changed() {
            app.changed = true;
        }
        ui.checkbox(&mut app.topics.only_flagged, "Only flagged topics");
    });
}
