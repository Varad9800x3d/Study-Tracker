//! The data and every study calculation. No screen or file code lives here.

use crate::theme::minutes;
use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::{Unit, civil::Date};
use serde::{Deserialize, Serialize};

pub type Id = u64;

pub const FORMAT_VERSION: u32 = 1;
pub const MAX_SESSION_MINUTES: u32 = 16 * 60;
const MAX_NAME_CHARS: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Concepts,
    Formulas,
    Questions,
    Revision,
}

impl Category {
    pub const ALL: [Category; 4] = [
        Category::Concepts,
        Category::Formulas,
        Category::Questions,
        Category::Revision,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Category::Concepts => "Concepts",
            Category::Formulas => "Formulas",
            Category::Questions => "Questions",
            Category::Revision => "Revision",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Topic {
    pub id: Id,
    pub name: String,
    pub added: Date,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Subject {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub topics: Vec<Topic>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExamKind {
    Exam,
    Test,
}

impl ExamKind {
    pub fn name(self) -> &'static str {
        match self {
            ExamKind::Exam => "Exam",
            ExamKind::Test => "Test",
        }
    }
}

/// Days of study in a row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Streak {
    /// Up to today, or up to yesterday while today is still open.
    pub current: u32,
    pub best: u32,
    /// Whether today already counts.
    pub today: bool,
}

/// The part of one subject that an exam covers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Portion {
    pub subject_id: Id,
    pub topic_ids: Vec<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exam {
    pub id: Id,
    pub name: String,
    pub kind: ExamKind,
    pub date: Date,
    pub portions: Vec<Portion>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub result: String,
}

impl Exam {
    pub fn topic_ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.portions.iter().flat_map(|p| p.topic_ids.iter().copied())
    }

    pub fn is_upcoming(&self, today: Date) -> bool {
        !self.completed && self.date >= today
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub id: Id,
    pub date: Date,
    pub topic_id: Id,
    pub category: Category,
    pub minutes: u32,
    #[serde(default)]
    pub notes: String,
}

/// The study timer. It works from clock times rather than counting ticks, so it
/// stays right if the app is closed or busy. Times are Unix seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    /// The day the timer was started; the saved session gets this date.
    pub started: Date,
    /// Seconds counted before the current run.
    pub banked: u64,
    /// When the current run began. `None` while paused or stopped.
    pub running_since: Option<i64>,
    /// Stop was pressed and the time is waiting for a topic.
    pub stopped: bool,
}

impl Timer {
    pub fn start(today: Date, now: i64) -> Self {
        Timer {
            started: today,
            banked: 0,
            running_since: Some(now),
            stopped: false,
        }
    }

    pub fn elapsed(&self, now: i64) -> u64 {
        let run = self
            .running_since
            .map_or(0, |since| now.saturating_sub(since).max(0) as u64);
        (self.banked + run).min(u64::from(MAX_SESSION_MINUTES) * 60)
    }

    pub fn pause(&mut self, now: i64) {
        self.banked = self.elapsed(now);
        self.running_since = None;
    }

    /// Continues after a pause or a stop.
    pub fn resume(&mut self, now: i64) {
        if self.running_since.is_none() {
            self.running_since = Some(now);
        }
        self.stopped = false;
    }

    pub fn stop(&mut self, now: i64) {
        self.pause(now);
        self.stopped = true;
    }

