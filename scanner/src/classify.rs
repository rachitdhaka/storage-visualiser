//! Decides which category a file belongs to, mostly from the folder it is in.

use crate::Volume;
use serde::Serialize;
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Applications,
    Caches,
    Developer,
    Docker,
    Documents,
    Downloads,
    Games,
    Music,
    Photos,
    Trash,
    Videos,
    Vms,
    Other,
    Omarchy,
    System,
}

impl Category {
    pub const ALL: [Category; 15] = {
        use Category::*;
        [
            Applications, Caches, Developer, Docker, Documents, Downloads, Games, Music, Photos, Trash, Videos, Vms,
            Other, Omarchy, System,
        ]
    };
}

/// How a known folder is shown in a category's details.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// The folder is one item.
    Whole(Category),
    /// Each thing directly inside the folder is its own item.
    Each(Category),
}

pub struct Rules {
    exact: HashMap<PathBuf, Rule>,
    /// Folders whose children are "top level": the home folder and the volume's roots.
    tops: Vec<PathBuf>,
    home: Option<PathBuf>,
    /// Names such as "Photos" only mean something near the top of a data drive.
    named_folders: bool,
    /// Hash of each file path owned by a package that has a launcher entry -> index in `packages`.
    package_files: HashMap<u64, u32>,
    pub packages: Vec<String>,
}

impl Rules {
    pub fn for_volume(volume: &Volume, home: Option<&Path>) -> Self {
        let system = volume.roots.iter().any(|r| r == Path::new("/"));
        let mut rules = Self::new(&volume.roots, home, system);
        if system {
            rules.load_packages(Path::new("/var/lib/pacman/local"));
        }
        rules
    }

    pub(crate) fn new(roots: &[PathBuf], home: Option<&Path>, system: bool) -> Self {
        use Category::*;
        use Rule::*;
        let mut exact = HashMap::new();

        if system {
            for (path, rule) in [
                ("/usr", Each(Omarchy)), ("/usr/lib", Each(Omarchy)), ("/usr/share", Each(Omarchy)),
                ("/usr/local", Each(Applications)), ("/etc", Whole(Omarchy)), ("/opt", Each(Applications)),
                ("/var", Each(System)), ("/var/lib", Each(System)), ("/var/cache", Each(Caches)),
                ("/var/cache/pacman", Each(Caches)), ("/var/tmp", Whole(Caches)),
                ("/var/lib/pacman", Whole(Omarchy)), ("/var/lib/flatpak", Each(Applications)),
                ("/var/lib/docker", Each(Docker)), ("/var/lib/containerd", Whole(Docker)),
                ("/var/lib/libvirt/images", Each(Vms)), ("/root", Whole(System)), ("/swap", Whole(System)),
            ] {
                exact.insert(PathBuf::from(path), rule);
            }
        }

        if let Some(home) = home {
            for (path, rule) in [
                ("Documents", Each(Documents)), ("Downloads", Each(Downloads)), ("Music", Each(Music)),
                ("Pictures", Each(Photos)), ("Wallpapers", Whole(Photos)), ("Videos", Each(Videos)),
                ("Projects", Each(Developer)), ("Games", Each(Games)), ("Applications", Each(Applications)),
                (".cache", Each(Caches)), (".npm/_cacache", Whole(Caches)),
                (".config", Each(Applications)), (".local", Each(Applications)), (".local/share", Each(Applications)),
                (".local/state", Each(Applications)), (".var/app", Each(Applications)),
                (".local/share/Trash", Whole(Trash)), (".local/share/Trash/files", Each(Trash)),
                (".local/share/omarchy", Whole(Omarchy)),
                (".local/share/docker", Each(Docker)), (".local/share/containers", Each(Docker)),
                (".local/share/Steam", Whole(Games)), (".local/share/Steam/steamapps/common", Each(Games)),
                (".local/share/lutris", Whole(Games)), (".local/share/libvirt/images", Each(Vms)),
                (".local/share/mise", Each(Developer)), (".local/share/pnpm", Whole(Developer)),
                (".local/share/uv", Whole(Developer)), (".local/lib", Each(Developer)),
                (".windows", Whole(Vms)),
            ] {
                exact.insert(home.join(path), rule);
            }
            for path in [
                ".android", "Android", ".bun", ".cargo", ".conda", ".dart", ".dartServer", ".deno", ".dotnet",
                ".flutter", ".gradle", ".m2", ".npm", ".nvm", ".platformio", ".pub-cache", ".pyenv", ".rbenv",
                ".rustup", ".vscode", ".vscode-shared", "go", "miniconda3",
            ] {
                exact.insert(home.join(path), Whole(Developer));
            }
        }

        let tops = roots.iter().cloned().chain(home.map(Path::to_path_buf)).collect();
        Rules {
            exact,
            tops,
            home: home.map(Path::to_path_buf),
            named_folders: !system,
            package_files: HashMap::new(),
            packages: Vec::new(),
        }
    }

