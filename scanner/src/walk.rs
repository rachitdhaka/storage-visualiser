use crate::{
    CategoryUsage, Item, Report, Unreadable, Volume,
    classify::{Category, Rule, Rules},
    extents::{self, Sample, Usage},
    volumes::Kind,
};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, DirEntry},
    io,
    os::unix::fs::{DirEntryExt, MetadataExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread,
};

const ITEMS_KEPT: usize = 50;
const EXAMPLES_KEPT: usize = 20;
/// A media file this big inside a code repository is probably not part of the code.
const LARGE_MEDIA: u64 = 10_000_000;

/// Live counters another thread can read, plus a way to stop the scan.
#[derive(Debug, Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub cancelled: AtomicBool,
}

struct Entry {
    category: Category,
    name: String,
    path: String,
    folder: bool,
    /// A folder that was recognised only by its `.git`.
    repository: bool,
    known: AtomicU64,
    compressed: AtomicU64,
}

impl Entry {
    fn add(&self, usage: Usage) {
        self.known.fetch_add(usage.known, Relaxed);
        self.compressed.fetch_add(usage.compressed, Relaxed);
    }

    fn usage(&self) -> Usage {
        Usage { known: self.known.load(Relaxed), compressed: self.compressed.load(Relaxed) }
    }
}

/// What is already known about the folder being read.
#[derive(Clone)]
enum Context {
    /// Nothing yet. Holds the top-level folder that uncategorised files count towards.
    Open(Option<Arc<Entry>>),
    Each(Category),
    Inside(Arc<Entry>),
}

struct Dir {
    path: PathBuf,
    depth: usize,
    context: Context,
}

struct Queue {
    dirs: Vec<Dir>,
    busy: usize,
}

struct Shared<'a> {
    rules: &'a Rules,
    boundaries: &'a HashSet<PathBuf>,
    progress: &'a Progress,
    queue: Mutex<Queue>,
    wake: Condvar,
    entries: Mutex<Vec<Arc<Entry>>>,
    packages: Vec<Arc<Entry>>,
    /// Files with several names, so that each is counted once.
    linked: Mutex<HashSet<(u64, u64)>>,
    measure_extents: bool,
    /// Never compressed, and only root may open them.
    swap_files: HashSet<PathBuf>,
    /// Disk positions of blocks that several files share, once counted.
    shared_blocks: Mutex<HashSet<u64>>,
    unreadable: Mutex<Unreadable>,
}

/// One thread's results.
#[derive(Default)]
struct Tally {
    sizes: HashMap<Category, Usage>,
    files: HashMap<Category, Vec<(PathBuf, Usage)>>,
    count: u64,
    allocated: u64,
    sample: Sample,
}