    /// The time to log, to the nearest minute and never less than one.
    pub fn minutes(&self, now: i64) -> u32 {
        (((self.elapsed(now) + 30) / 60) as u32).clamp(1, MAX_SESSION_MINUTES)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub version: u32,
    pub next_id: Id,
    pub daily_target_minutes: u32,
    pub neglect_after_days: u32,
    pub subjects: Vec<Subject>,
    pub exams: Vec<Exam>,
    pub sessions: Vec<Session>,
    pub timer: Option<Timer>,
    /// The key of a colour theme.
    pub theme: String,
    /// Chimes for the timer and for reaching the target.
    pub sounds: bool,
    /// Closing the window keeps the app running beside the clock (Windows).
    pub close_to_tray: bool,
    /// Whether a day only counts towards the streak once the target is reached.
    pub streak_needs_target: bool,
    /// The key of a screen layout.
    pub layout: String,
    /// The key of the graph type: bars, line, area, candles or pie.
    pub graph: String,
    /// The last day the target was celebrated, so it happens once a day.
    pub celebrated_on: Option<Date>,
    /// Set once the starter subjects have been offered, so deleting one sticks.
    pub defaults_added: bool,
    /// Set once the first-time setup has been finished or skipped.
    pub setup_done: bool,
    /// Where newer syllabus lists are downloaded from.
    pub catalog_url: String,
}

impl Default for Data {
    fn default() -> Self {
        Data {
            version: FORMAT_VERSION,
            next_id: 1,
            daily_target_minutes: 120,
            neglect_after_days: 7,
            subjects: Vec::new(),
            exams: Vec::new(),
            sessions: Vec::new(),
            timer: None,
            theme: "daylight".to_owned(),
            sounds: true,
            close_to_tray: false,
            streak_needs_target: false,
            layout: "tabs".to_owned(),
            graph: "bars".to_owned(),
            celebrated_on: None,
            defaults_added: false,
            setup_done: false,
            catalog_url: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TopicStats {
    pub subject_id: Id,
    pub topic_id: Id,
    /// Session count per category, in `Category::ALL` order.
    pub sessions: [u32; 4],
    /// Minutes per category, in `Category::ALL` order.
    pub minutes: [u32; 4],
    pub last_studied: Option<Date>,
    /// Days since the last session, or since the topic was added if it has none.
    pub idle_days: i64,
}

impl TopicStats {
    pub fn total_sessions(&self) -> u32 {
        self.sessions.iter().sum()
    }

    pub fn total_minutes(&self) -> u32 {
        self.minutes.iter().sum()
    }

    pub fn needs_attention(&self, after_days: u32) -> bool {
        self.last_studied.is_none() || self.idle_days >= i64::from(after_days)
    }
}

pub fn days_between(from: Date, to: Date) -> i64 {
    from.until((Unit::Day, to))
        .map(|span| i64::from(span.get_days()))
        .unwrap_or(0)
}

fn clean_name<'a>(name: &str, existing: impl Iterator<Item = &'a str>) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Type a name first.".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("Keep names to {MAX_NAME_CHARS} characters or fewer."));
    }
    let lower = name.to_lowercase();
    for other in existing {
        if other.to_lowercase() == lower {
            return Err(format!("\"{other}\" already exists."));
        }
    }
    Ok(name.to_owned())
}

impl Data {
    fn new_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Makes sure new ids can never collide with ones already in the file.
    pub fn repair_ids(&mut self) {
        let highest = self
            .subjects
            .iter()
            .flat_map(|s| std::iter::once(s.id).chain(s.topics.iter().map(|t| t.id)))
            .chain(self.exams.iter().map(|e| e.id))
            .chain(self.sessions.iter().map(|s| s.id))
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(highest + 1);
    }

    pub fn subject(&self, id: Id) -> Option<&Subject> {
        self.subjects.iter().find(|s| s.id == id)
    }

    pub fn find_topic(&self, id: Id) -> Option<(&Subject, &Topic)> {
        self.subjects
            .iter()
            .find_map(|s| s.topics.iter().find(|t| t.id == id).map(|t| (s, t)))
    }

    /// What hovering over the icon beside the clock says: what has been studied
    /// today, by subject, and what the timer is doing. Windows allows 127
    /// characters, so subjects that don't fit are only counted.
    pub fn today_tooltip(&self, today: Date, now: i64) -> String {
        const LIMIT: usize = 127;
        let length = |text: &str| text.encode_utf16().count();
        let done: u32 = self.minutes_on(today).iter().sum();
        let mut text = format!(
            "Study Tracker\nToday: {} of {}",
            minutes(done),
            minutes(self.daily_target_minutes.max(1))
        );
        let timer = self.timer.as_ref().map(|t| {
            let time = minutes((t.elapsed(now) / 60) as u32);
            if t.stopped {
                format!("\n{time} on the timer, not saved")
            } else if t.running_since.is_some() {
                format!("\nTimer running: {time}")
            } else {
                format!("\nTimer paused: {time}")
            }
        });
        let timer = timer.unwrap_or_default();

        let by_subject = self.subject_minutes(today, today);
        let mut studied: Vec<(&str, u32)> = self
            .subjects
            .iter()
            .filter_map(|s| by_subject.get(&s.id).map(|&m| (s.name.as_str(), m)))
            .filter(|&(_, m)| m > 0)
            .collect();
        studied.sort_by_key(|&(_, m)| std::cmp::Reverse(m));
        for (i, &(name, spent)) in studied.iter().enumerate() {
            // Windows can read a lone "&" as an underline mark and drop it.
            let mut name = name.replace('&', "and");
            if name.chars().count() > 18 {
                name = name.chars().take(17).collect::<String>() + "\u{2026}";
            }
            let line = format!("\n{name}: {}", minutes(spent));
            let left = studied.len() - i - 1;
            let more = if left > 0 {
                length(&format!("\n+{left} more"))
            } else {
                0
            };
            if length(&text) + length(&line) + more + length(&timer) > LIMIT {
                text += &format!("\n+{} more", left + 1);
                break;
            }
            text += &line;
        }
        text + &timer
    }

