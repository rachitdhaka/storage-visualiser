use serde::Serialize;
use std::{
    collections::HashSet,
    ffi::CString,
    fs, io,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ssd,
    Hdd,
}

/// One physical file system, however many places it is mounted in.
#[derive(Debug, Clone, Serialize)]
pub struct Volume {
    /// Device path, such as `/dev/sda1`.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub detail: String,
    pub total: u64,
    pub used: u64,
    /// Free space a normal user can write to; can be less than `total - used`.
    pub available: u64,
    /// Files can be compressed or share blocks, so sizes need a closer look.
    #[serde(skip)]
    pub measure_extents: bool,
    /// Mount points that together show every file exactly once.
    pub roots: Vec<PathBuf>,
    /// Every mount point on the system. The walk stops at these.
    #[serde(skip)]
    pub boundaries: HashSet<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
struct Mount {
    source: String,
    fstype: String,
    /// Path inside the file system that is mounted at `point`.
    root: PathBuf,
    point: PathBuf,
}

const FILE_SYSTEMS: &[&str] =
    &["btrfs", "ext2", "ext3", "ext4", "xfs", "f2fs", "bcachefs", "ntfs3", "fuseblk", "exfat", "vfat"];

pub fn discover() -> io::Result<Vec<Volume>> {
    let mounts = parse(&fs::read("/proc/self/mountinfo")?);
    let boundaries: HashSet<PathBuf> = mounts.iter().map(|m| m.point.clone()).collect();

    let mut sources: Vec<&str> = Vec::new();
    for m in &mounts {
        let boot = m.point.starts_with("/boot") || m.point.starts_with("/efi");
        if m.source.starts_with("/dev/")
            && !m.source.starts_with("/dev/loop")
            && FILE_SYSTEMS.contains(&m.fstype.as_str())
            && !boot
            && !sources.contains(&m.source.as_str())
        {
            sources.push(&m.source);
        }
    }

    let mut volumes = Vec::new();
    for source in sources {
        let all: Vec<&Mount> = mounts.iter().filter(|m| m.source == source).collect();
        let roots = distinct_roots(&all);
        // A drive can disappear between listing and reading; leave it out if so.
        let Ok(space) = space(&roots[0]) else { continue };
        let kind = if rotational(source) { Kind::Hdd } else { Kind::Ssd };
        let system = roots.iter().any(|r| r == Path::new("/"));
        let mut detail = pretty_fs(&all[0].fstype);
        if !system && all.len() > 1 {
            detail += &format!(", mounted in {} places", all.len());
        }
        volumes.push(Volume {
            id: source.to_string(),
            name: name(source, kind, system),
            kind,
            detail,
            measure_extents: all[0].fstype == "btrfs",
            total: space.0,
            used: space.1,
            available: space.2,
            roots,
            boundaries: boundaries.clone(),
        });
    }
    volumes.sort_by_key(|v| !v.roots.iter().any(|r| r == Path::new("/")));
    Ok(volumes)
}

fn parse(mountinfo: &[u8]) -> Vec<Mount> {
    let mut mounts: Vec<Mount> = Vec::new();
    for line in mountinfo.split(|b| *b == b'\n') {
        let fields: Vec<&[u8]> = line.split(|b| *b == b' ').collect();
        let Some(dash) = fields.iter().position(|f| *f == b"-") else { continue };
        if dash < 6 || fields.len() < dash + 3 {
            continue;
        }
        mounts.push(Mount {
            root: unescape(fields[3]),
            point: unescape(fields[4]),
            fstype: String::from_utf8_lossy(fields[dash + 1]).into_owned(),
            source: unescape(fields[dash + 2]).to_string_lossy().into_owned(),
        });
    }
    mounts
}

/// mountinfo writes space, tab, newline and backslash as `\ooo`.
fn unescape(field: &[u8]) -> PathBuf {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        let octal = field.get(i + 1..i + 4).filter(|d| field[i] == b'\\' && d.iter().all(|b| (b'0'..=b'7').contains(b)));
        if let Some(d) = octal {
            out.push(d.iter().fold(0u8, |n, b| n.wrapping_mul(8).wrapping_add(b - b'0')));
            i += 4;
        } else {
            out.push(field[i]);
            i += 1;
        }
    }
    std::ffi::OsString::from_vec(out).into()
}

