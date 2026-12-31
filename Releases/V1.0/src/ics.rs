//! Reading exams out of iCalendar (.ics) files, as exported by Google
//! Calendar, Outlook and school portals.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

use crate::model::ExamKind;

/// Nobody's exam timetable is bigger than this.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_NAME_CHARS: usize = 80;
const MAX_NOTE_CHARS: usize = 400;

/// One dated entry in a calendar file.
#[derive(Debug, Default, PartialEq)]
pub struct Event {
    pub name: String,
    pub date: Date,
    /// When it starts, for entries that aren't all day.
    pub time: Option<Time>,
    pub location: String,
    pub description: String,
    /// Only the first occurrence of a repeating entry is read.
    pub repeats: bool,
}

impl Event {
    /// What goes in the exam's notes box.
    pub fn notes(&self) -> String {
        let mut lines = Vec::new();
        if let Some(time) = self.time {
            lines.push(format!("Starts at {}", time.strftime("%H:%M")));
        }
        if !self.location.is_empty() {
            lines.push(self.location.clone());
        }
        if !self.description.is_empty() {
            lines.push(self.description.chars().take(MAX_NOTE_CHARS).collect());
        }
        lines.join("\n")
    }
}

fn words(title: &str) -> Vec<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Used to pick the entries worth ticking in a calendar full of other things.
pub fn looks_like_exam(title: &str) -> bool {
    const WORDS: [&str; 12] = [
        "test", "tests", "quiz", "midterm", "midterms", "final", "finals", "viva", "practical",
        "practicals", "assessment", "olympiad",
    ];
    let lower = title.to_lowercase();
    lower.contains("mid-term")
        || lower.contains("mid term")
        || words(title)
            .iter()
            .any(|w| w.starts_with("exam") || WORDS.contains(&w.as_str()))
}

pub fn kind_of(title: &str) -> ExamKind {
    let words = words(title);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if words.iter().any(|w| w.starts_with("exam")) || has(&["final", "finals", "midterm"]) {
        ExamKind::Exam
    } else if has(&["test", "tests", "quiz", "unit"]) {
        ExamKind::Test
    } else {
        ExamKind::Exam
    }
}

/// Long lines are split, sometimes in the middle of a character, and each
/// continuation starts with a space.
fn unfold(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut joined: Vec<u8> = Vec::with_capacity(bytes.len());
    for (i, line) in bytes.split(|&b| b == b'\n').enumerate() {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        match line.first() {
            Some(b' ' | b'\t') => joined.extend_from_slice(&line[1..]),
            _ => {
                if i > 0 {
                    joined.push(b'\n');
                }
                joined.extend_from_slice(line);
            }
        }
    }
    String::from_utf8_lossy(&joined).into_owned()
}

/// Splits `NAME;PARAM=x:value` at the first colon that isn't inside quotes.
fn split_line(line: &str) -> Option<(&str, &str, &str)> {
    let mut quoted = false;
    let mut params_from = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted && params_from.is_none() => params_from = Some(i),
            ':' if !quoted => {
                let name_end = params_from.unwrap_or(i);
                return Some((&line[..name_end], &line[name_end..i], &line[i + 1..]));
            }
            _ => {}
        }
    }
    None
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out.trim().to_owned()
}

/// `20270115` or `20270115T093000`, the latter in this computer's time,
/// in a named zone, or in UTC when it ends in Z.
fn start(value: &str, params: &str, local: &TimeZone) -> Option<(Date, Option<Time>)> {
    let value = value.trim();
    let number = |from: usize, to: usize| value.get(from..to)?.parse::<i16>().ok();
    let date = Date::new(number(0, 4)?, number(4, 6)? as i8, number(6, 8)? as i8).ok()?;
    if value.get(8..9) != Some("T") {
        return Some((date, None));
    }
    let time = Time::new(number(9, 11)? as i8, number(11, 13)? as i8, 0, 0).ok()?;
    let zone = if value.ends_with('Z') {
        Some(TimeZone::UTC)
    } else {
        // Outlook's own zone names aren't recognised; those times are kept.
        params
            .split(';')
            .find_map(|p| p.strip_prefix("TZID="))
            .and_then(|id| TimeZone::get(id.trim_matches('"')).ok())
    };
    let Some(zone) = zone else {
        return Some((date, Some(time)));
    };
    let here = zone
        .to_zoned(date.to_datetime(time))
        .ok()?
        .with_time_zone(local.clone());
    Some((here.date(), Some(here.time())))
}