    pub fn topic_count(&self) -> usize {
        self.subjects.iter().map(|s| s.topics.len()).sum()
    }

    pub fn topic_label(&self, id: Id) -> String {
        match self.find_topic(id) {
            Some((s, t)) => format!("{} / {}", s.name, t.name),
            None => "Deleted topic".into(),
        }
    }

    /// Adds Science, English and Maths, once. A subject you already have under
    /// one of those names is left as it is. Returns true if anything changed.
    pub fn add_default_subjects(&mut self) -> bool {
        if self.defaults_added {
            return false;
        }
        let defaults: [(&str, &[&str]); 3] = [
            ("Science", &["science"]),
            ("English", &["english"]),
            ("Maths", &["maths", "math", "mathematics"]),
        ];
        for (name, same_as) in defaults {
            let present = self
                .subjects
                .iter()
                .any(|s| same_as.iter().any(|n| s.name.eq_ignore_ascii_case(n)));
            if !present {
                // Can only fail for a repeated name, which was just ruled out.
                let _ = self.add_subject(name);
            }
        }
        self.defaults_added = true;
        true
    }

    /// Nobody has ever used this data for anything, so offering setup is safe.
    pub fn is_unused(&self) -> bool {
        self.topic_count() == 0
            && self.sessions.is_empty()
            && self.exams.is_empty()
            && self.timer.is_none()
    }

    /// Clears untouched starter subjects before real ones replace them.
    pub fn remove_empty_default_subjects(&mut self) {
        self.subjects.retain(|s| {
            !s.topics.is_empty() || !["Science", "English", "Maths"].contains(&s.name.as_str())
        });
    }

    pub fn add_subject(&mut self, name: &str) -> Result<Id, String> {
        let name = clean_name(name, self.subjects.iter().map(|s| s.name.as_str()))?;
        let id = self.new_id();
        self.subjects.push(Subject {
            id,
            name,
            topics: Vec::new(),
        });
        Ok(id)
    }

    pub fn rename_subject(&mut self, id: Id, name: &str) -> Result<(), String> {
        let others = self.subjects.iter().filter(|s| s.id != id);
        let name = clean_name(name, others.map(|s| s.name.as_str()))?;
        if let Some(s) = self.subjects.iter_mut().find(|s| s.id == id) {
            s.name = name;
        }
        Ok(())
    }

    pub fn delete_subject(&mut self, id: Id) {
        let topics: Vec<Id> = self
            .subject(id)
            .map(|s| s.topics.iter().map(|t| t.id).collect())
            .unwrap_or_default();
        for topic in topics {
            self.delete_topic(topic);
        }
        self.subjects.retain(|s| s.id != id);
        for exam in &mut self.exams {
            exam.portions.retain(|p| p.subject_id != id);
        }
    }

    pub fn add_topic(&mut self, subject_id: Id, name: &str, today: Date) -> Result<Id, String> {
        let subject = self
            .subject(subject_id)
            .ok_or("That subject no longer exists.")?;
        let name = clean_name(name, subject.topics.iter().map(|t| t.name.as_str()))?;
        let id = self.new_id();
        if let Some(s) = self.subjects.iter_mut().find(|s| s.id == subject_id) {
            s.topics.push(Topic {
                id,
                name,
                added: today,
            });
        }
        Ok(id)
    }

    pub fn rename_topic(&mut self, id: Id, name: &str) -> Result<(), String> {
        let (subject, _) = self.find_topic(id).ok_or("That topic no longer exists.")?;
        let others = subject.topics.iter().filter(|t| t.id != id);
        let name = clean_name(name, others.map(|t| t.name.as_str()))?;
        for subject in &mut self.subjects {
            if let Some(t) = subject.topics.iter_mut().find(|t| t.id == id) {
                t.name = name;
                break;
            }
        }
        Ok(())
    }