pub fn scan(volume: &Volume, rules: &Rules, progress: &Progress) -> io::Result<Report> {
    let shared = Shared {
        rules,
        boundaries: &volume.boundaries,
        progress,
        queue: Mutex::new(Queue {
            dirs: Vec::new(),
            busy: 0,
        }),
        wake: Condvar::new(),
        entries: Mutex::default(),
        packages: rules
            .packages
            .iter()
            .map(|p| Arc::new(entry(Category::Applications, p.clone(), "Installed package".into(), true)))
            .collect(),
        linked: Mutex::default(),
        measure_extents: volume.measure_extents,
        swap_files: swap_files(),
        shared_blocks: Mutex::default(),
        unreadable: Mutex::new(Unreadable { count: 0, examples: Vec::new() }),
    };

    let roots = volume.roots.iter().map(|r| Dir { path: r.clone(), depth: 0, context: shared.root_context(r) });
    shared.queue.lock().unwrap().dirs = roots.collect();

    // One reader keeps a spinning disk from seeking back and forth.
    let threads = match volume.kind {
        Kind::Hdd => 1,
        Kind::Ssd => thread::available_parallelism().map_or(4, |n| n.get()).min(8),
    };
    let tallies: Vec<Tally> = thread::scope(|s| {
        let workers: Vec<_> = (0..threads).map(|_| s.spawn(|| shared.work())).collect();
        workers.into_iter().map(|w| w.join().expect("scan thread panicked")).collect()
    });
    if progress.cancelled.load(Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }

    // Compressed data that could not be measured is assumed to shrink as much as the rest did.
    let (before, after) = tallies.iter().fold((0, 0), |n, t| (n.0 + t.sample.before, n.1 + t.sample.after));
    let ratio = if before > 0 { after as f64 / before as f64 } else { 0.5 };

    let mut sizes: HashMap<Category, u64> = HashMap::new();
    let mut items: HashMap<Category, Vec<Item>> = HashMap::new();
    let (mut files, mut allocated) = (0, 0);
    for tally in tallies {
        files += tally.count;
        allocated += tally.allocated;
        for (category, usage) in tally.sizes {
            *sizes.entry(category).or_default() += usage.estimate(ratio);
        }
        for (category, found) in tally.files {
            items.entry(category).or_default().extend(found.into_iter().map(|(path, usage)| Item {
                name: file_name(&path),
                path: path.to_string_lossy().into_owned(),
                size: usage.estimate(ratio),
                folder: false,
            }));
        }
    }
    for e in shared.entries.into_inner().unwrap().iter().chain(&shared.packages) {
        items.entry(e.category).or_default().push(Item {
            name: e.name.clone(),
            path: e.path.clone(),
            size: e.usage().estimate(ratio),
            folder: e.folder,
        });
    }

    let scanned = sizes.values().sum::<u64>();
    let difference = volume.used as i64 - scanned as i64;
    let mut scale = 1.0;
    if difference > 0 {
        *sizes.entry(Category::System).or_default() += difference as u64;
        items.entry(Category::System).or_default().push(Item {
            name: "Snapshots and file system data".into(),
            path: "Includes folders that need administrator access".into(),
            size: difference as u64,
            folder: true,
        });
    } else if scanned > 0 {
        scale = volume.used as f64 / scanned as f64;
    }

    let categories = Category::ALL
        .into_iter()
        .filter_map(|id| {
            let size = sizes.get(&id).copied().filter(|s| *s > 0)?;
            let mut items = items.remove(&id).unwrap_or_default();
            let fit = |n: u64| if scale == 1.0 { n } else { (n as f64 * scale) as u64 };
            items.iter_mut().for_each(|i| i.size = fit(i.size));
            items.retain(|i| i.size > 0);
            items.sort_unstable_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
            items.truncate(ITEMS_KEPT);
            Some(CategoryUsage { id, size: fit(size), items })
        })
        .collect();

    Ok(Report {
        volume: volume.clone(),
        categories,
        allocated,
        scanned,
        difference,
        files,
        unreadable: shared.unreadable.into_inner().unwrap(),
    })
}

fn entry(category: Category, name: String, path: String, folder: bool) -> Entry {
    Entry { category, name, path, folder, repository: false, known: AtomicU64::new(0), compressed: AtomicU64::new(0) }
}

/// Swap files in use now, and ones set up for later, such as for hibernation.
fn swap_files() -> HashSet<PathBuf> {
    let read = |p| fs::read_to_string(p).unwrap_or_default();
    parse_swap(&read("/proc/swaps"), &read("/etc/fstab"))
}

