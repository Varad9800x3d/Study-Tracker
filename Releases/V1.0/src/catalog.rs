//! Ready-made subject and topic lists for school boards and competitive exams.
//!
//! The lists live in one file, `syllabus.json`. The app downloads it from the
//! address the user gives, keeps the last good copy next to their data, and
//! falls back to the copy built into the program.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::Duration;

use jiff::civil::Date;
use serde::Deserialize;

use crate::model::{Data, Id};

const BUILT_IN: &str = include_str!("../catalog/syllabus.json");
const CACHE_FILE: &str = "syllabus.json";
const FORMAT: u32 = 1;
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Where to look when the user hasn't set an address. Fill this in once the
/// file is published, and new users get updates without doing anything.
pub const DEFAULT_ADDRESS: &str = "";

#[derive(Deserialize)]
pub struct Catalog {
    format: u32,
    /// Goes up with every edit to the file.
    pub version: u32,
    pub updated: String,
    pub streams: Vec<Stream>,
    pub boards: Vec<Board>,
    pub exams: Vec<Exam>,
}

#[derive(Deserialize)]
pub struct Stream {
    pub id: String,
    pub name: String,
    /// Subject keys ticked when the stream is picked.
    pub subjects: Vec<String>,
}

#[derive(Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    /// "11" and "12".
    pub classes: BTreeMap<String, Vec<Entry>>,
}

#[derive(Deserialize)]
pub struct Entry {
    pub key: String,
    pub name: String,
    /// Empty when there is no list yet; the subject can still be added.
    #[serde(default)]
    pub topics: Vec<String>,
    /// Streams this list is wrong for, such as Science maths for Commerce.
    #[serde(default)]
    pub not_streams: Vec<String>,
}

impl Entry {
    pub fn topics_for(&self, stream: Option<&str>) -> &[String] {
        match stream {
            Some(s) if self.not_streams.iter().any(|n| n == s) => &[],
            _ => &self.topics,
        }
    }
}

#[derive(Deserialize)]
pub struct Exam {
    pub id: String,
    pub name: String,
    /// Added after subject names, as in "Physics (NEET)".
    pub short: String,
    /// The edition of the syllabus.
    pub year: String,
    pub subjects: Vec<ExamSubject>,
}

#[derive(Deserialize)]
pub struct ExamSubject {
    pub name: String,
    pub topics: Vec<String>,
}

/// Reads and sanity-checks a syllabus file.
pub fn parse(bytes: &[u8]) -> Result<Catalog, String> {
    let catalog: Catalog = serde_json::from_slice(bytes)
        .map_err(|e| format!("That isn't a syllabus file this app can read ({e})."))?;
    if catalog.format != FORMAT {
        return Err("That syllabus file is for a different version of Study Tracker.".into());
    }
    if catalog.boards.is_empty() && catalog.exams.is_empty() {
        return Err("That syllabus file has nothing in it.".into());
    }
    Ok(catalog)
}

fn built_in() -> Catalog {
    parse(BUILT_IN.as_bytes()).expect("the built-in syllabus file is checked by a test")
}

/// The newest lists on hand, and whether they came from a download.
pub fn load(folder: &Path) -> (Catalog, bool) {
    let built_in = built_in();
    let cached = fs::read(folder.join(CACHE_FILE))
        .ok()
        .and_then(|bytes| parse(&bytes).ok());
    match cached {
        // A newer app can carry newer lists than an old download.
        Some(c) if c.version >= built_in.version => (c, true),
        _ => (built_in, false),
    }
}

/// Keeps a downloaded file for next time.
pub fn keep(folder: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = folder.join("syllabus.json.tmp");
    fs::write(&temp, bytes)
        .and_then(|()| fs::rename(&temp, folder.join(CACHE_FILE)))
        .map_err(|e| format!("Downloaded, but couldn't keep a copy: {e}."))
}

