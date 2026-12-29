/** The shapes the Rust scanner returns. Sizes are in bytes. */
export type CategoryId =
  | 'applications' | 'caches' | 'developer' | 'docker' | 'documents' | 'downloads'
  | 'games' | 'music' | 'photos' | 'trash' | 'videos' | 'vms' | 'other' | 'omarchy' | 'system'

export interface Item { name: string; path: string; size: number; folder?: boolean }
export interface Category { id: CategoryId; size: number; items: Item[] }
export interface Volume {
  id: string
  name: string
  kind: 'ssd' | 'hdd'
  detail: string
  total: number
  used: number
  /** Can be a little less than `total - used`: file systems keep some space back. */
  available: number
}

export interface Report extends Volume {
  /** Adds up to `used`. */
  categories: Category[]
  /** What the files claim to use, before compression. */
  allocated: number
  files: number
  unreadable: { count: number; examples: string[] }
}

export interface Saved { report: Report; scanned_at: number }

/** Colour belongs to the category, so it never changes with rank or volume. */
export const CATEGORY: Record<CategoryId, { name: string; color: string; about: string }> = {
  applications: { name: 'Applications', color: '--c-red', about: 'Installed apps and their data.' },
  caches: { name: 'Caches', color: '--c-brown', about: 'Files that apps can download or create again.' },
  developer: { name: 'Developer', color: '--c-green', about: 'Dependencies, build output and toolchains.' },
  docker: { name: 'Docker', color: '--c-blue', about: 'Images, containers and volumes.' },
  documents: { name: 'Documents', color: '--c-orange', about: 'Files in your Documents folder.' },
  downloads: { name: 'Downloads', color: '--c-cyan', about: 'Files in your Downloads folder.' },
  games: { name: 'Games', color: '--c-teal', about: 'Installed games and their data.' },
  music: { name: 'Music', color: '--c-purple', about: 'Songs and other audio files.' },
  photos: { name: 'Photos', color: '--c-pink', about: 'Pictures and screenshots.' },
  trash: { name: 'Trash', color: '--c-yellow', about: 'Deleted files that still take up space.' },
  videos: { name: 'Videos', color: '--c-indigo', about: 'Movies and screen recordings.' },
  vms: { name: 'Virtual Machines', color: '--c-brown', about: 'Disk images of other operating systems.' },
  other: { name: 'Other', color: '--c-gray-2', about: 'Files that don’t fit another category.' },
  omarchy: { name: 'Omarchy', color: '--c-gray-2', about: 'The operating system itself.' },
  system: { name: 'System & Snapshots', color: '--c-gray', about: 'Snapshots, swap, logs, file system data and folders that could not be read.' },
}

const SYSTEM: CategoryId[] = ['other', 'omarchy', 'system']
const isSystem = (c: Category) => SYSTEM.includes(c.id)

/** Bar: largest first, system entries last. */
export const barOrder = (v: Report) =>
  [...v.categories].sort((a, b) => Number(isSystem(a)) - Number(isSystem(b)) || b.size - a.size)

/** List: alphabetical, system entries last. */
export const listOrder = (v: Report) =>
  [...v.categories].sort(
    (a, b) =>
      SYSTEM.indexOf(a.id) - SYSTEM.indexOf(b.id) ||
      CATEGORY[a.id].name.localeCompare(CATEGORY[b.id].name),
  )

/** Decimal units, as macOS uses: 1 GB = 1,000,000,000 bytes. */
export function formatSize(bytes: number): string {
  if (bytes >= 1e12) return `${(bytes / 1e12).toFixed(2)} TB`
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(2)} GB`
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(1)} MB`
  if (bytes >= 1e3) return `${Math.round(bytes / 1e3)} KB`
  return bytes ? `${bytes} bytes` : 'Zero KB'
}

/** Show the home folder as "~", as file managers do. */
export const shortPath = (path: string) => path.replace(/^\/home\/[^/]+(?=\/|$)/, '~')

export function formatAge(then: number, now: number): string {
  const minutes = Math.floor((now - then) / 60_000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return hours === 1 ? '1 hour ago' : `${hours} hours ago`
  const days = Math.floor(hours / 24)
  return days === 1 ? 'yesterday' : `${days} days ago`
}
