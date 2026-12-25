//! Atomic JSON state persistence.

use crate::model::State;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Persistent state store rooted at a directory (default /var/lib/elogind).
pub struct StateStore {
    dir: PathBuf,
}

impl StateStore {
    /// New store at `dir`.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Path of the state file.
    pub fn path(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    /// Load state; returns default if missing.
    pub fn load(&self) -> io::Result<State> {
        let p = self.path();
        match fs::read(&p) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e),
        }
    }

    /// Atomically persist state (tmp + rename).
    pub fn save(&self, state: &State) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let p = self.path();
        let tmp = self.dir.join(".state.json.tmp");
        let data = serde_json::to_vec_pretty(state)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &p)?;
        Ok(())
    }
}

/// Exists for tests.
pub fn default_dir() -> PathBuf {
    Path::new("/var/lib/elogind").to_path_buf()
}