    /// Removes the topic, its study sessions and its place in any exam.
    pub fn delete_topic(&mut self, id: Id) {
        for subject in &mut self.subjects {
            subject.topics.retain(|t| t.id != id);
        }
        self.sessions.retain(|s| s.topic_id != id);
        for exam in &mut self.exams {
            for portion in &mut exam.portions {
                portion.topic_ids.retain(|&t| t != id);
            }
        }
    }

    pub fn session_count(&self, topic_id: Id) -> usize {
        self.sessions.iter().filter(|s| s.topic_id == topic_id).count()
    }

    /// Adds the session when its id is 0, otherwise replaces the one with that id.
    pub fn save_session(&mut self, mut session: Session, today: Date) -> Result<Id, String> {
        if self.find_topic(session.topic_id).is_none() {
            return Err("Choose a topic.".into());
        }
        if session.minutes == 0 || session.minutes > MAX_SESSION_MINUTES {
            return Err("Time must be between 1 minute and 16 hours.".into());
        }
        if session.date > today {
            return Err("You can't log study for a future date.".into());
        }
        session.notes = session.notes.trim().to_owned();
        if session.id == 0 {
            session.id = self.new_id();
            let id = session.id;
            self.sessions.push(session);
            return Ok(id);
        }
        let slot = self
            .sessions
            .iter_mut()
            .find(|s| s.id == session.id)
            .ok_or("That session no longer exists.")?;
        let id = session.id;
        *slot = session;
        Ok(id)
    }

    pub fn delete_session(&mut self, id: Id) {
        self.sessions.retain(|s| s.id != id);
    }

    /// Adds the exam when its id is 0, otherwise replaces the one with that id.
    pub fn save_exam(&mut self, mut exam: Exam) -> Result<Id, String> {
        exam.name = exam.name.trim().to_owned();
        if exam.name.is_empty() {
            return Err("Give the exam or test a name.".into());
        }
        // An imported exam can be saved before anyone says what it covers.
        if exam.id == 0 && exam.portions.is_empty() {
            return Err("Tick at least one subject.".into());
        }
        if exam.id == 0 {
            exam.id = self.new_id();
            let id = exam.id;
            self.exams.push(exam);
            return Ok(id);
        }
        let id = exam.id;
        let slot = self
            .exams
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or("That exam no longer exists.")?;
        *slot = exam;
        Ok(id)
    }

    pub fn delete_exam(&mut self, id: Id) {
        self.exams.retain(|e| e.id != id);
    }

    /// Adds exams read from a calendar file.
    pub fn import_exams(&mut self, exams: Vec<Exam>) {
        for mut exam in exams {
            exam.id = self.new_id();
            self.exams.push(exam);
        }
    }

    pub fn has_exam(&self, name: &str, date: Date) -> bool {
        let name = name.trim().to_lowercase();
        self.exams
            .iter()
            .any(|e| e.date == date && e.name.to_lowercase() == name)
    }

    /// The subjects a title such as "Maths unit test" mentions.
    pub fn subjects_named_in(&self, title: &str) -> Vec<&Subject> {
        // Words only, so "Art" isn't found inside "Start".
        let words = |text: &str| {
            let words: Vec<String> = text
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(|w| match w {
                    "math" | "mathematics" => "maths".to_owned(),
                    other => other.to_owned(),
                })
                .collect();
            format!(" {} ", words.join(" "))
        };
        let title = words(title);
        self.subjects
            .iter()
            .filter(|s| {
                let name = words(&s.name);
                name.len() > 2 && title.contains(&name)
            })
            .collect()
    }

    /// Minutes of each type, on every day that has any.
    pub fn minutes_by_day(&self) -> BTreeMap<Date, [u32; 4]> {
        let mut days = BTreeMap::new();
        for s in &self.sessions {
            days.entry(s.date).or_insert([0; 4])[s.category.index()] += s.minutes;
        }
        days
    }

    /// Time per subject between two days, both included.
    pub fn subject_minutes(&self, from: Date, to: Date) -> HashMap<Id, u32> {
        let subject_of: HashMap<Id, Id> = self
            .subjects
            .iter()
            .flat_map(|s| s.topics.iter().map(move |t| (t.id, s.id)))
            .collect();
        let mut totals = HashMap::new();
        for session in &self.sessions {
            if session.date >= from
                && session.date <= to
                && let Some(&subject) = subject_of.get(&session.topic_id)
            {
                *totals.entry(subject).or_insert(0) += session.minutes;
            }
        }
        totals
    }

