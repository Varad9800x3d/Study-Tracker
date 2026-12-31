# Study Tracker

Track exams and tests, subjects and topics, daily practice, and a daily study target.

## Running it

- `StudyTracker.exe` is for 64-bit Windows, which is nearly every PC.
- `StudyTracker-32bit.exe` is for old 32-bit PCs.

There is nothing to install. Built for Windows 7 and later.

The app is not code-signed, so Windows may say "Windows protected your PC" the first
time. Choose **More info**, then **Run anyway**.

## Getting started

The app opens with a short animation. Click or press any key to skip it.

The first time you open the app, a setup window asks what you are studying:

- **Board**: CBSE, ISC (CISCE), Maharashtra State Board, or not in school.
- **Class** 11, 12 or both, then a **stream**: PCM, PCB, PCMB, Commerce / Economics,
  Commerce with Maths or Humanities. The stream ticks subjects; change any of them.
- **Competitive exams**: JEE Main, JEE Advanced, NEET UG, UPSC Civil Services.

Press **Add subjects**, or **Skip for now** to start with Science, English and Maths.
To add more later, press **Add from a syllabus** on the Subjects tab.

Then:

1. **Exams and tests**: schedule one, tick its subjects, then tick the topics that are on
   it. Nothing is ticked for you; **Tick all** does a whole subject at once.
2. **Today**: log each session under Concepts, Formulas, Questions or Revision.
3. **Topic progress**: see sessions and time per topic. Topics not studied for 7 days
   (you can change this) are marked in red.

Set the daily target beside the progress bar or under the ring. Click a number to type it.

## Streak

The flame beside your time counts the days in a row you have studied. It is grey until
today counts; yesterday's run stays alive until the day ends. Any study counts, unless
you tick **Streak needs the full daily target** in Settings. That rule then applies to
past days too, using your current target.

## Calendar and graphs

**Month** shows each day's study time, a bar for how close it came to your target, and
your exams and tests. Click a day to see its sessions or to schedule something on it.

**Compare study time** shows the last 7 days, the last 30 days, the last 12 weeks, any
two weeks against each other, or each subject's last 30 days. Point at a graph for the
details, or tick **Show numbers** for a table.

Choose the **Graph type** above it. A type that doesn't suit a view is greyed out, and
bars are drawn there instead.

- **Bars**: every view. Days and weeks are split into the four types of study.
- **Line**: days, weeks, or two weeks against each other.
- **Area**: days or weeks.
- **Candles**: 12 weeks, one candle each. The box runs from Monday's study time to
  Sunday's (today's, this week): hollow and green if it ended higher, solid and red if
  lower. The thin line reaches from your lightest day to your best.
- **Pie**: the share of each type of study, or of each subject.

The small **Last 7 days** graph on the Today screen follows the same choice.

## Importing exams

Press **Import .ics** on the Calendar or Exams tab, or drag a calendar file onto the
window. Untick anything you don't want, then press **Add**. Entries you already have are
marked, and past ones start unticked. A subject named in the title, such as "Maths unit
test", is linked with no topics ticked; use **Edit** to tick them or to link others.

A repeating entry is added once, on its first date. Importing doesn't update or delete
exams later: if a date changes, edit it in the app or import again and delete the old one.

## Keeping it in the system tray

Tick **Closing keeps it in the system tray** in Settings. The close button then hides the
window. Click the icon beside the clock to open it, or right-click it and choose **Quit**.
Windows may tuck the icon behind the small arrow there. Starting the app again also
brings the window back, and only one copy runs at a time.

Point at the icon to see today's study: the total against your target, the time for each
subject and what the timer is doing. If there are too many subjects to fit, the rest are
counted.

## How accurate the topic lists are

Treat them as a starting point and check them against your school's or exam's own
syllabus. You can rename, add or delete any topic.

- CBSE: from the official 2026-27 syllabus files. Project work and chapters that are not
  examined are left out.
- ISC: from other websites, not from CISCE itself. Class 11 Geography and Sociology have
  a chapter missing.
- Maharashtra: Physics, Chemistry, Mathematics, Biology, Accountancy and Economics for
  both classes, plus class 11 English and Business Studies and class 12 History. The
  rest show "no topic list yet". Physics, Chemistry, Mathematics and English come from
  other websites.
- JEE Main is the 2027 syllabus. JEE Advanced, NEET and UPSC are the 2026 ones.

## Online lists

The lists are built into the app, so it works without internet. To change them later
without a new app, put `syllabus.json` online (for example in a public GitHub
repository), open the setup window, open **Online lists**, paste the address and press
**Get latest**. The app remembers the address and checks it each time the setup window
opens. A downloaded file is used only if its `"version"` number is at least as high as
the built-in one, so raise the number when you edit it.

The app uses the internet for this download only. It sends none of your study data.

## Layouts, themes and sound

Press the gear button (Settings) to choose a layout and a theme.

- **Top tabs**: the progress bar, then the tabs, then the screen.
- **Sidebar**: tabs and timer down the left.
- **Bottom bar**: tabs along the bottom with a round timer button in the middle. Press
  it to start, pause or resume; press **Stop** beside it to save.
- **Progress ring**: your day as a ring on the right, with the timer under it.

Themes are Daylight, Sepia, Blossom, Dark, Midnight and Forest. **Sounds** turns the
chimes and the fanfare on and off.

## Reaching your target

The bar (or ring) fills smoothly when you log study, with the minutes added floating
above it. When a session takes you to your daily target you get confetti, a banner and
a short fanfare, once a day. Lowering the target doesn't set it off.
**Preview the celebration** in Settings shows it at any time.

## The timer

Press **Start timer**, or the round button in the Bottom bar layout; it is there on
every screen. Use **Pause** and **Resume** for breaks. Press **Stop**, then choose the subject, topic and
type, and press **Log session**. You can change the minutes
before saving.

Starting the timer opens its own page, with the time in the middle and a ring showing
today's progress. **Back to app** (or Esc) returns you to the other screens while the
timer carries on. The four-corners button beside the running time opens the page again.

A rising chime plays when the clock starts or resumes, and a falling one when you pause
or stop.

The timer keeps counting if you close the app or the PC goes to sleep, so pause it when
you stop studying. It counts at most 16 hours. If you close the save box without saving,
the time is kept: press **Save it**. The session is dated the day you started the timer.

## Your data

Your study data stays on your PC, in `%APPDATA%\StudyTracker\data.json`. The version before
your last change is kept beside it as `data.backup.json`. To back up or move to another
PC, copy `data.json` while the app is closed.

To carry it on a USB stick, create a folder called `StudyTrackerData` next to the `.exe`.
The app then saves there instead.

## Building from source

Install Rust 1.92 or newer from https://rustup.rs, then run:

    cargo test
    cargo build --release

The program appears in `target\release\StudyTracker.exe`. A build made this way needs
Windows 10 or later. The ready-made programs also run on Windows 7 and 8 because they
were built for Rust's `x86_64-win7-windows-gnu` and `i686-win7-windows-gnu` targets,
with the standard library compiled from source (`-Z build-std`).
