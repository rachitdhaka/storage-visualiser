//! Finished scans, kept so the window has something to show at once next time.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use storage_scanner::Report;
use tauri::{AppHandle, Manager};

#[derive(Clone, Serialize, Deserialize)]
pub struct Saved {
    report: Value,
    /// Milliseconds since 1970.
    scanned_at: u64,
}

impl Saved {
    pub fn now(report: &Report) -> serde_json::Result<Self> {
        let scanned_at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Ok(Saved { report: serde_json::to_value(report)?, scanned_at })
    }
}

/// Two drives can finish at the same moment.
static WRITING: Mutex<()> = Mutex::new(());

fn path(app: &AppHandle) -> io::Result<PathBuf> {
    // The number changes when the saved format does, so an old file is ignored.
    Ok(app.path().app_cache_dir().map_err(io::Error::other)?.join("scans-1.json"))
}

pub fn load(app: &AppHandle) -> HashMap<String, Saved> {
    path(app).and_then(fs::read).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn store(app: &AppHandle, id: &str, saved: &Saved) -> io::Result<()> {
    let _guard = WRITING.lock().unwrap();
    let path = path(app)?;
    fs::create_dir_all(path.parent().expect("file is in a folder"))?;
    let mut all = load(app);
    all.insert(id.to_string(), saved.clone());
    // It lists file names, so only this user may read it. Renaming keeps the old file whole
    // if the app is closed partway through.
    let partial = path.with_extension("partial");
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&partial)?;
    file.write_all(&serde_json::to_vec(&all)?)?;
    fs::rename(partial, path)
}
