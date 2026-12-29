//! Read-only disk usage scanner. It never writes to, or follows links out of, the disks it reads.

mod classify;
mod extents;
mod volumes;
mod walk;

pub use classify::Category;
pub use volumes::{Volume, discover};
pub use walk::Progress;

use classify::Rules;
use serde::Serialize;
use std::{io, path::PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub folder: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryUsage {
    pub id: Category,
    pub size: u64,
    pub items: Vec<Item>,
}

/// Folders the scan was not allowed to open.
#[derive(Debug, Clone, Serialize)]
pub struct Unreadable {
    pub count: u64,
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub volume: Volume,
    /// Adds up to `volume.used`.
    pub categories: Vec<CategoryUsage>,
    /// Space the files claim, as `du` counts it.
    pub allocated: u64,
    /// Space they really take on disk. Differs from `allocated` only on Btrfs.
    pub scanned: u64,
    /// `used - scanned`: snapshots, file system data and unreadable folders. It is added to
    /// the System category. If it is negative, the categories are scaled down to fit.
    pub difference: i64,
    pub files: u64,
    pub unreadable: Unreadable,
}

/// Scan one volume. Returns `Interrupted` if `progress` was cancelled.
pub fn scan(volume: &Volume, progress: &Progress) -> io::Result<Report> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let rules = Rules::for_volume(volume, home.as_deref());
    walk::scan(volume, &rules, progress)
}
