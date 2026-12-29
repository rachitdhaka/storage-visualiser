<script lang="ts">
  import { CATEGORY, barOrder, formatSize, type Category, type Report, type Volume } from './storage'
  import type { Snippet } from 'svelte'

  let { volume, report, onselect, action }: {
    volume: Volume
    /** Missing until the first scan has finished. */
    report: Report | null
    onselect: (c: Category) => void
    action?: Snippet
  } = $props()

  const LEGEND_MAX = 8
  const segments = $derived(report ? barOrder(report) : [])
  // Categories big enough to see get a legend entry; all of them have a tooltip and a list row.
  const legend = $derived(segments.filter((c) => c.size >= volume.used * 0.03).slice(0, LEGEND_MAX))

  let tip = $state<{ category: Category; x: number } | null>(null)

  function show(e: Event, category: Category) {
    const el = e.currentTarget as HTMLElement
    const width = el.parentElement!.clientWidth
    const x = el.offsetLeft + el.offsetWidth / 2
    tip = { category, x: Math.min(Math.max(x, 80), width - 80) }
  }
</script>

<section class="card disk" aria-label={volume.name}>
  <header>
    <h2>{volume.name}</h2>
    <span class="size">{formatSize(volume.used)} of {formatSize(volume.total)} used</span>
    {@render action?.()}
  </header>

  <div class="wrap">
    <div class="bar">
      {#each segments as c (c.id)}
        <button
          class="seg"
          style:flex-grow={c.size / volume.total}
          style:--fill="var({CATEGORY[c.id].color})"
          aria-label="{CATEGORY[c.id].name}, {formatSize(c.size)}"
          onclick={() => onselect(c)}
          onpointerenter={(e) => show(e, c)}
          onpointerleave={() => (tip = null)}
          onfocus={(e) => show(e, c)}
          onblur={() => (tip = null)}
        ></button>
      {:else}
        <div class="pending" style:flex-grow={volume.used / volume.total}></div>
      {/each}
      <div class="free" style:flex-grow={(volume.total - volume.used) / volume.total} title="Available">
        <span>{formatSize(volume.available)}</span>
      </div>
    </div>
    {#if tip}
      <div class="tip" style:left="{tip.x}px" aria-hidden="true">
        <i style:background="var({CATEGORY[tip.category.id].color})"></i>
        {CATEGORY[tip.category.id].name}
        <b>{formatSize(tip.category.size)}</b>
      </div>
    {/if}
  </div>

  <ul class="legend">
    {#each legend as c (c.id)}
      <li><i style:background="var({CATEGORY[c.id].color})"></i>{CATEGORY[c.id].name}</li>
    {:else}
      <li>Finding out what is using space…</li>
    {/each}
  </ul>
</section>

<style>
  .disk { padding: 13px 14px; }
  header { display: flex; align-items: center; gap: 10px; min-height: 27px; margin-bottom: 8px; }
  h2 { flex: 1; font-size: 13px; font-weight: 500; }
  .size { font-size: 13px; }
  @media (max-width: 460px) {
    header { flex-wrap: wrap; gap: 2px 10px; }
    h2 { flex: 1 0 60%; }
    header .size { order: 1; flex: 1 0 100%; }
  }

  .wrap { position: relative; }
  .bar {
    display: flex;
    gap: 1px;
    height: 24px;
    border-radius: 7px;
    overflow: hidden;
    transform-origin: left;
    animation: fill 0.7s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes fill { from { clip-path: inset(0 100% 0 0); } to { clip-path: inset(0); } }

  .seg { flex: 0 0 0; min-width: 2px; padding: 0; border: 0; border-radius: 0; background: var(--fill); }
  .seg:hover, .seg:focus-visible { filter: brightness(1.12); }
  .seg:focus-visible { outline: 2px solid var(--text); outline-offset: -2px; }

  .pending {
    flex: 0 0 0;
    background: linear-gradient(90deg, var(--c-gray) 30%, var(--c-gray-2) 50%, var(--c-gray) 70%) 0 / 200% 100%;
    animation: shimmer 1.6s linear infinite;
  }
  @keyframes shimmer { from { background-position: 100% 0; } to { background-position: -100% 0; } }

  .free {
    flex: 0 1 0;
    min-width: 0;
    display: grid;
    place-items: center;
    overflow: hidden;
    background: var(--free);
    color: var(--free-text);
    font-size: 11px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .tip {
    position: absolute;
    bottom: calc(100% + 6px);
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 9px;
    border-radius: 99px;
    background: var(--popover);
    backdrop-filter: blur(24px) saturate(1.8);
    box-shadow: var(--glass-edge), 0 6px 20px rgb(0 0 0 / 0.2);
    font-size: 11px;
    white-space: nowrap;
    pointer-events: none;
    z-index: 2;
  }
  .tip b { font-weight: 600; font-variant-numeric: tabular-nums; }

  .legend { display: flex; flex-wrap: wrap; gap: 3px 11px; margin-top: 8px; font-size: 11px; color: var(--text-2); }
  .legend li { display: flex; align-items: center; gap: 5px; }
  i { width: 7px; height: 7px; border-radius: 50%; flex: none; }
</style>
