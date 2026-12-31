//! App state, settings, dialogs and saving.

use std::time::Duration;

use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{PopupCloseBehavior, RichText, Sense, Ui};
use jiff::civil::Date;

use crate::model::{Data, Id};
use crate::sound::{self, Cue};
use crate::store::Store;
use crate::theme::{self, strong};
use crate::ui::{
    calendar,
    celebrate::Party,
    splash::Splash,
    exams, import, journal,
    layouts::{self, Style},
    log_form::LogForm,
    progress, setup, subjects, timer, today, topics,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Today,
    Journal,
    Topics,
    Calendar,
    Exams,
    Subjects,
}

/// Something destructive that waits for a yes.
#[derive(Clone, Copy)]
pub enum Deletion {
    Subject(Id),
    Topic(Id),
    Session(Id),
    Exam(Id),
}

struct Notice {
    text: String,
    is_error: bool,
    expires: Option<f64>,
}

pub struct App {
    pub data: Data,
    store: Store,
    pub today: Date,
    pub tab: Tab,
    /// Set after any edit; the data is written at the end of the frame.
    pub changed: bool,
    notice: Option<Notice>,
    new_notice: Option<(String, bool)>,
    pub confirm: Option<Deletion>,
    retry_save_at: f64,
    pub log: LogForm,
    pub timer: timer::State,
    /// The timer's own page is showing in place of the app.
    pub full_timer: bool,
    pub journal: journal::State,
    pub topics: topics::State,
    pub exams: exams::State,
    splash: Splash,
    pub calendar: calendar::State,
    pub import: import::State,
    pub subjects: subjects::State,
    pub setup: setup::State,
    pub motion: progress::Motion,
    party: Party,
}

fn current_date() -> Date {
    jiff::Zoned::now().date()
}

impl App {
    pub fn new(store: Store, mut data: Data, warning: Option<String>) -> Self {
        let today = current_date();
        // A new user gets the setup pop-up. Anyone already using the app doesn't.
        let first_run = !data.setup_done && data.is_unused();
        let mut changed = false;
        if !first_run {
            changed = data.add_default_subjects() || !data.setup_done;
            data.setup_done = true;
        }
        // A timer left going shows its page again.
        let full_timer = data.timer.as_ref().is_some_and(|t| !t.stopped);
        let mut app = App {
            data,
            store,
            today,
            tab: Tab::Today,
            changed,
            notice: None,
            new_notice: warning.map(|w| (w, true)),
            confirm: None,
            retry_save_at: 0.0,
            log: LogForm::new(today),
            timer: Default::default(),
            full_timer,
            journal: Default::default(),
            topics: Default::default(),
            exams: Default::default(),
            splash: Default::default(),
            calendar: Default::default(),
            import: Default::default(),
            subjects: Default::default(),
            setup: Default::default(),
            motion: Default::default(),
            party: Default::default(),
        };
        if first_run {
            setup::open(&mut app, true);
        }
        app
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.new_notice = Some((text.into(), false));
    }

    pub fn complain(&mut self, text: impl Into<String>) {
        self.new_notice = Some((text.into(), true));
    }

    /// Jumps to the log form with this topic already chosen.
    pub fn log_topic(&mut self, topic_id: Id) {
        if let Some((subject, _)) = self.data.find_topic(topic_id) {
            self.log.subject = Some(subject.id);
            self.log.topic = Some(topic_id);
            self.tab = Tab::Today;
        }
    }

