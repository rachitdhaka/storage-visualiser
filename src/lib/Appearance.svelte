<script lang="ts">
  type Theme = 'auto' | 'light' | 'dark'
  const THEMES: [Theme, string][] = [['auto', 'Auto'], ['light', 'Light'], ['dark', 'Dark']]

  const systemDark = matchMedia('(prefers-color-scheme: dark)')
  let system = $state(systemDark.matches)
  systemDark.addEventListener('change', (e) => (system = e.matches))

  let theme = $state((localStorage.getItem('theme') as Theme | null) ?? 'auto')
  let glass = $state(Number(localStorage.getItem('glass') ?? 50))

  $effect(() => {
    const root = document.documentElement
    root.dataset.theme = theme === 'auto' ? (system ? 'dark' : 'light') : theme
    root.style.setProperty('--glass', String(glass / 100))
    localStorage.setItem('theme', theme)
    localStorage.setItem('glass', String(glass))
  })
</script>

<button class="open glass" aria-label="Appearance" popovertarget="appearance">
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
    <circle cx="8" cy="8" r="5.700" fill="none" stroke="currentColor" stroke-width="1.300" /><path d="M8 2.300a5.700 5.700 0 0 1 0 11.400z" fill="currentColor" />
  </svg>
</button>

<div id="appearance" popover aria-label="Appearance">
  <h2>Appearance</h2>
  <div class="themes" role="group" aria-label="Theme">
    {#each THEMES as [id, label] (id)}
      <button aria-pressed={theme === id} onclick={() => (theme = id)}>{label}</button>
    {/each}
  </div>
  <label for="glass">Liquid Glass</label>
  <input id="glass" type="range" min="0" max="100" bind:value={glass} style:--at="{glass}%" />
  <div class="ends" aria-hidden="true"><span>Clear</span><span>Tinted</span></div>
</div>

<style>
  .open { display: grid; place-items: center; flex: none; width: 34px; height: 32px; padding: 0; border: 0; border-radius: 99px; }
  .open:hover { background: var(--button-hover); }

  [popover] {
    position: fixed;
    inset: 52px 12px auto auto;
    width: 250px;
    margin: 0;
    padding: 14px 16px;
    border: 0;
    border-radius: 20px;
    background: var(--popover);
    backdrop-filter: blur(40px) saturate(1.8);
    box-shadow: var(--shadow);
    color: var(--text);
  }
  h2, label { display: block; font-size: 13px; font-weight: 600; }
  label { margin-top: 15px; }

  .themes { display: flex; margin-top: 8px; padding: 2px; border-radius: 99px; background: var(--button); }
  .themes button { flex: 1; padding: 4px 0; border: 0; border-radius: 99px; background: none; font-weight: 500; }
  .themes [aria-pressed='true'] { background: var(--accent); color: #fff; }

  input { appearance: none; width: 100%; height: 20px; margin: 6px 0 0; background: none; }
  input::-webkit-slider-runnable-track { height: 5px; border-radius: 3px; background: linear-gradient(to right, var(--accent) var(--at), var(--free) var(--at)); }
  input::-webkit-slider-thumb { appearance: none; width: 26px; height: 17px; margin-top: -6px; border-radius: 99px; background: #fff; box-shadow: 0 0 0 0.5px rgb(0 0 0 / 0.16), 0 1px 4px rgb(0 0 0 / 0.25); }
  .ends { display: flex; justify-content: space-between; font-size: 11px; color: var(--text-2); }
</style>
