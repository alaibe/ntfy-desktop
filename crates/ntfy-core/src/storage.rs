use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::de::DeserializeOwned;

use crate::config::Config;
use crate::history::History;

/// JSON files in the app's data folder.
#[derive(Clone, Debug)]
pub struct Storage {
    dir: PathBuf,
}

impl Storage {
    pub fn new(dir: impl Into<PathBuf>) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn load_config(&self) -> Config {
        self.load("config.json").unwrap_or_default()
    }

    pub fn save_config(&self, config: &Config) -> io::Result<()> {
        // Indented, for people who edit it.
        self.save("config.json", &serde_json::to_vec_pretty(config)?)
    }

    pub fn load_history(&self) -> History {
        self.load("history.json").unwrap_or_default()
    }

    pub fn save_history(&self, history: &History) -> io::Result<()> {
        self.save("history.json", &serde_json::to_vec(history)?)
    }

    fn load<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let path = self.dir.join(name);
        let bytes = fs::read(&path).ok()?;
        match serde_json::from_slice(&bytes) {
            Ok(value) => Some(value),
            Err(err) => {
                // Set the file aside: the next save would otherwise overwrite what the user could still repair.
                eprintln!(
                    "ntfy-desktop: {} is unreadable ({err}); kept as {name}.bad",
                    path.display()
                );
                let _ = fs::rename(&path, self.dir.join(format!("{name}.bad")));
                None
            }
        }
    }

    /// Writes beside the file, then renames over it, so a crash can't leave half a file.
    fn save(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let temp = self.dir.join(format!("{name}.tmp"));
        write_private(&temp, bytes)?;
        fs::rename(temp, self.dir.join(name))
    }
}

#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_sets_a_broken_file_aside() {
        let dir = std::env::temp_dir().join(format!("ntfy-core-{}", uuid::Uuid::new_v4()));
        let storage = Storage::new(&dir).unwrap();
        let mut config = storage.load_config();
        config.subscribe("ntfy.sh", "news", 1).unwrap();
        storage.save_config(&config).unwrap();
        assert_eq!(storage.load_config(), config);
        fs::write(dir.join("config.json"), "{oops").unwrap();
        assert!(storage.load_config().topics.is_empty());
        assert_eq!(fs::read(dir.join("config.json.bad")).unwrap(), b"{oops");
        fs::remove_dir_all(dir).unwrap();
    }
}
