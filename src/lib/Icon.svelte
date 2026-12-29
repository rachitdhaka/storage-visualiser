<script lang="ts">
  import type { CategoryId } from './storage'

  type Name = CategoryId | 'ssd' | 'hdd' | 'volumes' | 'search' | 'package' | 'folder' | 'file'
  let { name, size = 22 }: { name: Name; size?: number } = $props()

  // Original glyphs on a 24-unit grid; [tile top, tile bottom, stroke path, filled path?]
  const ICONS: Record<Name, [string, string, string, string?]> = {
    applications: ['#a3a3a8', '#77777c', '', 'M6.5 6h4.5v4.5H6.500zM13 6h4.500v4.500H13zM6.500 12.500H11V17H6.500zM15.250 12.300l2.700 2.500-2.700 2.500-2.700-2.500z'],
    caches: ['#c4a67e', '#94754e', 'M12 7.500V12l3 2M6.300 9.500A6.200 6.200 0 1 1 5.900 13M6 6v3.700h3.700'],
    developer: ['#a3a3a8', '#77777c', 'M9 8l-4 4 4 4M15 8l4 4-4 4M13.200 6.500l-2.400 11'],
    docker: ['#4ba3ff', '#0a6be0', 'M12 5.500l6 3v7l-6 3-6-3v-7zM6 8.500l6 3 6-3M12 11.500v7'],
    documents: ['#5eb4ff', '#1b7ff0', 'M8 5.500h5.500L17 9v9.500H8zM13.200 5.700V9.300H17M10.300 12.500h4.200M10.300 15.300h4.200'],
    downloads: ['#5fd0f7', '#1e9fd8', 'M12 6v8M8.500 11l3.500 3.500 3.500-3.500M6.500 17.500h11'],
    games: ['#3fd0c4', '#009a8f', 'M8.500 8.500h7a4 4 0 0 1 3.900 4.900c-.5 2.600-2.400 3.300-3.900 1.600l-.7-.8H9.200l-.7.800c-1.500 1.700-3.400 1-3.900-1.600a4 4 0 0 1 3.900-4.900zM9 10.500v2.400M7.800 11.700h2.400M15 11.700h.01'],
    music: ['#ff6a8b', '#f5244f', 'M9.500 16.300V7.800l7-1.500v8.500', 'M7.800 14.500a1.900 1.900 0 1 0 0 3.800 1.900 1.900 0 0 0 0-3.800zM14.800 13a1.900 1.900 0 1 0 0 3.800 1.900 1.900 0 0 0 0-3.800z'],
    photos: ['#cf8cf5', '#9a42cf', 'M5.500 7h13v10.500h-13zM6 16l3.800-4 3 3 2-1.800 3.500 3.300M15 10h.01'],
    trash: ['#a3a3a8', '#77777c', 'M6.500 8h11M9.800 7.800V6h4.400v1.800M7.700 8l.7 10h7.200l.7-10M10.600 10.800l.2 4.700M13.400 10.800l-.2 4.700'],
    videos: ['#8583ff', '#5452d6', 'M5.500 8h9v8.500h-9zM14.700 11l4-2.200v6.900l-4-2.200'],
    vms: ['#5fd0f7', '#1e7fd8', 'M5.500 7h13v8.500h-13zM9 18h6M12 15.500V18M10.800 9.500l3 1.800-3 1.800z'],
    other: ['#a3a3a8', '#77777c', '', 'M7 10.600a1.400 1.400 0 1 0 0 2.800 1.400 1.400 0 0 0 0-2.800zM12 10.600a1.400 1.400 0 1 0 0 2.800 1.400 1.400 0 0 0 0-2.800zM17 10.600a1.400 1.400 0 1 0 0 2.800 1.400 1.400 0 0 0 0-2.800z'],
    omarchy: ['#5b606a', '#2c3038', 'M5.500 7h13v10h-13zM8 10l2.200 2L8 14M12 14.300h3.500'],
    system: ['#a3a3a8', '#77777c', 'M12 9.300a2.700 2.700 0 1 0 0 5.400 2.700 2.700 0 0 0 0-5.400zM12 5.500v2M12 16.500v2M5.500 12h2M16.500 12h2M7.400 7.400l1.400 1.400M15.200 15.200l1.400 1.400M7.400 16.600l1.400-1.400M15.200 8.800l1.400-1.400'],
    ssd: ['#b9bcc3', '#80848c', 'M6 7.500h12v9H6zM8.500 13.800h4M15.500 13.800h.01'],
    hdd: ['#b9bcc3', '#80848c', 'M7 5.500h10v13H7zM12 7.800a2.900 2.900 0 1 0 0 5.800 2.900 2.900 0 0 0 0-5.800zM9.500 16.200h5'],
    volumes: ['#5eb4ff', '#1b7ff0', 'M6 6.500h12v4.500H6zM6 13h12v4.500H6zM15.500 8.800h.01M15.500 15.300h.01'],
    search: ['#5eb4ff', '#1b7ff0', 'M11 6.300a4.700 4.700 0 1 0 0 9.400 4.700 4.700 0 0 0 0-9.400zM14.500 14.500l3.500 3.500'],
    package: ['#ffb45c', '#f28018', 'M6 9.500h12v8H6zM6 9.500L7.800 6.500h8.400L18 9.500M12 6.500v3M10 12.300h4'],
    folder: ['#7cc7fb', '#3d9fe8', 'M5.500 8V17h13V9h-6.300l-1.500-2H5.500z'],
    file: ['#b9bcc3', '#80848c', 'M8 5.500h5.500L17 9v9.500H8zM13.200 5.700V9.300H17'],
  }

  const uid = $props.id()
  const [top, bottom, stroke, fill] = $derived(ICONS[name])
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
  <defs>
    <linearGradient id={uid} x2="0" y2="1">
      <stop stop-color={top} /><stop offset="1" stop-color={bottom} />
    </linearGradient>
  </defs>
  <rect width="24" height="24" rx="5.6" fill="url(#{uid})" />
  <rect x=".35" y=".35" width="23.3" height="23.3" rx="5.300" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width=".7" />
  {#if fill}<path d={fill} fill="#fff" />{/if}
  {#if stroke}<path d={stroke} fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />{/if}
</svg>

<style>
  svg { flex: none; display: block; }
</style>