    pub fn streak(&self, today: Date) -> Streak {
        let needed = if self.streak_needs_target {
            self.daily_target_minutes.max(1)
        } else {
            1
        };
        let mut streak = Streak::default();
        let mut run = 0;
        let mut previous: Option<Date> = None;
        for (&day, parts) in self.minutes_by_day().range(..=today) {
            if parts.iter().sum::<u32>() < needed {
                continue;
            }
            let follows = previous.is_some_and(|p| days_between(p, day) == 1);
            run = if follows { run + 1 } else { 1 };
            previous = Some(day);
            streak.best = streak.best.max(run);
        }
        if let Some(last) = previous {
            let gap = days_between(last, today);
            // Yesterday's run is still alive: today isn't over.
            if gap <= 1 {
                streak.current = run;
            }
            streak.today = gap == 0;
        }
        streak
    }

    pub fn minutes_on(&self, date: Date) -> [u32; 4] {
        let mut totals = [0; 4];
        for s in self.sessions.iter().filter(|s| s.date == date) {
            totals[s.category.index()] += s.minutes;
        }
        totals
    }

    /// One entry per topic, in subject order.
    pub fn topic_stats(&self, today: Date) -> Vec<TopicStats> {
        let mut stats = Vec::with_capacity(self.topic_count());
        let mut slot = HashMap::new();
        for subject in &self.subjects {
            for topic in &subject.topics {
                slot.insert(topic.id, stats.len());
                stats.push(TopicStats {
                    subject_id: subject.id,
                    topic_id: topic.id,
                    sessions: [0; 4],
                    minutes: [0; 4],
                    last_studied: None,
                    idle_days: days_between(topic.added, today).max(0),
                });
            }
        }
        for session in &self.sessions {
            let Some(&i) = slot.get(&session.topic_id) else {
                continue;
            };
            let entry: &mut TopicStats = &mut stats[i];
            let c = session.category.index();
            entry.sessions[c] += 1;
            entry.minutes[c] += session.minutes;
            entry.last_studied = entry.last_studied.max(Some(session.date));
        }
        for entry in &mut stats {
            if let Some(last) = entry.last_studied {
                entry.idle_days = days_between(last, today).max(0);
            }
        }
        stats
    }

    /// Topics that need attention: never-started first, then the longest ignored.
    pub fn neglected(&self, today: Date) -> Vec<TopicStats> {
        let mut list: Vec<TopicStats> = self
            .topic_stats(today)
            .into_iter()
            .filter(|t| t.needs_attention(self.neglect_after_days))
            .collect();
        list.sort_by_key(|t| (t.last_studied.is_some(), -t.idle_days));
        list
    }

    /// Exams still ahead, soonest first.
    pub fn upcoming_exams(&self, today: Date) -> Vec<&Exam> {
        let mut list: Vec<&Exam> = self.exams.iter().filter(|e| e.is_upcoming(today)).collect();
        list.sort_by_key(|e| e.date);
        list
    }

    /// Completed exams and ones whose date has passed, newest first.
    pub fn past_exams(&self, today: Date) -> Vec<&Exam> {
        let mut list: Vec<&Exam> = self.exams.iter().filter(|e| !e.is_upcoming(today)).collect();
        list.sort_by_key(|e| std::cmp::Reverse(e.date));
        list
    }

    /// Days until the soonest upcoming exam that includes each topic.
    pub fn days_to_exam(&self, today: Date) -> HashMap<Id, i64> {
        let mut map = HashMap::new();
        for exam in self.upcoming_exams(today) {
            for topic in exam.topic_ids() {
                map.entry(topic).or_insert(days_between(today, exam.date));
            }
        }
        map
    }

    /// (topics with at least one session, topics on the exam)
    pub fn exam_coverage(&self, exam: &Exam) -> (usize, usize) {
        let studied: HashSet<Id> = self.sessions.iter().map(|s| s.topic_id).collect();
        let total = exam.topic_ids().count();
        let done = exam.topic_ids().filter(|t| studied.contains(t)).count();
        (done, total)
    }