    pub fn save_now(&mut self) {
        if self.changed {
            match self.store.save(&self.data) {
                Ok(()) => self.changed = false,
                Err(e) => crate::shell::message_box(&e),
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let now = current_date();
        if now != self.today {
            // Keep the form on "today" when the app is left open past midnight.
            if self.log.date == self.today {
                self.log.date = now;
            }
            self.today = now;
        }
        ctx.request_repaint_after(Duration::from_secs(60));

        self.animate_progress(&ctx);
        if self.full_timer && self.data.timer.is_some() {
            timer::page(self, ui);
        } else {
            self.full_timer = false;
            layouts::show(self, ui);
        }

        timer::dialog(self, &ctx);
        timer::keep_ticking(self, &ctx);
        self.confirm_dialog(&ctx);
        setup::dialog(self, &ctx);
        import::update(self, &ctx);
        let done: u32 = self.data.minutes_on(self.today).iter().sum();
        let target = self.data.daily_target_minutes.max(1);
        let detail = if done >= target {
            let streak = self.data.streak(self.today);
            let row = match streak.current {
                0 | 1 => "Well done!".to_owned(),
                days => format!("{days} days in a row!"),
            };
            format!("{} studied today. {row}", theme::minutes(done))
        } else {
            // Only the preview gets here.
            format!(
                "A preview. You're at {} of {} so far.",
                theme::minutes(done),
                theme::minutes(target)
            )
        };
        self.party.draw(&ctx, &detail);
        self.splash.draw(&ctx);
        self.autosave(&ctx);
    }

    fn animate_progress(&mut self, ctx: &egui::Context) {
        let time = ctx.input(|i| i.time);
        let minutes = self.data.minutes_on(self.today);
        let target = self.data.daily_target_minutes.max(1);
        let filled = self.motion.update(self.today, minutes, target, time);
        if filled && self.data.celebrated_on != Some(self.today) {
            self.data.celebrated_on = Some(self.today);
            self.changed = true;
            self.celebrate(time);
        }
        if self.motion.moving(time) {
            ctx.request_repaint();
        }
    }

    fn celebrate(&mut self, time: f64) {
        self.party.start(time);
        if self.data.sounds {
            sound::play(Cue::Goal);
        }
    }

    /// The screen for the chosen tab, whichever layout is around it.
    pub fn content(&mut self, ui: &mut Ui) {
        self.notice_bar(ui);
        match self.tab {
            Tab::Today => today::show(self, ui),
            Tab::Journal => journal::show(self, ui),
            Tab::Topics => topics::show(self, ui),
            Tab::Calendar => calendar::show(self, ui),
            Tab::Exams => exams::show(self, ui),
            Tab::Subjects => subjects::show(self, ui),
        }
    }

    pub fn settings_button(&mut self, ui: &mut Ui) {
        let menu = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        // An empty button with the gear drawn over it.
        let button = egui::Button::new("").min_size(egui::vec2(32.0, 28.0));
        let (response, _) = MenuButton::from_button(button)
            .config(menu)
            .ui(ui, |ui| self.settings(ui));
        gear(ui.painter(), response.rect.center(), theme::colors().ink);
        response.on_hover_text("Settings");
    }

    fn settings(&mut self, ui: &mut Ui) {
        // Side by side, so the menu fits in a small window.
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(170.0);
                ui.label(strong("Layout"));
                let current = Style::from_key(&self.data.layout);
                for style in Style::ALL {
                    ui.horizontal(|ui| {
                        layouts::sample(ui, style);
                        if ui.radio(current == style, style.name()).clicked() && current != style {
                            self.data.layout = style.key().to_owned();
                            self.changed = true;
                            ui.ctx().request_repaint();
                        }
                    });
                }
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(150.0);
                ui.label(strong("Theme"));
                for t in &theme::THEMES {
                    ui.horizontal(|ui| {
                        theme::sample(ui, t);
                        let chosen = theme::colors().key == t.key;
                        if ui.radio(chosen, t.name).clicked() && !chosen {
                            theme::choose(ui.ctx(), t.key);
                            self.data.theme = t.key.to_owned();
                            self.changed = true;
                        }
                    });
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.data.sounds, "Sounds").changed() {
                self.changed = true;
                // Turning them on plays one, so you can check the volume.
                if self.data.sounds {
                    sound::play(Cue::Start);
                }
            }
            ui.add_space(12.0);
            if ui.button("Preview the celebration").clicked() {
                let time = ui.input(|i| i.time);
                self.celebrate(time);
                ui.close();
            }
        });
        if ui
            .checkbox(&mut self.data.streak_needs_target, "Streak needs the full daily target")
            .on_hover_text("Otherwise any study on a day keeps the streak going.")
            .changed()
        {
            self.changed = true;
        }
        if cfg!(windows)
            && ui
                .checkbox(&mut self.data.close_to_tray, "Closing keeps it in the system tray")
                .on_hover_text(
                    "The close button hides the window. Open or quit from the icon beside the clock.",
                )
                .changed()
        {
            self.changed = true;
        }
        if ui.button("Add ready-made subjects…").clicked() {
            setup::open(self, false);
            ui.close();
        }
    }

