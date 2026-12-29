<script lang="ts">
  import { isTauri } from '@tauri-apps/api/core'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import Appearance from './lib/Appearance.svelte'
  import DiskCard from './lib/DiskCard.svelte'
  import Icon from './lib/Icon.svelte'
  import Sheet, { type SheetContent } from './lib/Sheet.svelte'
  import { drives, load, scan, stop } from './lib/drives.svelte'
  import { CATEGORY, formatAge, formatSize, listOrder, type Category, type CategoryId } from './lib/storage'

  type Page = { name: 'storage'; volumeId?: string } | { name: 'volumes' }

  let history = $state<Page[]>([{ name: 'storage' }])
  let index = $state(0)
  let sheet = $state<SheetContent | null>(null)

  const page = $derived(history[index])
  // Without an id, a page shows the system drive, which is always listed first.
  const drive = $derived(page.name === 'storage' ? (drives.list.find((d) => d.volume.id === page.volumeId) ?? drives.list[0]) : null)
  const report = $derived(drive?.saved?.report ?? null)

  load()
  let now = $state(Date.now())
  setInterval(() => (now = Date.now()), 30_000)

  const desktop = isTauri()
  if (!desktop) document.documentElement.dataset.preview = ''
  const closeWindow = () => desktop && getCurrentWindow().close()

  // The sidebar sits beside the page when there is room, and over it when there is not.
  const roomy = matchMedia('(min-width: 680px)')
  let wide = $state(roomy.matches)
  let sidebar = $state(roomy.matches)
  roomy.addEventListener('change', (e) => { wide = sidebar = e.matches })

  function visit(next: Page) {
    if (JSON.stringify(next) !== JSON.stringify(page)) go(next)
    if (!wide) sidebar = false
  }

  function go(next: Page) {
    history = [...history.slice(0, index + 1), next]
    index = history.length - 1
  }

  const showCategory = (c: Category) =>
    (sheet = { icon: c.id, title: CATEGORY[c.id].name, about: CATEGORY[c.id].about, size: c.size, items: c.items })

  // Read-only in version 1: each button shows what uses the space and changes nothing.
  const recommendations = $derived.by(() => {
    if (!report) return []
    const find = (id: CategoryId) => report.categories.find((c) => c.id === id)
    const personal: CategoryId[] = ['developer', 'documents', 'downloads', 'games', 'music', 'photos', 'videos', 'vms', 'other']
    const large = personal.flatMap((id) => find(id)?.items ?? []).filter((i) => i.size >= 1e9)
    const list: (SheetContent & { button: string })[] = [
      { icon: 'search', title: 'Review Large Files', about: 'See the files and folders over 1 GB, and decide which ones you still need.', size: large.reduce((n, i) => n + i.size, 0), items: large, button: 'Review Files…' },
      { icon: 'caches', title: 'Review Caches', about: 'Apps can download or create these files again. See which ones use the most space.', size: find('caches')?.size ?? 0, items: find('caches')?.items ?? [], button: 'Review Caches…' },
      { icon: 'trash', title: 'Empty Trash', about: 'Files in the Trash still take up space until it is emptied.', size: find('trash')?.size ?? 0, items: find('trash')?.items ?? [], button: 'Review Trash…' },
    ]
    return list.filter((r) => r.size >= 1e6)
  })
</script>