    pub fn exam_minutes(&self, exam: &Exam) -> u32 {
        let topics: HashSet<Id> = exam.topic_ids().collect();
        self.sessions
            .iter()
            .filter(|s| topics.contains(&s.topic_id))
            .map(|s| s.minutes)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn sample() -> (Data, Id, Id, Id) {
        let mut data = Data::default();
        let physics = data.add_subject("Physics").unwrap();
        let kinematics = data
            .add_topic(physics, "Kinematics", date(2026, 12, 1))
            .unwrap();
        let optics = data.add_topic(physics, "Optics", date(2026, 12, 1)).unwrap();
        (data, physics, kinematics, optics)
    }

    fn session(topic_id: Id, day: i8, category: Category, minutes: u32) -> Session {
        Session {
            id: 0,
            date: date(2026, 12, day),
            topic_id,
            category,
            minutes,
            notes: String::new(),
        }
    }

    #[test]
    fn counts_sessions_and_time_per_category() {
        let (mut data, _, kinematics, _) = sample();
        let today = date(2026, 12, 26);
        for (day, category, minutes) in [
            (20, Category::Concepts, 30),
            (26, Category::Concepts, 15),
            (22, Category::Questions, 45),
        ] {
            data.save_session(session(kinematics, day, category, minutes), today)
                .unwrap();
        }
        let stats = data.topic_stats(today);
        assert_eq!(stats[0].sessions, [2, 0, 1, 0]);
        assert_eq!(stats[0].minutes, [45, 0, 45, 0]);
        assert_eq!(stats[0].total_sessions(), 3);
        assert_eq!(stats[0].total_minutes(), 90);
        assert_eq!(stats[0].last_studied, Some(today));
        assert_eq!(data.minutes_on(today), [15, 0, 0, 0]);
    }

    #[test]
    fn neglected_lists_unstarted_then_longest_ignored() {
        let (mut data, physics, kinematics, optics) = sample();
        let today = date(2026, 12, 26);
        let waves = data.add_topic(physics, "Waves", today).unwrap();
        data.save_session(session(kinematics, 10, Category::Revision, 20), today)
            .unwrap();
        let ids: Vec<Id> = data.neglected(today).iter().map(|t| t.topic_id).collect();
        assert_eq!(ids, [optics, waves, kinematics]);

        data.save_session(session(kinematics, 25, Category::Revision, 20), today)
            .unwrap();
        let ids: Vec<Id> = data.neglected(today).iter().map(|t| t.topic_id).collect();
        assert_eq!(ids, [optics, waves]);
    }

    #[test]
    fn neglect_limit_is_inclusive() {
        let (mut data, _, kinematics, _) = sample();
        let today = date(2026, 12, 26);
        data.save_session(session(kinematics, 19, Category::Formulas, 5), today)
            .unwrap();
        let stats = &data.topic_stats(today)[0];
        assert_eq!(stats.idle_days, 7);
        assert!(stats.needs_attention(7));
        assert!(!stats.needs_attention(8));
    }

    #[test]
    fn rejects_bad_sessions_and_duplicate_names() {
        let (mut data, physics, kinematics, _) = sample();
        let today = date(2026, 12, 26);
        assert!(data.save_session(session(kinematics, 27, Category::Concepts, 30), today).is_err());
        assert!(data.save_session(session(kinematics, 26, Category::Concepts, 0), today).is_err());
        assert!(data.save_session(session(999, 26, Category::Concepts, 30), today).is_err());
        assert!(data.add_subject("  physics ").is_err());
        assert!(data.add_topic(physics, "OPTICS", today).is_err());
        assert!(data.add_topic(physics, "   ", today).is_err());
        assert!(data.rename_topic(kinematics, "Kinematics").is_ok());
    }

    #[test]
    fn editing_a_session_replaces_it() {
        let (mut data, _, kinematics, _) = sample();
        let today = date(2026, 12, 26);
        let id = data
            .save_session(session(kinematics, 26, Category::Concepts, 30), today)
            .unwrap();
        let mut edited = session(kinematics, 26, Category::Questions, 50);
        edited.id = id;
        data.save_session(edited, today).unwrap();
        assert_eq!(data.sessions.len(), 1);
        assert_eq!(data.minutes_on(today), [0, 0, 50, 0]);
    }

    #[test]
    fn exams_track_coverage_and_survive_deletions() {
        let (mut data, physics, kinematics, optics) = sample();
        let today = date(2026, 12, 26);
        let maths = data.add_subject("Maths").unwrap();
        let limits = data.add_topic(maths, "Limits", today).unwrap();
        data.save_exam(Exam {
            id: 0,
            name: "Midterm".into(),
            kind: ExamKind::Exam,
            date: date(2027, 1, 5),
            portions: vec![
                Portion { subject_id: physics, topic_ids: vec![kinematics, optics] },
                Portion { subject_id: maths, topic_ids: vec![limits] },
            ],
            notes: String::new(),
            completed: false,
            result: String::new(),
        })
        .unwrap();
        data.save_session(session(kinematics, 26, Category::Concepts, 30), today)
            .unwrap();
        assert_eq!(data.exam_coverage(&data.exams[0]), (1, 3));
        assert_eq!(data.exam_minutes(&data.exams[0]), 30);
        assert_eq!(data.days_to_exam(today)[&limits], 10);

        data.delete_topic(kinematics);
        assert!(data.sessions.is_empty());
        assert_eq!(data.exam_coverage(&data.exams[0]), (0, 2));

        data.delete_subject(physics);
        assert_eq!(data.exams[0].portions.len(), 1);
    }

    #[test]
    fn timer_counts_only_while_running() {
        let mut timer = Timer::start(date(2026, 12, 27), 1_000);
        assert_eq!(timer.elapsed(1_600), 600);
        timer.pause(1_600);
        assert_eq!(timer.elapsed(9_000), 600);
        timer.resume(9_000);
        timer.stop(9_300);
        assert!(timer.stopped);
        assert_eq!(timer.elapsed(50_000), 900);
        assert_eq!(timer.minutes(50_000), 15);
        timer.resume(50_000);
        assert!(!timer.stopped);
        assert_eq!(timer.elapsed(50_060), 960);
    }

    #[test]
    fn timer_minutes_round_and_stay_in_range() {
        let timer = Timer::start(date(2026, 12, 27), 0);
        assert_eq!(timer.minutes(5), 1);
        assert_eq!(timer.minutes(89), 1);
        assert_eq!(timer.minutes(90), 2);
        assert_eq!(timer.minutes(10_000_000), MAX_SESSION_MINUTES);
        // A clock that was set backwards must not produce nonsense.
        assert_eq!(timer.elapsed(-500), 0);
    }

    #[test]
    fn data_saved_before_the_timer_still_loads() {
        let old = r#"{"version":1,"next_id":5,"daily_target_minutes":90,
            "neglect_after_days":7,"subjects":[{"id":1,"name":"Physics","topics":[]}],
            "exams":[],"sessions":[]}"#;
        let data: Data = serde_json::from_str(old).unwrap();
        assert_eq!(data.subjects.len(), 1);
        assert_eq!(data.daily_target_minutes, 90);
        assert!(data.timer.is_none());
    }