/// Accepts a web address as people copy it, including a GitHub file page.
pub fn address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let local = ["http://127.0.0.1", "http://localhost"]
        .iter()
        .any(|p| text.starts_with(p));
    if !text.starts_with("https://") && !local {
        return Err("The address needs to start with https://".into());
    }
    if let Some(path) = text.strip_prefix("https://github.com/") {
        // user/repo/blob/branch/file is a web page; this is the file itself.
        let parts: Vec<&str> = path.splitn(4, '/').collect();
        if let [user, repo, "blob", rest] = parts[..] {
            return Ok(format!(
                "https://raw.githubusercontent.com/{user}/{repo}/{rest}"
            ));
        }
    }
    Ok(text.to_owned())
}

/// Fetches the file. This waits on the network, so run it off the UI thread.
pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let explain = |e: ureq::Error| match e {
        ureq::Error::StatusCode(404) => "No file was found at that address.".to_owned(),
        ureq::Error::StatusCode(code) => format!("The server answered with error {code}."),
        other => format!("Couldn't download: {other}."),
    };
    let mut response = agent.get(url).call().map_err(explain)?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(explain)
}

/// One subject to add, with its topics.
pub struct Wanted {
    pub subject: String,
    pub topics: Vec<String>,
}

/// What the user ticked on the setup screen.
#[derive(Default)]
pub struct Choice {
    pub board: Option<String>,
    pub classes: BTreeSet<&'static str>,
    pub stream: Option<String>,
    /// Subject keys.
    pub subjects: BTreeSet<String>,
    pub exams: BTreeSet<String>,
}

impl Catalog {
    pub fn board(&self, id: &str) -> Option<&Board> {
        self.boards.iter().find(|b| b.id == id)
    }

    pub fn wanted(&self, choice: &Choice) -> Vec<Wanted> {
        let mut wanted = Vec::new();
        if let Some(board) = choice.board.as_deref().and_then(|id| self.board(id)) {
            // With both years, say which is which.
            let both = choice.classes.len() > 1;
            for &class in &choice.classes {
                for entry in board.classes.get(class).into_iter().flatten() {
                    if choice.subjects.contains(&entry.key) {
                        let subject = if both {
                            format!("{} (Class {class})", entry.name)
                        } else {
                            entry.name.clone()
                        };
                        let topics = entry.topics_for(choice.stream.as_deref()).to_vec();
                        wanted.push(Wanted { subject, topics });
                    }
                }
            }
        }
        for exam in self.exams.iter().filter(|e| choice.exams.contains(&e.id)) {
            for s in &exam.subjects {
                wanted.push(Wanted {
                    subject: format!("{} ({})", s.name, exam.short),
                    topics: s.topics.clone(),
                });
            }
        }
        wanted
    }
}

fn find_subject(data: &Data, name: &str) -> Option<Id> {
    let lower = name.to_lowercase();
    data.subjects
        .iter()
        .find(|s| s.name.to_lowercase() == lower)
        .map(|s| s.id)
}

