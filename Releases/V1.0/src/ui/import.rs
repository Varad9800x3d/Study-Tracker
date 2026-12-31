//! Bringing exams in from a calendar file: choose it, then tick what to add.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use egui::{RichText, Ui, vec2};
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::app::App;
use crate::ics;
use crate::model::{Exam, ExamKind, Id, Portion};
use crate::theme::{self, muted, strong};

/// Past this many entries, only the ones that sound like exams start ticked.
const TICK_ALL_LIMIT: usize = 30;

#[derive(Default)]
pub struct State {
    /// The file picker is open and will send the chosen path here.
    picking: Option<Receiver<Option<PathBuf>>>,
    rows: Vec<Row>,
}

struct Row {
    event: ics::Event,
    kind: ExamKind,
    subjects: Vec<Id>,
    detail: String,
    added_already: bool,
    ticked: bool,
}

pub fn button(app: &mut App, ui: &mut Ui) {
    let clicked = ui
        .button("Import .ics")
        .on_hover_text("Add exams from a calendar file. You can also drop one on the window.")
        .clicked();
    if clicked && app.import.picking.is_none() {
        match crate::desktop::pick_calendar_file() {
            Some(picking) => app.import.picking = Some(picking),
            None => app.say("Drag an .ics file onto this window to import it."),
        }
        ui.ctx().request_repaint();
    }
}

/// Upcoming entries first, soonest at the top, then past ones, latest first.
fn rows(app: &App, mut events: Vec<ics::Event>) -> Vec<Row> {
    let today: Date = app.today;
    let split = events.partition_point(|e| e.date < today);
    let mut past: Vec<_> = events.drain(..split).collect();
    past.reverse();
    let many = events.len() > TICK_ALL_LIMIT;
    events.append(&mut past);

    let mut seen = std::collections::HashSet::new();
    events
        .into_iter()
        .filter(|e| seen.insert((e.name.to_lowercase(), e.date)))
        .map(|event| {
            let named = app.data.subjects_named_in(&event.name);
            let kind = ics::kind_of(&event.name);
            let added_already = app.data.has_exam(&event.name, event.date);
            let mut detail = format!("{}, {}", theme::date(event.date), kind.name());
            if !named.is_empty() {
                let names: Vec<&str> = named.iter().map(|s| s.name.as_str()).collect();
                detail += &format!(", covers {}", names.join(" and "));
            }
            if event.repeats {
                detail += ", repeats (first date only)";
            }
            if added_already {
                detail += ", already added";
            }
            let ticked = !added_already
                && event.date >= today
                && (!many || ics::looks_like_exam(&event.name));
            Row {
                subjects: named.iter().map(|s| s.id).collect(),
                kind,
                detail,
                added_already,
                ticked,
                event,
            }
        })
        .collect()
}

pub fn load(app: &mut App, path: &Path) {
    let read = || -> Result<Vec<ics::Event>, String> {
        let problem = |e: std::io::Error| format!("Couldn't read that file: {e}");
        if std::fs::metadata(path).map_err(problem)?.len() > ics::MAX_FILE_BYTES {
            return Err("That file is too big to be a calendar.".into());
        }
        let bytes = std::fs::read(path).map_err(problem)?;
        ics::parse(&bytes, &TimeZone::system())
    };
    match read() {
        Ok(events) if events.is_empty() => app.complain("There are no dated entries in that file."),
        Ok(events) => app.import.rows = rows(app, events),
        Err(e) => app.complain(e),
    }
}

fn add_ticked(app: &mut App) {
    let exams: Vec<Exam> = std::mem::take(&mut app.import.rows)
        .into_iter()
        .filter(|r| r.ticked)
        .map(|r| Exam {
            id: 0,
            portions: app
                .data
                .subjects
                .iter()
                .filter(|s| r.subjects.contains(&s.id))
                .map(|s| Portion {
                    subject_id: s.id,
                    topic_ids: Vec::new(),
                })
                .collect(),
            notes: r.event.notes(),
            name: r.event.name,
            kind: r.kind,
            date: r.event.date,
            completed: false,
            result: String::new(),
        })
        .collect();
    let count = exams.len();
    app.data.import_exams(exams);
    app.changed = true;
    app.say(if count == 1 {
        "Added 1 exam or test.".to_owned()
    } else {
        format!("Added {count} exams and tests.")
    });
}

/// Waits for the picker, takes dropped files and shows the list to tick.
pub fn update(app: &mut App, ctx: &egui::Context) {
    if let Some(picking) = &app.import.picking {
        match picking.try_recv() {
            Ok(path) => {
                app.import.picking = None;
                if let Some(path) = path {
                    load(app, &path);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => app.import.picking = None,
        }
    }
    let dropped: Vec<PathBuf> =
        ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !dropped.is_empty() && !app.setup.is_open() {
        let calendar = dropped.iter().find(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ics"))
        });
        match calendar {
            Some(path) => load(app, path),
            None => app.complain("Only .ics calendar files can be dropped here."),
        }
        ctx.request_repaint();
    }
    dialog(app, ctx);
}

fn dialog(app: &mut App, ctx: &egui::Context) {
    if app.import.rows.is_empty() {
        return;
    }
    let mut add = false;
    let mut cancel = false;
    let modal = egui::Modal::new(egui::Id::new("import")).show(ctx, |ui| {
        ui.set_width(440.0);
        let rows = &mut app.import.rows;
        ui.label(RichText::new("Import from calendar").heading());
        ui.label("Ticked entries are added to your exams and tests.");
        ui.horizontal(|ui| {
            if ui.button("Tick all").clicked() {
                rows.iter_mut().for_each(|r| r.ticked = !r.added_already);
            }
            if ui.button("Tick none").clicked() {
                rows.iter_mut().for_each(|r| r.ticked = false);
            }
        });
        const ROW: f32 = 40.0;
        let height = (ui.ctx().content_rect().height() - 230.0).clamp(120.0, 360.0);
        egui::ScrollArea::vertical()
            .id_salt("import-rows")
            .max_height(height)
            .auto_shrink([false, true])
            .show_rows(ui, ROW, rows.len(), |ui, shown| {
                for row in &mut rows[shown] {
                    ui.allocate_ui(vec2(ui.available_width(), ROW), |ui| {
                        ui.set_min_height(ROW);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.spacing_mut().interact_size.y = 20.0;
                        ui.add_enabled_ui(!row.added_already, |ui| {
                            ui.checkbox(&mut row.ticked, strong(&row.event.name));
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.add(egui::Label::new(muted(&row.detail).size(12.0)).truncate());
                        });
                    });
                }
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let count = rows.iter().filter(|r| r.ticked).count();
            add = theme::primary_button(ui, count > 0, &format!("Add {count}")).clicked();
            cancel = ui.button("Cancel").clicked();
        });
    });
    if add {
        add_ticked(app);
    } else if cancel || modal.should_close() {
        app.import.rows.clear();
    } else {
        return;
    }
    ctx.request_repaint();
}