    #[test]
    fn past_and_completed_exams_are_not_upcoming() {
        let (mut data, physics, ..) = sample();
        let today = date(2026, 12, 26);
        for (day, completed) in [(25, false), (26, false), (30, true)] {
            data.save_exam(Exam {
                id: 0,
                name: format!("Test {day}"),
                kind: ExamKind::Test,
                date: date(2026, 12, day),
                portions: vec![Portion { subject_id: physics, topic_ids: vec![] }],
                notes: String::new(),
                completed,
                result: String::new(),
            })
            .unwrap();
        }
        assert_eq!(data.upcoming_exams(today).len(), 1);
        assert_eq!(data.past_exams(today).len(), 2);
    }

    fn names(data: &Data) -> Vec<&str> {
        data.subjects.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn starter_subjects_are_added_once() {
        let mut data = Data::default();
        assert!(data.add_default_subjects());
        assert_eq!(names(&data), ["Science", "English", "Maths"]);

        data.delete_subject(data.subjects[1].id);
        assert!(!data.add_default_subjects());
        assert_eq!(names(&data), ["Science", "Maths"]);
    }

    #[test]
    fn starter_subjects_do_not_duplicate_existing_ones() {
        // Data saved by the previous version has none of the new settings.
        let old = r#"{"version":1,"next_id":3,"subjects":[
            {"id":1,"name":"Mathematics","topics":[]},
            {"id":2,"name":"english","topics":[]}]}"#;
        let mut data: Data = serde_json::from_str(old).unwrap();
        assert!(data.sounds && !data.defaults_added);
        assert!(data.add_default_subjects());
        assert_eq!(names(&data), ["Mathematics", "english", "Science"]);
    }

