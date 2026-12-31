//! The "set up your subjects" pop-up: school board, class, stream and exams.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use egui::{Align, Layout, RichText, Ui};

use crate::app::{App, Tab};
use crate::catalog::{self, Catalog, Choice};
use crate::theme::{self, muted, strong};

const CLASSES: [&str; 2] = ["11", "12"];

#[derive(Default)]
pub struct State {
    open: Option<Open>,
}

impl State {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

struct Open {
    /// Shown by itself for a new user, so it offers "Skip" instead of "Cancel".
    first_run: bool,
    catalog: Catalog,
    downloaded: bool,
    choice: Choice,
    address: String,
    waiting: Option<Receiver<Result<Vec<u8>, String>>>,
    /// The result of the last download, and whether it went wrong.
    status: Option<(String, bool)>,
}

pub fn open(app: &mut App, first_run: bool) {
    let (catalog, downloaded) = catalog::load(&app.folder());
    let address = if app.data.catalog_url.is_empty() {
        catalog::DEFAULT_ADDRESS.to_owned()
    } else {
        app.data.catalog_url.clone()
    };
    let mut state = Open {
        first_run,
        catalog,
        downloaded,
        choice: Choice::default(),
        address,
        waiting: None,
        status: None,
    };
    state.choice.classes.insert("11");
    if !state.address.is_empty() {
        start_download(&mut state);
    }
    app.setup.open = Some(state);
}

fn start_download(state: &mut Open) {
    let url = match catalog::address(&state.address) {
        Ok(url) => url,
        Err(e) => {
            state.status = Some((e, true));
            return;
        }
    };
    let (send, receive) = channel();
    std::thread::spawn(move || {
        // The pop-up may have been closed by now; then nobody is listening.
        let _ = send.send(catalog::download(&url));
    });
    state.waiting = Some(receive);
    state.status = Some(("Getting the latest lists…".to_owned(), false));
}

fn finish_download(app: &mut App, state: &mut Open) {
    let Some(waiting) = &state.waiting else { return };
    let result = match waiting.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Err("The download stopped unexpectedly.".to_owned()),
    };
    state.waiting = None;
    let outcome = result.and_then(|bytes| {
        let newer = catalog::parse(&bytes)?;
        if newer.version < state.catalog.version {
            return Err("The online lists are older than the ones you have.".to_owned());
        }
        catalog::keep(&app.folder(), &bytes)?;
        Ok(newer)
    });
    match outcome {
        Ok(newer) => {
            state.catalog = newer;
            state.downloaded = true;
            state.status = Some(("Up to date with the online lists.".to_owned(), false));
            // Only an address that worked is worth remembering.
            if state.address.trim() != app.data.catalog_url {
                app.data.catalog_url = state.address.trim().to_owned();
                app.changed = true;
            }
        }
        Err(e) => state.status = Some((e, true)),
    }
}

enum Action {
    Add,
    Close,
}

pub fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut state) = app.setup.open.take() else {
        return;
    };
    finish_download(app, &mut state);
    if state.waiting.is_some() {
        ctx.request_repaint_after(Duration::from_millis(150));
    }

    let height = (ctx.content_rect().height() - 190.0).max(200.0);
    let mut action = None;
    let modal = egui::Modal::new(egui::Id::new("setup")).show(ctx, |ui| {
        ui.set_width(640.0);
        ui.label(RichText::new("Set up your subjects").heading());
        ui.label(muted(
            "Choose what you're studying and the subjects and topics are filled in for you.",
        ));
        egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                school(ui, &state.catalog, &mut state.choice);
                exams(ui, &state.catalog, &mut state.choice);
                ui.add_space(6.0);
                lists(ui, &mut state);
            });
        ui.separator();

        let wanted = state.catalog.wanted(&state.choice);
        let topics: usize = wanted.iter().map(|w| w.topics.len()).sum();
        ui.horizontal(|ui| {
            if theme::primary_button(ui, !wanted.is_empty(), "Add subjects").clicked() {
                action = Some(Action::Add);
            }
            let close = if state.first_run {
                "Skip for now"
            } else {
                "Cancel"
            };
            if ui.button(close).clicked() {
                action = Some(Action::Close);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if wanted.is_empty() {
                    ui.label(muted("Nothing chosen yet"));
                } else {
                    ui.label(format!(
                        "{}, {}",
                        theme::plural(wanted.len(), "subject"),
                        theme::plural(topics, "topic")
                    ));
                }
            });
        });
    });
    // A stray click shouldn't skip the first-time setup.
    if modal.should_close() && !state.first_run {
        action = Some(Action::Close);
    }

    match action {
        Some(Action::Add) => add(app, &state),
        Some(Action::Close) => {
            if state.first_run {
                // Skipping still gives the three starter subjects.
                app.data.add_default_subjects();
                app.data.setup_done = true;
                app.changed = true;
            }
            ctx.request_repaint();
        }
        None => app.setup.open = Some(state),
    }
}