    fn notice_bar(&mut self, ui: &mut Ui) {
        let time = ui.input(|i| i.time);
        if let Some((text, is_error)) = self.new_notice.take() {
            self.notice = Some(Notice {
                text,
                is_error,
                expires: (!is_error).then_some(time + 4.0),
            });
            ui.ctx().request_repaint_after(Duration::from_secs_f64(4.1));
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|n| n.expires.is_some_and(|e| time >= e))
        {
            self.notice = None;
        }
        let Some(notice) = &self.notice else { return };
        let color = if notice.is_error {
            theme::colors().danger
        } else {
            theme::colors().success
        };
        let mut dismiss = false;
        ui.horizontal_wrapped(|ui| {
            theme::swatch(ui, color);
            ui.label(RichText::new(&notice.text).color(color));
            dismiss = ui.small_button("Dismiss").clicked();
        });
        if dismiss {
            self.notice = None;
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(deletion) = self.confirm else { return };
        let (title, detail) = match deletion {
            Deletion::Subject(id) => {
                let Some(s) = self.data.subject(id) else {
                    self.confirm = None;
                    return;
                };
                let sessions: usize = s.topics.iter().map(|t| self.data.session_count(t.id)).sum();
                (
                    format!("Delete {}?", s.name),
                    format!(
                        "This also deletes {} and {}. It can't be undone.",
                        theme::plural(s.topics.len(), "topic"),
                        theme::plural(sessions, "logged session"),
                    ),
                )
            }
            Deletion::Topic(id) => (
                format!("Delete {}?", self.data.topic_label(id)),
                format!(
                    "This also deletes {}. It can't be undone.",
                    theme::plural(self.data.session_count(id), "logged session"),
                ),
            ),
            Deletion::Session(_) => (
                "Delete this session?".to_owned(),
                "It is removed from your totals. This can't be undone.".to_owned(),
            ),
            Deletion::Exam(_) => (
                "Delete this exam or test?".to_owned(),
                "Your study sessions are kept.".to_owned(),
            ),
        };

        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(title).heading());
            ui.label(detail);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let delete = egui::Button::new(strong("Delete").color(theme::colors().on_fill))
                    .sense(Sense::click());
                if theme::filled(ui, theme::colors().danger, |ui| ui.add(delete)).clicked() {
                    answer = Some(true);
                }
                if ui.button("Keep it").clicked() {
                    answer = Some(false);
                }
            });
        });
        if modal.should_close() {
            answer = Some(false);
        }

        if answer == Some(true) {
            match deletion {
                Deletion::Subject(id) => self.data.delete_subject(id),
                Deletion::Topic(id) => self.data.delete_topic(id),
                Deletion::Session(id) => self.data.delete_session(id),
                Deletion::Exam(id) => self.data.delete_exam(id),
            }
            self.changed = true;
            self.say("Deleted.");
        }
        if answer.is_some() {
            self.confirm = None;
            ctx.request_repaint();
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        let time = ctx.input(|i| i.time);
        // Wait for the mouse to be released so dragging a number writes once.
        if !self.changed || ctx.egui_is_using_pointer() || time < self.retry_save_at {
            return;
        }
        match self.store.save(&self.data) {
            Ok(()) => self.changed = false,
            Err(e) => {
                self.retry_save_at = time + 5.0;
                self.complain(e);
                ctx.request_repaint_after(Duration::from_secs(5));
            }
        }
    }

    /// What hovering over the tray icon says, as of this moment.
    pub fn tooltip(&self) -> String {
        let now = jiff::Timestamp::now().as_second();
        self.data.today_tooltip(current_date(), now)
    }

    /// Whether the timer is counting.
    pub fn timing(&self) -> bool {
        self.data
            .timer
            .as_ref()
            .is_some_and(|t| t.running_since.is_some())
    }

    pub fn folder(&self) -> std::path::PathBuf {
        self.store.dir().to_owned()
    }

    pub fn data_folder(&self) -> String {
        self.store.dir().display().to_string()
    }
}

/// Eight teeth round a hole.
fn gear(painter: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    let at = |radius: f32, degrees: f32| {
        let angle = degrees.to_radians();
        center + egui::vec2(angle.cos(), angle.sin()) * radius
    };
    let outline = (0..8)
        .flat_map(|tooth| {
            let a = tooth as f32 * 45.0;
            [
                at(6.4, a - 16.0),
                at(9.0, a - 10.0),
                at(9.0, a + 10.0),
                at(6.4, a + 16.0),
            ]
        })
        .collect();
    let line = egui::Stroke::new(1.5_f32, color);
    painter.add(egui::Shape::closed_line(outline, line));
    painter.circle_stroke(center, 2.8, line);
}