/// Adds subjects and topics, leaving anything already there as it is.
/// Returns how many of each were new.
pub fn add(data: &mut Data, wanted: &[Wanted], today: Date) -> (usize, usize) {
    let (mut subjects, mut topics) = (0, 0);
    for w in wanted {
        let id = match find_subject(data, &w.subject) {
            Some(id) => id,
            None => match data.add_subject(&w.subject) {
                Ok(id) => {
                    subjects += 1;
                    id
                }
                // Only an unusable name from a downloaded file gets here.
                Err(_) => continue,
            },
        };
        for topic in &w.topics {
            // Fails for a topic already there, which is what we want.
            if data.add_topic(id, topic, today).is_ok() {
                topics += 1;
            }
        }
    }
    (subjects, topics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn choice(board: &str, classes: &[&'static str], keys: &[&str]) -> Choice {
        Choice {
            board: Some(board.to_owned()),
            classes: classes.iter().copied().collect(),
            subjects: keys.iter().map(|&k| k.to_owned()).collect(),
            ..Choice::default()
        }
    }

    #[test]
    fn built_in_lists_are_usable_as_they_are() {
        let catalog = built_in();
        let ids: Vec<&str> = catalog.boards.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["cbse", "isc", "maharashtra"]);

        let mut lists: Vec<(String, &[String])> = Vec::new();
        for board in &catalog.boards {
            for class in ["11", "12"] {
                let entries = &board.classes[class];
                for stream in &catalog.streams {
                    for key in &stream.subjects {
                        assert!(entries.iter().any(|e| &e.key == key), "{key}");
                    }
                }
                for e in entries {
                    lists.push((format!("{} {class} {}", board.id, e.name), &e.topics));
                }
            }
        }
        for exam in &catalog.exams {
            for s in &exam.subjects {
                assert!(!s.topics.is_empty());
                lists.push((format!("{} {}", exam.id, s.name), &s.topics));
            }
        }
        // Every name must survive the app's own rules, or it would be dropped.
        for (label, topics) in lists {
            let mut data = Data::default();
            let wanted = [Wanted {
                subject: "S".to_owned(),
                topics: topics.to_vec(),
            }];
            let (_, added) = add(&mut data, &wanted, date(2026, 12, 28));
            assert_eq!(added, topics.len(), "{label}");
        }
    }

    #[test]
    fn a_stream_choice_becomes_subjects_and_topics() {
        let catalog = built_in();
        let one = catalog.wanted(&choice("cbse", &["12"], &["physics", "chemistry"]));
        let names: Vec<&str> = one.iter().map(|w| w.subject.as_str()).collect();
        assert_eq!(names, ["Physics", "Chemistry"]);
        assert_eq!(one[0].topics.len(), 14);

        let both = catalog.wanted(&choice("cbse", &["11", "12"], &["physics"]));
        let names: Vec<&str> = both.iter().map(|w| w.subject.as_str()).collect();
        assert_eq!(names, ["Physics (Class 11)", "Physics (Class 12)"]);
    }

    #[test]
    fn adding_twice_adds_nothing_new() {
        let catalog = built_in();
        let wanted = catalog.wanted(&choice("cbse", &["11"], &["maths"]));
        let mut data = Data::default();
        data.add_subject("mathematics").unwrap();
        let (subjects, topics) = add(&mut data, &wanted, date(2026, 12, 28));
        assert_eq!((subjects, topics), (0, wanted[0].topics.len()));
        assert_eq!(add(&mut data, &wanted, date(2026, 12, 28)), (0, 0));
        assert_eq!(data.subjects.len(), 1);
    }

    #[test]
    fn github_page_links_become_file_links() {
        let raw = "https://raw.githubusercontent.com/asha/lists/main/syllabus.json";
        assert_eq!(
            address(" https://github.com/asha/lists/blob/main/syllabus.json ").unwrap(),
            raw
        );
        assert_eq!(address(raw).unwrap(), raw);
        assert!(address("http://example.com/syllabus.json").is_err());
        assert!(address("syllabus.json").is_err());
    }

    #[test]
    fn an_old_or_broken_download_does_not_replace_the_built_in_lists() {
        let folder = std::env::temp_dir().join(format!("catalog-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let current = built_in().version;
        assert!(!load(&folder).1);

        keep(&folder, b"<html>not a list</html>").unwrap();
        assert!(!load(&folder).1);

        let older = BUILT_IN.replacen(
            &format!("\"version\": {current}"),
            "\"version\": 0",
            1,
        );
        keep(&folder, older.as_bytes()).unwrap();
        assert!(!load(&folder).1);

        keep(&folder, BUILT_IN.as_bytes()).unwrap();
        assert!(load(&folder).1);
        fs::remove_dir_all(&folder).unwrap();
    }
}