fn add(app: &mut App, state: &Open) {
    let wanted = state.catalog.wanted(&state.choice);
    if state.first_run {
        app.data.remove_empty_default_subjects();
    }
    let (subjects, topics) = catalog::add(&mut app.data, &wanted, app.today);
    app.data.setup_done = true;
    app.data.defaults_added = true;
    app.changed = true;
    app.tab = Tab::Subjects;
    app.say(format!(
        "Added {} and {}.",
        theme::plural(subjects, "subject"),
        theme::plural(topics, "topic")
    ));
}

fn school(ui: &mut Ui, catalog: &Catalog, choice: &mut Choice) {
    theme::heading(ui, "School");
    ui.horizontal_wrapped(|ui| {
        ui.label("Board");
        if ui
            .selectable_label(choice.board.is_none(), "Not in school")
            .clicked()
        {
            choice.board = None;
        }
        for board in &catalog.boards {
            let chosen = choice.board.as_deref() == Some(board.id.as_str());
            if ui.selectable_label(chosen, &board.name).clicked() {
                choice.board = Some(board.id.clone());
            }
        }
    });
    let Some(board) = choice.board.as_deref().and_then(|id| catalog.board(id)) else {
        return;
    };

    ui.horizontal(|ui| {
        ui.label("Class");
        for class in CLASSES {
            let mut on = choice.classes.contains(class);
            if ui.checkbox(&mut on, class).changed() {
                if on {
                    choice.classes.insert(class);
                } else {
                    choice.classes.remove(class);
                }
            }
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Stream");
        for stream in &catalog.streams {
            let chosen = choice.stream.as_deref() == Some(stream.id.as_str());
            if ui.selectable_label(chosen, &stream.name).clicked() {
                choice.stream = Some(stream.id.clone());
                choice.subjects = stream.subjects.iter().cloned().collect();
            }
        }
    });

    if choice.classes.is_empty() {
        ui.label(muted("Tick a class to see its subjects."));
        return;
    }
    // One box per subject, covering whichever classes are ticked.
    let first = choice.classes.iter().next().copied().unwrap_or("11");
    let entries = board.classes.get(first).map(Vec::as_slice).unwrap_or_default();
    ui.label("Subjects");
    egui::Grid::new("setup-subjects")
        .num_columns(2)
        .min_col_width(300.0)
        .show(ui, |ui| {
            for (i, entry) in entries.iter().enumerate() {
                let topics: usize = choice
                    .classes
                    .iter()
                    .filter_map(|&c| board.classes.get(c))
                    .flatten()
                    .filter(|e| e.key == entry.key)
                    .map(|e| e.topics_for(choice.stream.as_deref()).len())
                    .sum();
                let count = if topics == 0 {
                    "no topic list yet".to_owned()
                } else {
                    theme::plural(topics, "topic")
                };
                ui.horizontal(|ui| {
                    let mut on = choice.subjects.contains(&entry.key);
                    if ui.checkbox(&mut on, &entry.name).changed() {
                        if on {
                            choice.subjects.insert(entry.key.clone());
                        } else {
                            choice.subjects.remove(&entry.key);
                        }
                    }
                    ui.label(muted(count).small());
                });
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
}

fn exams(ui: &mut Ui, catalog: &Catalog, choice: &mut Choice) {
    theme::heading(ui, "Competitive exams");
    ui.horizontal_wrapped(|ui| {
        for exam in &catalog.exams {
            let mut on = choice.exams.contains(&exam.id);
            let label = format!("{} ({} syllabus)", exam.name, exam.year);
            if ui.checkbox(&mut on, label).changed() {
                if on {
                    choice.exams.insert(exam.id.clone());
                } else {
                    choice.exams.remove(&exam.id);
                }
            }
            ui.add_space(8.0);
        }
    });
}

/// Where the lists came from, and fetching newer ones.
fn lists(ui: &mut Ui, state: &mut Open) {
    let origin = if state.downloaded {
        "downloaded"
    } else {
        "built into the app"
    };
    ui.label(
        muted(format!(
            "Lists dated {}, {origin}. Syllabuses change, so check them against your \
             school's or exam's own.",
            state.catalog.updated
        ))
        .small(),
    );
    egui::CollapsingHeader::new(strong("Online lists"))
        .default_open(state.status.as_ref().is_some_and(|(_, bad)| *bad))
        .show(ui, |ui| {
            ui.label("Address of a syllabus.json file, for example on GitHub:");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.address)
                        .desired_width(440.0)
                        .hint_text("https://github.com/you/lists/blob/main/syllabus.json"),
                );
                let ready = state.waiting.is_none() && !state.address.trim().is_empty();
                if ui
                    .add_enabled(ready, egui::Button::new("Get latest"))
                    .clicked()
                {
                    start_download(state);
                }
            });
        });
    if let Some((text, bad)) = &state.status {
        let color = if *bad {
            theme::colors().danger
        } else {
            theme::colors().muted
        };
        ui.label(RichText::new(text).color(color));
    }
}