/// Every entry with a start date, earliest first.
pub fn parse(bytes: &[u8], local: &TimeZone) -> Result<Vec<Event>, String> {
    let text = unfold(bytes);
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("That isn't a calendar (.ics) file.".into());
    }
    let mut events = Vec::new();
    // Alarms and time zone rules nest inside the parts we care about.
    let mut inside: Vec<&str> = Vec::new();
    let mut event = Event::default();
    let (mut dated, mut skip) = (false, false);
    for line in text.lines() {
        let Some((name, params, value)) = split_line(line) else {
            continue;
        };
        let name = name.to_ascii_uppercase();
        match name.as_str() {
            "BEGIN" => {
                inside.push(value.trim());
                if value.trim() == "VEVENT" {
                    event = Event::default();
                    (dated, skip) = (false, false);
                }
            }
            "END" => {
                inside.pop();
                if value.trim() == "VEVENT" && dated && !skip {
                    if event.name.is_empty() {
                        event.name = "Untitled".into();
                    }
                    events.push(std::mem::take(&mut event));
                }
            }
            _ if inside.last() != Some(&"VEVENT") => {}
            "SUMMARY" => {
                let one_line = unescape(value).replace('\n', " ");
                event.name = one_line.chars().take(MAX_NAME_CHARS).collect();
            }
            "DESCRIPTION" => event.description = unescape(value),
            "LOCATION" => event.location = unescape(value),
            "DTSTART" => {
                if let Some((date, time)) = start(value, params, local) {
                    (event.date, event.time) = (date, time);
                    dated = true;
                }
            }
            "RRULE" => event.repeats = true,
            // A changed copy of one date in a repeating entry.
            "RECURRENCE-ID" => skip = true,
            "STATUS" if value.trim().eq_ignore_ascii_case("CANCELLED") => skip = true,
            _ => {}
        }
    }
    events.sort_by(|a, b| (a.date, a.time, &a.name).cmp(&(b.date, b.time, &b.name)));
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, time};
    use jiff::tz::Offset;

    fn india() -> TimeZone {
        TimeZone::fixed(Offset::from_seconds(19800).unwrap())
    }

    const SAMPLE: &str = "BEGIN:VCALENDAR\r
VERSION:2.0\r
BEGIN:VTIMEZONE\r
TZID:Asia/Kolkata\r
BEGIN:STANDARD\r
DTSTART:19700101T000000\r
END:STANDARD\r
END:VTIMEZONE\r
BEGIN:VEVENT\r
SUMMARY:Physics unit\r
  test\r
DTSTART;VALUE=DATE:20270120\r
DESCRIPTION:Chapters 1\\, 2\\nBring a calculator\r
BEGIN:VALARM\r
DESCRIPTION:Reminder\r
END:VALARM\r
END:VEVENT\r
BEGIN:VEVENT\r
SUMMARY:Maths final exam\r
LOCATION:Hall B\r
DTSTART:20270114T200000Z\r
END:VEVENT\r
BEGIN:VEVENT\r
SUMMARY:Chemistry practical\r
DTSTART;TZID=\"Asia/Kolkata\":20270118T093000\r
RRULE:FREQ=WEEKLY\r
END:VEVENT\r
BEGIN:VEVENT\r
SUMMARY:Called off\r
STATUS:CANCELLED\r
DTSTART;VALUE=DATE:20270101\r
END:VEVENT\r
BEGIN:VEVENT\r
SUMMARY:No date\r
END:VEVENT\r
END:VCALENDAR\r
";

    #[test]
    fn reads_the_events_in_date_order() {
        let events = parse(SAMPLE.as_bytes(), &india()).unwrap();
        let summary: Vec<_> = events
            .iter()
            .map(|e| (e.name.as_str(), e.date, e.time, e.repeats))
            .collect();
        assert_eq!(
            summary,
            [
                // 8 pm UTC is already the next morning in India.
                ("Maths final exam", date(2027, 1, 15), Some(time(1, 30, 0, 0)), false),
                ("Chemistry practical", date(2027, 1, 18), Some(time(9, 30, 0, 0)), true),
                ("Physics unit test", date(2027, 1, 20), None, false),
            ]
        );
        assert_eq!(events[0].notes(), "Starts at 01:30\nHall B");
        assert_eq!(events[2].notes(), "Chapters 1, 2\nBring a calculator");
    }

    #[test]
    fn joins_a_character_split_across_lines() {
        let mut file = b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Caf\xC3\n \xA9 quiz\n".to_vec();
        file.extend_from_slice(b"DTSTART:20270101T100000\nEND:VEVENT\nEND:VCALENDAR\n");
        assert_eq!(parse(&file, &india()).unwrap()[0].name, "Café quiz");
    }

    #[test]
    fn refuses_other_files() {
        assert!(parse(b"name,date\nMaths,2027-01-01", &india()).is_err());
    }

    #[test]
    fn tells_exams_from_other_entries() {
        for title in ["Mid-term", "Unit Test 2", "Final examinations", "Physics viva"] {
            assert!(looks_like_exam(title), "{title}");
        }
        for title in ["Dentist", "Start of term", "Unity day"] {
            assert!(!looks_like_exam(title), "{title}");
        }
        assert_eq!(kind_of("Unit test 2"), ExamKind::Test);
        assert_eq!(kind_of("Unit 3 final exam"), ExamKind::Exam);
    }
}
