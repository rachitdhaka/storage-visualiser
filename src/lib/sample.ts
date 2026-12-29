import type { Category, Item, Report } from './storage'

const GB = 1e9
const dir = (path: string, gb: number): Item => ({ name: path.split('/').pop()!, path, size: gb * GB, folder: true })
const file = (path: string, gb: number): Item => ({ ...dir(path, gb), folder: false })

type Sketch = Pick<Report, 'id' | 'name' | 'kind' | 'detail' | 'total'> & { categories: Category[] }

/** Made-up numbers, shown only when the page is opened in a browser instead of the app. */
const SKETCHES: Sketch[] = [
  {
    id: 'root', name: 'Omarchy SSD', kind: 'ssd', detail: 'Btrfs, encrypted', total: 253.94 * GB,
    categories: [
      { id: 'developer', size: 21.47 * GB, items: [dir('~/code/web-app/node_modules', 6.2), dir('~/.rustup/toolchains', 5.1), dir('~/code/api/target', 4.8), dir('~/.cargo/registry', 2.3), dir('~/.npm/_cacache', 1.4)] },
      { id: 'applications', size: 14.62 * GB, items: [dir('/usr/lib/libreoffice', 0.62), dir('/opt/editor', 0.58), dir('/usr/lib/chromium', 0.41), dir('/opt/chat', 0.33)] },
      { id: 'docker', size: 9.84 * GB, items: [dir('/var/lib/docker/overlay2', 7.9), dir('/var/lib/docker/volumes', 1.94)] },
      { id: 'caches', size: 6.38 * GB, items: [dir('/var/cache/pacman/pkg', 4.7), dir('~/.cache/chromium', 1.1), dir('~/.cache/thumbnails', 0.24)] },
      { id: 'downloads', size: 5.91 * GB, items: [file('~/Downloads/linux-image.iso', 3.4), file('~/Downloads/dataset.zip', 1.7), file('~/Downloads/slides.pdf', 0.08)] },
      { id: 'videos', size: 4.35 * GB, items: [file('~/Videos/screen-recording.mp4', 2.6), file('~/Videos/demo.mkv', 1.2)] },
      { id: 'documents', size: 3.26 * GB, items: [dir('~/Documents/Work', 2.1), dir('~/Documents/Scans', 0.9)] },
      { id: 'photos', size: 2.73 * GB, items: [dir('~/Pictures/Holiday', 1.8), dir('~/Pictures/Screenshots', 0.6)] },
      { id: 'trash', size: 1.12 * GB, items: [file('~/.local/share/Trash/files/old-backup.tar', 1.0), file('~/.local/share/Trash/files/notes.pdf', 0.02)] },
      { id: 'music', size: 0.0244 * GB, items: [file('~/Music/voice-memo.flac', 0.0244)] },
      { id: 'omarchy', size: 7.24 * GB, items: [dir('/usr/lib/firmware', 1.3), dir('/usr/lib/modules', 0.8), dir('/usr/share', 2.9)] },
      { id: 'system', size: 3.59 * GB, items: [dir('/.snapshots', 2.4), dir('/var/log/journal', 0.7)] },
    ],
  },
  {
    id: 'hdd', name: 'Storage HDD', kind: 'hdd', detail: 'Ext4, mounted in 4 places', total: 983.55 * GB,
    categories: [
      { id: 'games', size: 118.4 * GB, items: [dir('/storage/Games/space-sim', 71.2), dir('/storage/Games/racer', 47.2)] },
      { id: 'videos', size: 74.2 * GB, items: [dir('/personal/Videos/Family', 52.6), dir('/personal/Videos/Talks', 21.6)] },
      { id: 'photos', size: 38.6 * GB, items: [dir('/personal/Photos/2025', 22.1), dir('/personal/Photos/2024', 16.5)] },
      { id: 'developer', size: 27.9 * GB, items: [dir('/coding/archive', 18.3), dir('/coding/experiments', 9.6)] },
      { id: 'documents', size: 9.1 * GB, items: [dir('/personal/Documents', 9.1)] },
      { id: 'other', size: 7.75 * GB, items: [dir('/storage/misc', 7.75)] },
    ],
  },
]

export const SAMPLE_REPORTS: Report[] = SKETCHES.map((s) => {
  const used = s.categories.reduce((sum, c) => sum + c.size, 0)
  return { ...s, used, available: s.total - used, allocated: used, files: 412_000, unreadable: { count: 12, examples: [] } }
})