fn parse_swap(active: &str, fstab: &str) -> HashSet<PathBuf> {
    let configured = fstab.lines().filter(|l| l.split_whitespace().nth(2) == Some("swap"));
    active.lines().skip(1).chain(configured)
        .filter_map(|l| l.split_whitespace().next())
        .filter(|f| f.starts_with('/') && !f.starts_with("/dev/"))
        .map(PathBuf::from)
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

impl Tally {
    fn add_file(&mut self, category: Category, path: &Path, usage: Usage) {
        let files = self.files.entry(category).or_default();
        files.push((path.to_path_buf(), usage));
        if files.len() >= ITEMS_KEPT * 20 {
            files.sort_unstable_by_key(|(_, u)| std::cmp::Reverse(u.estimate(0.5)));
            files.truncate(ITEMS_KEPT * 2);
        }
    }
}

impl Shared<'_> {
    fn work(&self) -> Tally {
        let mut tally = Tally::default();
        loop {
            let dir = {
                let mut queue = self.queue.lock().unwrap();
                loop {
                    if self.progress.cancelled.load(Relaxed) {
                        self.wake.notify_all();
                        return tally;
                    }
                    if let Some(dir) = queue.dirs.pop() {
                        queue.busy += 1;
                        break dir;
                    }
                    if queue.busy == 0 {
                        self.wake.notify_all();
                        return tally;
                    }
                    queue = self.wake.wait(queue).unwrap();
                }
            };
            let children = self.read(dir, &mut tally);
            let mut queue = self.queue.lock().unwrap();
            queue.busy -= 1;
            queue.dirs.extend(children);
            self.wake.notify_all();
        }
    }

    fn new_entry(&self, category: Category, path: &Path) -> Arc<Entry> {
        self.register(entry(category, file_name(path), path.to_string_lossy().into_owned(), true))
    }

    fn register(&self, e: Entry) -> Arc<Entry> {
        let e = Arc::new(e);
        self.entries.lock().unwrap().push(e.clone());
        e
    }

    fn read(&self, mut dir: Dir, tally: &mut Tally) -> Vec<Dir> {
        let listing = fs::read_dir(&dir.path).and_then(|d| d.collect::<io::Result<Vec<DirEntry>>>());
        let mut listing = match listing {
            Ok(l) => l,
            Err(e) => {
                if e.kind() == io::ErrorKind::PermissionDenied {
                    let mut u = self.unreadable.lock().unwrap();
                    u.count += 1;
                    if u.examples.len() < EXAMPLES_KEPT {
                        u.examples.push(dir.path.to_string_lossy().into_owned());
                    }
                }
                return Vec::new();
            }
        };
        // Inode order is close to disk order, which matters a lot on a spinning disk.
        listing.sort_unstable_by_key(|e| e.ino());

        let top = self.rules.is_top(&dir.path);
        let is_repository = || listing.iter().any(|e| e.file_name() == ".git");
        if matches!(dir.context, Context::Open(_)) && !top && is_repository() {
            let mut e = entry(Category::Developer, file_name(&dir.path), dir.path.to_string_lossy().into_owned(), true);
            e.repository = true;
            dir.context = Context::Inside(self.register(e));
        }

        // Photos and songs come in large sets, so list the folder instead of each file.
        let mut sets: HashMap<Category, Usage> = HashMap::new();
        let mut children = Vec::new();
        for e in listing {
            if self.progress.cancelled.load(Relaxed) {
                break;
            }
            let Ok(meta) = e.metadata() else { continue };
            let path = e.path();
            if meta.is_dir() {
                if !self.boundaries.contains(&path) {
                    let context = self.descend(&dir, &path, top);
                    children.push(Dir { path: path.clone(), depth: dir.depth + 1, context });
                }
                // The folder's own blocks are counted when it is met here, as du does.
            } else if meta.nlink() > 1 && !self.linked.lock().unwrap().insert((meta.dev(), meta.ino())) {
                continue;
            } else {
                tally.count += 1;
                self.progress.files.fetch_add(1, Relaxed);
            }

            let size = meta.blocks() * 512;
            if size == 0 {
                continue;
            }
            self.progress.bytes.fetch_add(size, Relaxed);
            tally.allocated += size;
            let usage = if self.measure_extents && meta.is_file() && !self.swap_files.contains(&path) {
                // A file that may be listed but not opened could be compressed; assume it is.
                extents::measure(&path, &self.shared_blocks, &mut tally.sample)
                    .unwrap_or(Usage { known: 0, compressed: size })
            } else {
                Usage::plain(size)
            };
            let category = self.assign(&dir.context, &path, meta.is_dir(), usage, &mut sets, tally);
            tally.sizes.entry(category).or_default().add(usage);
        }
        for (category, usage) in sets {
            self.new_entry(category, &dir.path).add(usage);
        }
        children
    }

    /// A mount such as /var/log starts partway down the tree, so use the rules of its parents.
    fn root_context(&self, root: &Path) -> Context {
        match (self.rules.exact(root), root.ancestors().find_map(|p| self.rules.exact(p))) {
            (Some(Rule::Each(c)), _) => Context::Each(c),
            (_, Some(Rule::Whole(c) | Rule::Each(c))) => Context::Inside(self.new_entry(c, root)),
            _ => Context::Open(None),
        }
    }

    fn descend(&self, parent: &Dir, path: &Path, parent_is_top: bool) -> Context {
        let named = || match parent.context {
            Context::Open(_) => self.rules.by_name(path, parent.depth + 1),
            _ => None,
        };
        match (self.rules.exact(path).or_else(named), &parent.context) {
            (Some(Rule::Whole(c)), _) => Context::Inside(self.new_entry(c, path)),
            (Some(Rule::Each(c)), _) => Context::Each(c),
            (None, Context::Each(c)) => Context::Inside(self.new_entry(*c, path)),
            (None, Context::Open(_)) if parent_is_top => {
                Context::Open(Some(self.new_entry(Category::Other, path)))
            }
            (None, context) => context.clone(),
        }
    }

    /// Credit `usage` to the right item and return its category.
    fn assign(
        &self,
        context: &Context,
        path: &Path,
        is_dir: bool,
        usage: Usage,
        sets: &mut HashMap<Category, Usage>,
        tally: &mut Tally,
    ) -> Category {
        let category = match context {
            Context::Open(_) if is_dir => Category::Other,
            Context::Open(_) => Rules::by_extension(path.file_name().unwrap_or_default()),
            Context::Each(c) => *c,
            Context::Inside(e) if e.repository && !is_dir && usage.known + usage.compressed >= LARGE_MEDIA => {
                match Rules::by_extension(path.file_name().unwrap_or_default()) {
                    c @ (Category::Videos | Category::Photos | Category::Music) => c,
                    _ => e.category,
                }
            }
            Context::Inside(e) => e.category,
        };
        if !is_dir && self.rules.has_packages() && matches!(category, Category::Omarchy | Category::Applications) {
            if let Some(package) = self.rules.package(path) {
                self.packages[package as usize].add(usage);
                return Category::Applications;
            }
        }
        match context {
            Context::Inside(e) if e.category == category => e.add(usage),
            Context::Open(Some(e)) if category == Category::Other => e.add(usage),
            Context::Open(_) if matches!(category, Category::Photos | Category::Music) => {
                sets.entry(category).or_default().add(usage);
            }
            _ if !is_dir => tally.add_file(category, path, usage),
            _ => {}
        }
        category
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn write(root: &Path, path: &str, kib: usize) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Varied bytes, so that a compressing file system cannot shrink them away.
        let data: Vec<u8> = (0..kib * 1024).map(|i| (i * 31 + i / 251) as u8).collect();
        let file = fs::File::create(path).unwrap();
        io::Write::write_all(&mut &file, &data).unwrap();
        file.sync_all().unwrap();
    }

    fn volume(root: &Path) -> Volume {
        Volume {
            id: "test".into(), name: "Test".into(), kind: Kind::Ssd, detail: String::new(),
            total: 0, used: u64::MAX / 4, available: 0, measure_extents: false, roots: vec![root.into()], boundaries: HashSet::new(),
        }
    }

    fn run(root: &Path, home: Option<&Path>, volume: &Volume) -> Report {
        scan(volume, &Rules::new(&[root.into()], home, false), &Progress::default()).unwrap()
    }

    fn size(report: &Report, id: Category) -> u64 {
        report.categories.iter().find(|c| c.id == id).map_or(0, |c| c.size / 1024)
    }

    #[test]
    fn files_go_to_the_expected_category() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        write(&home, "Documents/Work/film.mp4", 64);
        write(&home, "Downloads/a.zip", 128);
        write(&home, "stuff/film.mp4", 256);
        write(&home, "stuff/app/.git/HEAD", 4);
        write(&home, "stuff/app/logo.png", 512);
        write(&home, ".local/share/Trash/files/old.bin", 1024);
        write(&home, ".cache/x/y", 2048);
        let r = run(tmp.path(), Some(&home), &volume(tmp.path()));
        assert_eq!(size(&r, Category::Documents), 64);
        assert_eq!(size(&r, Category::Downloads), 128);
        assert_eq!(size(&r, Category::Videos), 256);
        assert_eq!(size(&r, Category::Developer), 516);
        assert_eq!(size(&r, Category::Trash), 1024);
        assert_eq!(size(&r, Category::Caches), 2048);
        assert_eq!(r.categories.iter().map(|c| c.size).sum::<u64>(), r.volume.used);
    }

    #[test]
    fn large_media_in_a_repository_is_not_code() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "backup/.git/HEAD", 4);
        write(tmp.path(), "backup/film.mp4", 12 * 1024);
        write(tmp.path(), "backup/icon.png", 8);
        let r = run(tmp.path(), None, &volume(tmp.path()));
        assert_eq!(size(&r, Category::Videos), 12 * 1024);
        assert_eq!(size(&r, Category::Developer), 12);
    }

    #[test]
    fn hard_links_count_once_and_symlinks_are_not_followed() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(outside.path(), "big.mp4", 512);
        write(tmp.path(), "a/one.mp4", 256);
        fs::hard_link(tmp.path().join("a/one.mp4"), tmp.path().join("a/two.mp4")).unwrap();
        symlink(outside.path(), tmp.path().join("a/link")).unwrap();
        assert_eq!(size(&run(tmp.path(), None, &volume(tmp.path())), Category::Videos), 256);
    }

    #[test]
    fn other_mounts_are_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "a/one.mp4", 256);
        write(tmp.path(), "mnt/two.mp4", 256);
        let mut v = volume(tmp.path());
        v.boundaries.insert(tmp.path().join("mnt"));
        assert_eq!(size(&run(tmp.path(), None, &v), Category::Videos), 256);
    }

    #[test]
    fn a_cancelled_scan_stops() {
        let tmp = tempfile::tempdir().unwrap();
        let progress = Progress::default();
        progress.cancelled.store(true, Relaxed);
        let rules = Rules::new(&[tmp.path().into()], None, false);
        let error = scan(&volume(tmp.path()), &rules, &progress).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn swap_files_come_from_both_lists() {
        let active = "Filename Type Size\n/dev/zram0 partition 1\n/swapfile file 1\n";
        let fstab = "# /old none swap\n/swap/swapfile none swap noauto 0 0\nUUID=1 / btrfs rw 0 0\n";
        assert_eq!(parse_swap(active, fstab), HashSet::from(["/swapfile".into(), "/swap/swapfile".into()]));
    }
}