    /// Pacman lists every file of every package. A package with a launcher entry is an
    /// application; the rest of /usr is the operating system.
    fn load_packages(&mut self, database: &Path) {
        for entry in fs::read_dir(database).into_iter().flatten().flatten() {
            let Ok(list) = fs::read_to_string(entry.path().join("files")) else { continue };
            let launcher = |l: &str| l.starts_with("usr/share/applications/") && l.ends_with(".desktop");
            if !list.lines().any(launcher) {
                continue;
            }
            let folder = entry.file_name().to_string_lossy().into_owned();
            // "name-version-release" -> "name"
            let name = folder.rsplitn(3, '-').last().unwrap_or(&folder).to_string();
            let index = self.packages.len() as u32;
            self.packages.push(name);
            for line in list.lines().take_while(|l| *l != "%BACKUP%") {
                if !line.is_empty() && !line.ends_with('/') && !line.starts_with('%') {
                    self.package_files.insert(hash(Path::new("/").join(line).as_path()), index);
                }
            }
        }
    }

    pub fn has_packages(&self) -> bool {
        !self.packages.is_empty()
    }

    pub fn package(&self, file: &Path) -> Option<u32> {
        self.package_files.get(&hash(file)).copied()
    }

    pub fn exact(&self, dir: &Path) -> Option<Rule> {
        self.exact.get(dir).copied()
    }

    pub fn is_top(&self, dir: &Path) -> bool {
        self.tops.iter().any(|t| t == dir)
    }

    /// Rules that need the folder's name rather than its full path. `depth` counts from the root.
    pub fn by_name(&self, dir: &Path, depth: usize) -> Option<Rule> {
        use Category::*;
        let name = dir.file_name()?.to_str()?;
        if name == "node_modules" || name == ".venv" || name == "__pycache__" {
            return Some(Rule::Whole(Developer));
        }
        if name.starts_with(".Trash-") && depth == 1 {
            return Some(Rule::Whole(Trash));
        }
        let in_home = self.home.is_some() && dir.parent() == self.home.as_deref();
        if in_home && name.starts_with('.') {
            return Some(Rule::Whole(Applications));
        }
        if !(in_home || self.named_folders && (1..=2).contains(&depth)) {
            return None;
        }
        Some(Rule::Each(match name.to_ascii_lowercase().as_str() {
            "code" | "coding" | "dev" | "projects" | "repos" | "src" => Developer,
            "documents" => Documents,
            "downloads" => Downloads,
            "games" | "steamlibrary" => Games,
            "music" => Music,
            "photos" | "pictures" => Photos,
            "videos" | "movies" => Videos,
            _ => return None,
        }))
    }

    /// Category for a file that is not in a known folder.
    pub fn by_extension(name: &OsStr) -> Category {
        use Category::*;
        let ext = Path::new(name).extension().and_then(OsStr::to_str).unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "avif" | "tif" | "tiff" | "bmp" | "svg"
            | "psd" | "raw" | "arw" | "cr2" | "cr3" | "dng" | "nef" | "orf" | "raf" | "rw2" => Photos,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" | "mts" | "m2ts" | "mpg" | "mpeg" | "wmv" | "flv"
            | "3gp" | "vob" => Videos,
            "mp3" | "flac" | "wav" | "m4a" | "aac" | "ogg" | "opus" | "wma" | "aiff" => Music,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "txt" | "md"
            | "csv" | "rtf" | "epub" => Documents,
            "qcow2" | "vdi" | "vmdk" | "vhd" | "vhdx" => Vms,
            "appimage" => Applications,
            _ => Other,
        }
    }
}

fn hash(path: &Path) -> u64 {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    h.finish()
}