    fn log(data: &mut Data, topic_id: Id, day: i8, minutes: u32) {
        let session = Session {
            id: 0,
            date: date(2026, 12, day),
            topic_id,
            category: Category::Concepts,
            minutes,
            notes: String::new(),
        };
        data.save_session(session, date(2026, 12, 29)).unwrap();
    }

    #[test]
    fn totals_time_per_subject_between_two_days() {
        let (mut data, physics, topic, _) = sample();
        for day in [1, 10, 20] {
            log(&mut data, topic, day, 15);
        }
        let totals = data.subject_minutes(date(2026, 12, 10), date(2026, 12, 20));
        assert_eq!(totals.get(&physics), Some(&30));
    }

    #[test]
    fn streak_counts_days_in_a_row() {
        let (mut data, _, topic, _) = sample();
        let today = date(2026, 12, 29);
        assert_eq!(data.streak(today), Streak::default());
        for day in [10, 11, 12, 13, 27, 28] {
            log(&mut data, topic, day, 30);
        }
        // Today has nothing yet, so yesterday's run stands.
        let streak = data.streak(today);
        assert_eq!((streak.current, streak.best, streak.today), (2, 4, false));
        log(&mut data, topic, 29, 5);
        let streak = data.streak(today);
        assert_eq!((streak.current, streak.today), (3, true));
        // A missed day ends it.
        assert_eq!(data.streak(date(2026, 12, 31)).current, 0);
    }

    #[test]
    fn streak_can_ask_for_the_full_target() {
        let (mut data, _, topic, _) = sample();
        data.daily_target_minutes = 60;
        log(&mut data, topic, 28, 60);
        log(&mut data, topic, 29, 30);
        assert_eq!(data.streak(date(2026, 12, 29)).current, 2);
        data.streak_needs_target = true;
        let streak = data.streak(date(2026, 12, 29));
        assert_eq!((streak.current, streak.today), (1, false));
    }

    #[test]
    fn finds_subjects_named_in_a_title() {
        let mut data = Data::default();
        data.add_subject("Maths").unwrap();
        data.add_subject("Art").unwrap();
        data.add_subject("Computer Science").unwrap();
        let found = |title: &str| -> Vec<String> {
            data.subjects_named_in(title)
                .iter()
                .map(|s| s.name.clone())
                .collect()
        };
        assert_eq!(found("Mathematics unit test"), ["Maths"]);
        assert_eq!(found("Start of term"), [""; 0]);
        assert_eq!(found("computer-science practical"), ["Computer Science"]);
    }

    #[test]
    fn the_tray_tooltip_tells_today_and_fits() {
        let (mut data, _, kinematics, _) = sample();
        let today = date(2026, 12, 29);
        data.daily_target_minutes = 120;
        assert_eq!(data.today_tooltip(today, 0), "Study Tracker\nToday: 0m of 2h");

        log(&mut data, kinematics, 29, 50);
        let name = data.subjects[0].name.clone();
        let text = data.today_tooltip(today, 1_000);
        assert_eq!(text, format!("Study Tracker\nToday: 50m of 2h\n{name}: 50m"));

        let mut timer = Timer::start(today, 1_000);
        data.timer = Some(timer.clone());
        let running = data.today_tooltip(today, 1_000 + 25 * 60);
        assert!(running.ends_with("\nTimer running: 25m"), "{running}");
        timer.pause(1_000 + 600);
        data.timer = Some(timer);
        let paused = data.today_tooltip(today, 9_000);
        assert!(paused.ends_with("\nTimer paused: 10m"), "{paused}");

        // More subjects than there is room for.
        for i in 0..8 {
            let id = data.next_id;
            data.next_id += 2;
            let mut subject = data.subjects[0].clone();
            subject.id = id;
            subject.name = format!("History & Civics of the Modern World {i}");
            subject.topics.truncate(1);
            subject.topics[0].id = id + 1;
            data.subjects.push(subject);
            log(&mut data, id + 1, 29, 20 + i);
        }
        let text = data.today_tooltip(today, 9_000);
        assert!(text.encode_utf16().count() <= 127, "{text}");
        assert!(text.contains(" more\nTimer paused"), "{text}");
        assert!(!text.contains('&'));
    }
}
