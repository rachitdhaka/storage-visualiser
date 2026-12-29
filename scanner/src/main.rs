use std::{process::ExitCode, time::Instant};
use storage_scanner::{Progress, discover, scan};

const USAGE: &str = "Usage: storage-scan [--json] [DEVICE]

Shows what is using space on each disk, or only on DEVICE (such as /dev/sda1).
It only reads. Sizes use 1 GB = 1,000,000,000 bytes.";

fn main() -> ExitCode {
    let mut json = false;
    let mut device = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            a if a.starts_with('-') || device.is_some() => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            _ => device = Some(arg),
        }
    }

    let mut volumes = match discover() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Could not list the disks: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(device) = &device {
        volumes.retain(|v| v.id == *device);
        if volumes.is_empty() {
            eprintln!("No mounted disk called {device}");
            return ExitCode::FAILURE;
        }
    }

    let mut reports = Vec::new();
    for volume in &volumes {
        let start = Instant::now();
        let report = match scan(volume, &Progress::default()) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Could not scan {}: {e}", volume.name);
                return ExitCode::FAILURE;
            }
        };
        if json {
            reports.push(report);
            continue;
        }
        println!("{} ({}, {})", volume.name, volume.id, volume.detail);
        println!("  {} of {} used, {} available", gb(volume.used), gb(volume.total), gb(volume.available));
        let mut categories = report.categories.clone();
        categories.sort_by_key(|c| std::cmp::Reverse(c.size));
        for c in &categories {
            println!("  {:<14}{:>11}", format!("{:?}", c.id), gb(c.size));
            for item in c.items.iter().take(3) {
                println!("      {:>11}  {}", gb(item.size), if item.folder && !item.path.starts_with('/') { &item.name } else { &item.path });
            }
        }
        println!("  {} files in {:.1} s; {} folders could not be read", report.files, start.elapsed().as_secs_f32(), report.unreadable.count);
        println!("  Files claim {}, take {} on disk; disk use not explained by files: {:.2} GB\n", gb(report.allocated), gb(report.scanned), report.difference as f64 / 1e9);
    }
    if json {
        println!("{}", serde_json::to_string(&reports).expect("report is plain data"));
    }
    ExitCode::SUCCESS
}

fn gb(bytes: u64) -> String {
    if bytes >= 1_000_000_000 { format!("{:.2} GB", bytes as f64 / 1e9) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}
