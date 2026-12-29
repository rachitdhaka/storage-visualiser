import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import type { Saved, Volume } from './storage'

export interface Drive {
  volume: Volume
  saved: Saved | null
  /** `done` runs from 0 to 1. */
  scanning: { files: number; done: number } | null
  error: string | null
}

/** Rescan on launch if the last scan is older than an hour or the drive has changed by 0.5 GB. */
function stale({ saved, volume }: Drive) {
  if (!saved) return true
  return Date.now() - saved.scanned_at > 60 * 60 * 1000 || Math.abs(volume.used - saved.report.used) > 0.5e9
}

export const drives = $state<{ list: Drive[]; error: string | null }>({ list: [], error: null })

export async function load() {
  try {
    const listed = isTauri() ? await invoke<{ volume: Volume; saved: Saved | null }[]>('list_volumes') : await sample()
    drives.list = listed.map((d) => ({ ...d, scanning: null, error: null }))
  } catch (e) {
    drives.error = String(e)
    return
  }
  for (const drive of drives.list) {
    if (stale(drive)) scan(drive)
  }
}

export async function scan(drive: Drive) {
  if (drive.scanning) return
  drive.error = null
  drive.scanning = { files: 0, done: 0 }
  // The last scan is the best guess at how much there is to read.
  const expected = drive.saved?.report.allocated ?? drive.volume.used
  const tick = (t: { files: number; bytes: number }) => {
    if (drive.scanning) drive.scanning = { files: t.files, done: Math.min(t.bytes / expected, 0.98) }
  }
  try {
    const saved = isTauri() ? await scanInApp(drive.volume.id, tick) : await pretend(drive, tick)
    if (saved) {
      drive.saved = saved
      drive.volume = saved.report
    }
  } catch (e) {
    drive.error = String(e)
  } finally {
    drive.scanning = null
  }
}

function scanInApp(id: string, tick: (t: { files: number; bytes: number }) => void) {
  const onProgress = new Channel<{ files: number; bytes: number }>()
  onProgress.onmessage = tick
  return invoke<Saved | null>('scan_volume', { id, onProgress })
}

export function stop(drive: Drive) {
  if (isTauri()) invoke('stop_scan', { id: drive.volume.id })
  else stopped.add(drive.volume.id)
}

// In a browser there are no drives to read, so play back made-up ones.
const stopped = new Set<string>()

async function sample() {
  const { SAMPLE_REPORTS } = await import('./sample')
  const first = new URLSearchParams(location.search).has('first')
  return SAMPLE_REPORTS.map((report) => ({ volume: report, saved: first ? null : { report, scanned_at: Date.now() } }))
}

async function pretend(drive: Drive, tick: (t: { files: number; bytes: number }) => void): Promise<Saved | null> {
  const { SAMPLE_REPORTS } = await import('./sample')
  const report = SAMPLE_REPORTS.find((r) => r.id === drive.volume.id)!
  stopped.delete(report.id)
  for (let i = 1; i <= 30; i++) {
    await new Promise((r) => setTimeout(r, 100))
    if (stopped.has(report.id)) return null
    tick({ files: Math.round((report.files * i) / 30), bytes: (report.used * i) / 30 })
  }
  return { report, scanned_at: Date.now() }
}