{#snippet chevron(d: string)}
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
    <path {d} fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
  </svg>
{/snippet}

{#snippet place(label: string, detail: string, icon: 'volumes' | 'ssd' | 'hdd', target: Page, current: boolean)}
  <li>
    <button class="place" aria-current={current ? 'page' : undefined} onclick={() => visit(target)}>
      <Icon name={icon} size={24} />
      <span><b>{label}</b><small>{detail}</small></span>
    </button>
  </li>
{/snippet}

<div class="window">
  <div class="lights" role="group" aria-label="Window">
    <button class="close" aria-label="Close" onclick={closeWindow}><svg viewBox="0 0 12 12"><path d="M3.700 3.700l4.600 4.600M8.300 3.700l-4.600 4.600" /></svg></button>
    <button aria-label="Minimise (not available)" disabled></button>
    <button aria-label="Zoom (not available)" disabled></button>
  </div>

  {#if sidebar}
    <nav class={["sidebar", { over: !wide }]} aria-label="Drives">
      <div class="top" data-tauri-drag-region></div>
      <ul>{@render place('All Volumes', `${drives.list.length} drives`, 'volumes', { name: 'volumes' }, page.name === 'volumes')}</ul>
      <h2>Drives</h2>
      <ul>
        {#each drives.list as { volume: v } (v.id)}
          {@render place(v.name, `${formatSize(v.available)} available`, v.kind, { name: 'storage', volumeId: v.id }, drive?.volume.id === v.id)}
        {/each}
      </ul>
    </nav>
    {#if !wide}<button class="scrim" aria-label="Hide sidebar" onclick={() => (sidebar = false)}></button>{/if}
  {/if}

<div class="scroll">
  <div class={["toolbar", { inset: !sidebar || !wide }]} data-tauri-drag-region>
    <button class="tool glass" aria-label="{sidebar ? 'Hide' : 'Show'} sidebar" aria-expanded={sidebar} onclick={() => (sidebar = !sidebar)}>
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.500 3h9A1.500 1.500 0 0 1 14 4.500v7a1.500 1.500 0 0 1-1.500 1.500h-9A1.500 1.500 0 0 1 2 11.500v-7A1.500 1.500 0 0 1 3.500 3zM6.200 3v10" fill="none" stroke="currentColor" stroke-width="1.300" /></svg>
    </button>
    <div class="nav glass">
      <button aria-label="Back" disabled={index === 0} onclick={() => index--}>{@render chevron('M10 3L5 8l5 5')}</button>
      <button aria-label="Forward" disabled={index === history.length - 1} onclick={() => index++}>{@render chevron('M6 3l5 5-5 5')}</button>
    </div>
    <h1 data-tauri-drag-region>{page.name === 'storage' ? 'Storage' : 'All Volumes'}</h1>
    {#if !desktop}<span class="sample">Sample data</span>{/if}
    {#if drive?.scanning}
      <div class="scan glass" role="status">
        <progress max="1" value={drive.scanning.done} aria-label="Scanning {drive.volume.name}"></progress>
        <span>{drive.scanning.files.toLocaleString('en')} files</span>
        <button aria-label="Stop scanning" onclick={() => stop(drive)}><svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 2l6 6M8 2L2 8" stroke="currentColor" stroke-width="1.600" stroke-linecap="round" /></svg></button>
      </div>
    {:else if drive}
      <button class="tool glass" aria-label="Scan {drive.volume.name} again" title="Scan again" onclick={() => scan(drive)}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M13.300 8A5.300 5.300 0 1 1 11.500 4M11.800 1.600v2.700H9.100" fill="none" stroke="currentColor" stroke-width="1.400" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    {/if}
    <Appearance />
  </div>

  <main>
    {#if drives.error}
      <p class="card notice" role="alert">{drives.error}</p>
    {:else if drive}
      {#if drive.error}<p class="card notice" role="alert">{drive.error}</p>{/if}
      {#key drive.volume.id}
        <!-- The totals come from the same moment as the categories, so that they add up. -->
        <DiskCard volume={report ?? drive.volume} {report} onselect={showCategory}>
          {#snippet action()}
            <button class="btn" onclick={() => go({ name: 'volumes' })}>All Volumes…</button>
          {/snippet}
        </DiskCard>
      {/key}

      {#if recommendations.length}
        <h2 class="heading">Recommendations</h2>
        <ul class="card rows recs">
          {#each recommendations as r (r.title)}
            <li>
              <Icon name={r.icon} size={28} />
              <div class="text"><h3>{r.title}</h3><p>{r.about}</p></div>
              <button class="btn" onclick={() => (sheet = r)}>{r.button}</button>
            </li>
          {/each}
        </ul>
      {/if}

      {#if report}
      <ul class="card rows cats" aria-label="Categories">
        {#each listOrder(report) as c (c.id)}
          <li>
            <Icon name={c.id} />
            <span class="label">{CATEGORY[c.id].name}</span>
            <span class="size">{formatSize(c.size)}</span>
            <button class="info" aria-label="Show details for {CATEGORY[c.id].name}" onclick={() => showCategory(c)}>
              <svg width="17" height="17" viewBox="0 0 17 17" aria-hidden="true">
                <circle cx="8.5" cy="8.500" r="7.600" fill="none" stroke="currentColor" stroke-width="1.1" />
                <circle cx="8.5" cy="5.100" r=".95" fill="currentColor" />
                <path d="M7.200 7.500h1.500v4.300M6.900 11.900h3.500" fill="none" stroke="currentColor" stroke-width="1.100" stroke-linecap="round" />
              </svg>
            </button>
          </li>
        {/each}
      </ul>
      <p class="footnote">
        {report.files.toLocaleString('en')} files, scanned {formatAge(drive.saved!.scanned_at, now)}.
        {#if report.unreadable.count > 1}
          {report.unreadable.count} folders need administrator access and count towards System &amp; Snapshots.
        {/if}
      </p>
      {/if}
    {:else if page.name === 'volumes'}
      <ul class="card rows vols">
        {#each drives.list as { volume: v } (v.id)}
          <li>
            <Icon name={v.kind} size={32} />
            <div class="text"><h3>{v.name}</h3><p>{v.detail}</p></div>
            <div class="meter">
              <span class="size">{formatSize(v.available)} available of {formatSize(v.total)}</span>
              <div class="track"><div style:width="{(v.used / v.total) * 100}%"></div></div>
            </div>
            <button class="btn" aria-label="Show {v.name}" onclick={() => go({ name: 'storage', volumeId: v.id })}>Show</button>
          </li>
        {/each}
      </ul>
    {/if}
  </main>
</div>
</div>

{#if sheet}<Sheet content={sheet} onclose={() => (sheet = null)} />{/if}

<style>
  .window { position: relative; display: flex; height: 100%; overflow: hidden; }

  .lights { position: absolute; top: 19px; left: 18px; z-index: 20; display: flex; gap: 8px; }
  .lights button { display: grid; place-items: center; width: 13px; height: 13px; padding: 0; border: 0; border-radius: 50%; background: var(--button-active); box-shadow: inset 0 0 0 0.5px rgb(0 0 0 / 0.18); }
  .lights .close { background: #ff5f57; }
  .lights svg { width: 12px; opacity: 0; }
  .lights:hover svg, .lights :focus-visible svg { opacity: 1; }
  .lights path { stroke: rgb(0 0 0 / 0.6); stroke-width: 1.300; stroke-linecap: round; }

  .sidebar { flex: none; width: 222px; padding: 0 10px 12px; overflow-y: auto; background: var(--sidebar); backdrop-filter: blur(40px) saturate(1.8); border-right: 1px solid var(--line); }
  .sidebar.over { position: absolute; inset: 0 auto 0 0; z-index: 11; background: var(--popover); }
  .scrim { position: absolute; inset: 0; z-index: 10; border: 0; background: rgb(0 0 0 / 0.18); }
  .top { height: 54px; }
  .sidebar h2 { margin: 16px 8px 5px; font-size: 11px; font-weight: 600; color: var(--text-2); }
  .place { display: flex; align-items: center; gap: 9px; width: 100%; padding: 6px 8px; border: 0; border-radius: 10px; background: none; text-align: left; }
  .place:hover { background: var(--line); }
  .place span { display: grid; min-width: 0; line-height: 1.25; }
  .place b { font-weight: 500; }
  .place small { font-size: 11px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .place[aria-current] { background: var(--accent); color: #fff; }
  .place[aria-current] small { color: rgb(255 255 255 / 0.88); }

  .scroll { flex: 1; min-width: 0; overflow-y: auto; background: var(--window); scrollbar-width: thin; scrollbar-color: var(--button) transparent; }

  .toolbar {
    position: sticky;
    top: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 52px;
    padding: 0 14px;
    background: var(--toolbar);
    backdrop-filter: blur(24px) saturate(1.8);
  }
  .toolbar.inset { padding-left: 90px; }
  h1 { flex: 1; min-width: 0; margin-left: 2px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; font-weight: 650; }

  .tool { display: grid; place-items: center; flex: none; width: 34px; height: 32px; padding: 0; border: 0; border-radius: 99px; }
  .tool:hover { background: var(--button-hover); }
  .nav { display: flex; flex: none; border-radius: 99px; }
  .nav button { position: relative; display: grid; place-items: center; width: 34px; height: 32px; padding: 0; border: 0; border-radius: 99px; background: none; }
  .nav button + button::before { content: ''; position: absolute; left: 0; height: 16px; width: 1px; background: var(--line); }
  .nav button:disabled { color: color-mix(in srgb, var(--text) 32%, transparent); }
  .nav button:not(:disabled):hover { background: var(--line); }

  .sample { flex: none; padding: 3px 9px; border-radius: 99px; background: var(--button); color: var(--text-2); font-size: 11px; }
  .scan { display: flex; flex: none; align-items: center; gap: 8px; height: 32px; padding: 0 5px 0 13px; border-radius: 99px; font-size: 11px; font-variant-numeric: tabular-nums; }
  .scan button { display: grid; place-items: center; width: 22px; height: 22px; padding: 0; border: 0; border-radius: 50%; background: var(--button); }
  .scan button:hover { background: var(--button-hover); }
  progress { appearance: none; width: 64px; height: 5px; border: 0; border-radius: 3px; background: var(--free); overflow: hidden; }
  progress::-webkit-progress-bar { background: var(--free); }
  progress::-webkit-progress-value { background: var(--accent); transition: width 0.15s linear; }
  @media (max-width: 460px) {
    .sample, .scan span { display: none; }
    .scan { padding-left: 9px; }
    progress { width: 24px; }
  }

  main { max-width: 720px; margin: 0 auto; padding: 8px 20px 24px; }
  .heading { margin: 26px 0 9px 14px; font-size: 13px; font-weight: 650; }

  .rows { padding: 0 14px; }
  .rows li { display: flex; align-items: center; gap: 10px; }
  .rows li + li { border-top: 1px solid var(--line); }
  .rows h3 { font-size: 13px; font-weight: 500; }
  .rows p { font-size: 11px; color: var(--text-2); text-wrap: pretty; }
  .text { flex: 1; min-width: 0; }

  .recs li { align-items: flex-start; padding: 10px 0; }
  .recs .text { max-width: 340px; margin-right: auto; }

  .cats { margin-top: 12px; }
  .cats li { height: 41px; }
  .label { flex: 1; font-weight: 450; }
  .info { display: grid; place-items: center; width: 25px; height: 25px; margin-right: -4px; padding: 0; border: 0; border-radius: 50%; background: none; color: var(--text-2); }
  .info:hover { color: var(--text); background: var(--line); }

  .footnote { margin: 10px 14px 0; font-size: 11px; color: var(--text-2); text-wrap: pretty; }
  .notice { margin-bottom: 12px; padding: 11px 14px; user-select: text; }

  .vols li { padding: 11px 0; }
  .meter { flex: 0 1 210px; font-size: 11px; text-align: right; }
  .track { height: 5px; margin-top: 5px; border-radius: 3px; background: var(--free); overflow: hidden; }
  .track div { height: 100%; border-radius: 3px; background: var(--accent); }
</style>
