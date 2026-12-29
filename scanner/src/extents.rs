//! Real disk use of a file on Btrfs, which compresses data and lets files share blocks.
//! File sizes and `du` show neither. The kernel's FIEMAP call shows where each piece is
//! stored, without needing root.

use std::{collections::HashSet, fs::OpenOptions, io, os::fd::AsRawFd, os::unix::fs::OpenOptionsExt, path::Path, sync::Mutex};

/// Bytes on disk, split by how well they are known.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Usage {
    /// Measured.
    pub known: u64,
    /// Compressed data whose stored size is not visible, before compression.
    pub compressed: u64,
}

impl Usage {
    pub fn plain(bytes: u64) -> Self {
        Usage { known: bytes, compressed: 0 }
    }

    pub fn add(&mut self, other: Usage) {
        self.known += other.known;
        self.compressed += other.compressed;
    }

    pub fn estimate(&self, ratio: f64) -> u64 {
        self.known + (self.compressed as f64 * ratio) as u64
    }
}

/// Compressed pieces whose stored size could be measured; gives the ratio for the others.
#[derive(Debug, Default, Clone, Copy)]
pub struct Sample {
    pub before: u64,
    pub after: u64,
}

const COUNT: usize = 128;
const FIEMAP: libc::c_ulong = 0xC020_660B;
const LAST: u32 = 0x1;
const ENCODED: u32 = 0x8;
const INLINE: u32 = 0x200;
const SHARED: u32 = 0x2000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Extent {
    logical: u64,
    physical: u64,
    length: u64,
    reserved64: [u64; 2],
    flags: u32,
    reserved: [u32; 3],
}

#[repr(C)]
struct Request {
    start: u64,
    length: u64,
    flags: u32,
    mapped: u32,
    count: u32,
    reserved: u32,
    extents: [Extent; COUNT],
}

pub fn measure(path: &Path, shared: &Mutex<HashSet<u64>>, sample: &mut Sample) -> io::Result<Usage> {
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
    let mut request = Request {
        start: 0, length: u64::MAX, flags: 0, mapped: 0, count: COUNT as u32, reserved: 0,
        extents: [Extent::default(); COUNT],
    };
    let mut usage = Usage::default();
    loop {
        request.length = u64::MAX - request.start;
        // SAFETY: `request` matches the kernel's `struct fiemap` followed by `count` extents,
        // and lives for the whole call.
        if unsafe { libc::ioctl(file.as_raw_fd(), FIEMAP as _, &mut request) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let extents = &request.extents[..(request.mapped as usize).min(COUNT)];
        let Some(last) = extents.last() else { return Ok(usage) };
        {
            let mut seen = None;
            tally(extents, &mut usage, sample, |physical| {
                seen.get_or_insert_with(|| shared.lock().unwrap()).insert(physical)
            });
        }
        if last.flags & LAST != 0 {
            return Ok(usage);
        }
        request.start = last.logical + last.length;
    }
}

/// `first_time` says whether a shared piece has not been counted yet.
fn tally(extents: &[Extent], usage: &mut Usage, sample: &mut Sample, mut first_time: impl FnMut(u64) -> bool) {
    for (i, e) in extents.iter().enumerate() {
        // Inline data lives in the file system's own metadata.
        if e.flags & INLINE != 0 || e.flags & SHARED != 0 && !first_time(e.physical) {
            continue;
        }
        if e.flags & ENCODED == 0 {
            usage.known += e.length;
            continue;
        }
        // Compressed pieces are written back to back, so the start of the next one
        // shows how much room this one takes.
        let gap = extents.get(i + 1).and_then(|n| n.physical.checked_sub(e.physical));
        match gap {
            Some(gap) if gap > 0 && gap <= e.length => {
                usage.known += gap;
                sample.before += e.length;
                sample.after += gap;
            }
            _ => usage.compressed += e.length,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(physical: u64, length: u64, flags: u32) -> Extent {
        Extent { physical, length, flags, ..Extent::default() }
    }

    #[test]
    fn layout_matches_the_kernel() {
        assert_eq!(size_of::<Extent>(), 56);
        assert_eq!(size_of::<Request>(), 32 + 56 * COUNT);
    }

    #[test]
    fn compressed_shared_and_inline_pieces() {
        let extents = [
            extent(1000, 100, ENCODED), // next starts 40 later, so it takes 40
            extent(1040, 100, ENCODED), // next is far away: unknown
            extent(9000, 70, 0),
            extent(5000, 30, SHARED),
            extent(5000, 30, SHARED), // the same blocks again
            extent(0, 20, INLINE),
        ];
        let (mut usage, mut sample, mut seen) = (Usage::default(), Sample::default(), HashSet::new());
        tally(&extents, &mut usage, &mut sample, |p| seen.insert(p));
        assert_eq!(usage, Usage { known: 40 + 70 + 30, compressed: 100 });
        assert_eq!((sample.before, sample.after), (100, 40));
        assert_eq!(usage.estimate(0.5), 190);
    }

    /// Writes 400 MB of compressible data next to the crate and compares the estimate with
    /// Btrfs's own counter. Other programs writing at the same time add noise.
    /// Run with: cargo test --release -- --ignored --nocapture
    #[test]
    #[ignore = "needs a Btrfs disk with compression, and a quiet system"]
    fn estimate_agrees_with_btrfs() {
        use std::{fs, io::Write};
        let used = || -> u64 {
            let fs = fs::read_dir("/sys/fs/btrfs").unwrap().flatten().map(|e| e.path().join("allocation/data/bytes_used"));
            fs.filter_map(|p| fs::read_to_string(p).ok()).map(|s| s.trim().parse::<u64>().unwrap()).sum()
        };
        // SAFETY: sync has no arguments and cannot fail.
        let settle = || { unsafe { libc::sync() }; std::thread::sleep(std::time::Duration::from_secs(2)) };
        let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        settle();
        let before = used();
        let path = dir.path().join("data");
        let mut file = fs::File::create(&path).unwrap();
        // Half pseudo-random bytes, half zeros.
        let mut x = 1u64;
        for _ in 0..400 {
            let mut block = vec![0u8; 1 << 20];
            for (i, b) in block.iter_mut().enumerate() {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                if i % 512 < 256 { *b = (x >> 56) as u8 }
            }
            file.write_all(&block).unwrap();
        }
        file.sync_all().unwrap();
        settle();
        let real = used() - before;
        let mut sample = Sample::default();
        let usage = measure(&path, &Mutex::default(), &mut sample).unwrap();
        let estimate = usage.estimate(sample.after as f64 / sample.before.max(1) as f64);
        println!("claims {} MB, Btrfs says {} MB, estimate {} MB", 400 * 1048576 / 1_000_000, real / 1_000_000, estimate / 1_000_000);
        assert!((estimate as f64 / real as f64 - 1.0).abs() < 0.1);
    }
}