/// Drop mounts whose files are already visible through another mount of the same device.
fn distinct_roots(mounts: &[&Mount]) -> Vec<PathBuf> {
    let mut sorted = mounts.to_vec();
    sorted.sort_by_key(|m| (m.root.components().count(), m.point.components().count()));
    let mut kept: Vec<&Mount> = Vec::new();
    for m in sorted {
        if !kept.iter().any(|k| m.root.starts_with(&k.root)) {
            kept.push(m);
        }
    }
    kept.sort_by(|a, b| a.point.cmp(&b.point));
    kept.into_iter().map(|m| m.point.clone()).collect()
}

fn space(path: &Path) -> io::Result<(u64, u64, u64)> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: `path` is a valid C string and `s` is a plain struct that statvfs fills in.
    let s = unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut s) != 0 {
            return Err(io::Error::last_os_error());
        }
        s
    };
    let block = s.f_frsize as u64;
    Ok((s.f_blocks as u64 * block, (s.f_blocks - s.f_bfree) as u64 * block, s.f_bavail as u64 * block))
}

fn rotational(source: &str) -> bool {
    let Ok(device) = fs::canonicalize(source) else { return false };
    let Some(name) = device.file_name() else { return false };
    let Ok(sys) = fs::canonicalize(Path::new("/sys/class/block").join(name)) else { return false };
    // A partition has no queue of its own; its parent disk does.
    [Some(sys.as_path()), sys.parent()]
        .into_iter()
        .flatten()
        .find_map(|p| fs::read_to_string(p.join("queue/rotational")).ok())
        .is_some_and(|s| s.trim() == "1")
}

fn name(source: &str, kind: Kind, system: bool) -> String {
    let disk = if kind == Kind::Hdd { "HDD" } else { "SSD" };
    if system {
        let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
        let os = release.lines().find_map(|l| l.strip_prefix("NAME=")).unwrap_or("System").trim_matches('"');
        return format!("{os} {disk}");
    }
    let device = fs::canonicalize(source).ok();
    let label = fs::read_dir("/dev/disk/by-label").into_iter().flatten().flatten().find_map(|e| {
        (fs::canonicalize(e.path()).ok() == device).then(|| e.file_name().to_string_lossy().replace("\\x20", " "))
    });
    label.unwrap_or_else(|| format!("Storage {disk}"))
}

fn pretty_fs(fstype: &str) -> String {
    match fstype {
        "xfs" => "XFS".into(),
        "ntfs3" | "fuseblk" => "NTFS".into(),
        "vfat" => "FAT".into(),
        "exfat" => "exFAT".into(),
        other => other[..1].to_uppercase() + &other[1..],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"35 2 0:32 /@ / rw - btrfs /dev/mapper/root rw
65 35 0:32 /@home /home rw shared:157 - btrfs /dev/mapper/root rw
106 35 8:1 / /mnt/hdd rw - ext4 /dev/sda1 rw
213 35 8:1 /coding /coding rw - ext4 /dev/sda1 rw
214 35 8:1 /my\\040files /my\\040files rw - ext4 /dev/sda1 rw
";

    fn roots(source: &str) -> Vec<PathBuf> {
        let mounts = parse(SAMPLE);
        distinct_roots(&mounts.iter().filter(|m| m.source == source).collect::<Vec<_>>())
    }

    #[test]
    fn repeated_mounts_are_scanned_once() {
        assert_eq!(roots("/dev/sda1"), [PathBuf::from("/mnt/hdd")]);
    }

    #[test]
    fn separate_subvolumes_are_all_scanned() {
        assert_eq!(roots("/dev/mapper/root"), [PathBuf::from("/"), PathBuf::from("/home")]);
    }

    #[test]
    fn escaped_mount_points_are_decoded() {
        assert_eq!(parse(SAMPLE)[4].point, PathBuf::from("/my files"));
    }
}
