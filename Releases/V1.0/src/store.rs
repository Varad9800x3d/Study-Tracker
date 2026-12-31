//! Loading and saving. A save never leaves a half-written file behind, and the
//! previous version is always kept as a backup.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::model::{Data, FORMAT_VERSION};

const DATA_FILE: &str = "data.json";
const BACKUP_FILE: &str = "data.backup.json";
/// A folder with this name next to the program makes it portable (USB stick).
const PORTABLE_DIR: &str = "StudyTrackerData";

pub struct Store {
    dir: PathBuf,
    /// Held open so a second copy of the app can't overwrite this one's data.
    _lock: File,
}

pub fn data_dir() -> PathBuf {
    if let Some(portable) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join(PORTABLE_DIR)))
        .filter(|p| p.is_dir())
    {
        return portable;
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("StudyTracker");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/study-tracker");
    }
    PathBuf::from(PORTABLE_DIR)
}

enum ReadError {
    Unreadable(std::io::Error),
    Damaged,
}

fn read(path: &Path) -> Result<Option<Data>, ReadError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ReadError::Unreadable(e)),
    };
    // Notepad may add a byte-order mark if the file was edited by hand.
    let json = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(json)
        .map(Some)
        .map_err(|_| ReadError::Damaged)
}

fn set_aside(path: &Path) -> Result<PathBuf, String> {
    let stamp = jiff::Zoned::now().strftime("%Y%m%d-%H%M%S").to_string();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("data");
    let target = path.with_file_name(format!("{stem}.damaged-{stamp}.json"));
    fs::rename(path, &target)
        .map_err(|e| format!("Couldn't set aside the damaged file {}: {e}", path.display()))?;
    Ok(target)
}

impl Store {
    /// Returns the store, the saved data and, if something needed repair, a warning.
    pub fn open(dir: PathBuf) -> Result<(Store, Data, Option<String>), String> {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Couldn't create the data folder {}: {e}", dir.display()))?;
        let lock = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(dir.join("lock"))
            .map_err(|e| format!("Couldn't use the data folder {}: {e}", dir.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err("Study Tracker is already open.".into()),
            // Some network drives don't support locks. Carry on without one.
            Err(TryLockError::Error(_)) => {}
        }

        let main = dir.join(DATA_FILE);
        let backup = dir.join(BACKUP_FILE);
        let mut warning = None;
        let unreadable = |p: &Path, e: std::io::Error| {
            format!("Couldn't read {}: {e}\nNothing was changed.", p.display())
        };

        let data = match read(&main) {
            Ok(Some(data)) => data,
            Ok(None) => match read(&backup) {
                Ok(Some(data)) => {
                    warning = Some("The data file was missing, so the backup was loaded.".into());
                    data
                }
                Ok(None) => Data::default(),
                Err(ReadError::Unreadable(e)) => return Err(unreadable(&backup, e)),
                Err(ReadError::Damaged) => {
                    let kept = set_aside(&backup)?;
                    warning = Some(format!(
                        "The backup was damaged. It was kept as {}.",
                        kept.display()
                    ));
                    Data::default()
                }
            },
            Err(ReadError::Unreadable(e)) => return Err(unreadable(&main, e)),
            Err(ReadError::Damaged) => {
                let kept = set_aside(&main)?;
                match read(&backup) {
                    Ok(Some(data)) => {
                        warning = Some(format!(
                            "The data file was damaged, so the backup was loaded. \
                             The damaged file is at {}.",
                            kept.display()
                        ));
                        data
                    }
                    other => {
                        if matches!(other, Err(ReadError::Damaged)) {
                            set_aside(&backup)?;
                        }
                        warning = Some(format!(
                            "The data file was damaged and there was no usable backup. \
                             It was kept at {}.",
                            kept.display()
                        ));
                        Data::default()
                    }
                }
            }
        };

        if data.version > FORMAT_VERSION {
            return Err("Your data was saved by a newer Study Tracker. Use that version.".into());
        }
        let mut data = data;
        data.repair_ids();
        Ok((Store { dir, _lock: lock }, data, warning))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn save(&self, data: &Data) -> Result<(), String> {
        self.write(data)
            .map_err(|e| format!("Couldn't save: {e}. Your latest change is not on disk yet."))
    }

    fn write(&self, data: &Data) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(data).map_err(std::io::Error::other)?;
        let main = self.dir.join(DATA_FILE);
        let temp = self.dir.join("data.json.tmp");
        let mut file = File::create(&temp)?;
        file.write_all(&json)?;
        file.sync_all()?;
        drop(file);
        if main.exists() {
            fs::copy(&main, self.dir.join(BACKUP_FILE))?;
        }
        fs::rename(&temp, &main)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("study-tracker-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn saves_and_reloads() {
        let dir = folder("reload");
        let (store, mut data, warning) = Store::open(dir.clone()).unwrap();
        assert!(warning.is_none());
        data.add_subject("Chemistry").unwrap();
        data.daily_target_minutes = 195;
        store.save(&data).unwrap();
        drop(store);

        let (_store, loaded, warning) = Store::open(dir.clone()).unwrap();
        assert!(warning.is_none());
        assert_eq!(loaded.subjects[0].name, "Chemistry");
        assert_eq!(loaded.daily_target_minutes, 195);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn second_copy_is_refused() {
        let dir = folder("lock");
        let first = Store::open(dir.clone()).unwrap();
        assert!(Store::open(dir.clone()).is_err());
        drop(first);
        assert!(Store::open(dir.clone()).is_ok());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn damaged_file_falls_back_to_backup() {
        let dir = folder("damaged");
        let (store, mut data, _) = Store::open(dir.clone()).unwrap();
        data.add_subject("Biology").unwrap();
        store.save(&data).unwrap();
        data.add_subject("History").unwrap();
        store.save(&data).unwrap();
        drop(store);
        fs::write(dir.join(DATA_FILE), b"{ not json").unwrap();

        let (_store, loaded, warning) = Store::open(dir.clone()).unwrap();
        assert!(warning.is_some());
        assert_eq!(loaded.subjects.len(), 1);
        let kept = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|f| f.file_name().to_string_lossy().contains("damaged"));
        assert!(kept, "the damaged file must not be thrown away");
        let _ = fs::remove_dir_all(dir);
    }
}
