#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod saved;

use saved::Saved;
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, atomic::Ordering::Relaxed},
    thread,
    time::Duration,
};
use storage_scanner::{Progress, Volume};
use tauri::{AppHandle, Manager, State, ipc::Channel};

/// Scans in progress, by volume id.
#[derive(Default)]
struct Running(Mutex<HashMap<String, Arc<Progress>>>);

#[derive(Clone, Serialize)]
struct Tick {
    files: u64,
    bytes: u64,
}

#[derive(Serialize)]
struct Listed {
    volume: Volume,
    /// The last finished scan, if there is one.
    saved: Option<Saved>,
}

#[tauri::command(async)]
fn list_volumes(app: AppHandle) -> Result<Vec<Listed>, String> {
    let volumes = storage_scanner::discover().map_err(|e| format!("Could not list the drives: {e}"))?;
    let mut saved = saved::load(&app);
    Ok(volumes.into_iter().map(|volume| Listed { saved: saved.remove(&volume.id), volume }).collect())
}

/// Returns nothing if the scan was stopped.
#[tauri::command(async)]
fn scan_volume(
    app: AppHandle,
    running: State<Running>,
    id: String,
    on_progress: Channel<Tick>,
) -> Result<Option<Saved>, String> {
    let volumes = storage_scanner::discover().map_err(|e| format!("Could not list the drives: {e}"))?;
    let volume = volumes.into_iter().find(|v| v.id == id).ok_or("This drive is no longer connected.")?;

    let progress = Arc::new(Progress::default());
    {
        let mut running = running.0.lock().unwrap();
        if running.contains_key(&id) {
            return Err("This drive is already being scanned.".into());
        }
        running.insert(id.clone(), progress.clone());
    }

    let result = thread::scope(|s| {
        let scan = s.spawn(|| storage_scanner::scan(&volume, &progress));
        while !scan.is_finished() {
            let tick = Tick { files: progress.files.load(Relaxed), bytes: progress.bytes.load(Relaxed) };
            // Fails only when the window has closed, and then nobody needs the result.
            if on_progress.send(tick).is_err() {
                progress.cancelled.store(true, Relaxed);
            }
            thread::sleep(Duration::from_millis(100));
        }
        scan.join()
    });
    running.0.lock().unwrap().remove(&id);

    match result {
        Ok(Ok(report)) => {
            let saved = Saved::now(&report).map_err(|e| e.to_string())?;
            if let Err(e) = saved::store(&app, &id, &saved) {
                eprintln!("Could not save the scan: {e}");
            }
            Ok(Some(saved))
        }
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::Interrupted => Ok(None),
        Ok(Err(e)) => Err(format!("The scan failed: {e}")),
        Err(_) => Err("The scan stopped unexpectedly.".into()),
    }
}

#[tauri::command]
fn stop_scan(running: State<Running>, id: String) {
    if let Some(progress) = running.0.lock().unwrap().get(&id) {
        progress.cancelled.store(true, Relaxed);
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Running::default())
        .invoke_handler(tauri::generate_handler![list_volumes, scan_volume, stop_scan])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                for progress in window.state::<Running>().0.lock().unwrap().values() {
                    progress.cancelled.store(true, Relaxed);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("could not start Storage");
}
