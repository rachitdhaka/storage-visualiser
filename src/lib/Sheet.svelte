<script lang="ts">
  import Icon from './Icon.svelte'
  import { formatSize, shortPath, type Item } from './storage'
  import type { ComponentProps } from 'svelte'

  export interface SheetContent {
    icon: ComponentProps<typeof Icon>['name']
    title: string
    about: string
    size: number
    items: Item[]
  }
  let { content, onclose }: { content: SheetContent; onclose: () => void } = $props()

  const items = $derived([...content.items].sort((a, b) => b.size - a.size))
  const open = (node: HTMLDialogElement) => node.showModal()
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  {@attach open}
  aria-labelledby="sheet-title"
  {onclose}
  onclick={(e) => e.target === e.currentTarget && e.currentTarget.close()}
>
  <div class="body">
    <header>
      <Icon name={content.icon} size={36} />
      <div>
        <h2 id="sheet-title">{content.title}</h2>
        <p>{content.about}</p>
      </div>
      <span class="size">{formatSize(content.size)}</span>
    </header>

    <h3>{items.length ? 'Largest items' : 'No single item stands out'}</h3>
    <ul>
      {#each items as item (item.path)}
        <li>
          <Icon name={item.folder ? 'folder' : 'file'} />
          <div class="name"><span>{item.name}</span><small title={item.path}>{shortPath(item.path)}</small></div>
          <span class="size">{formatSize(item.size)}</span>
        </li>
      {/each}
    </ul>

    <form method="dialog"><button class="btn primary">Done</button></form>
  </div>
</dialog>

<style>
  dialog {
    width: min(480px, calc(100vw - 40px));
    max-height: calc(100vh - 60px);
    padding: 0;
    border: 0;
    border-radius: 24px;
    background: var(--popover);
    backdrop-filter: blur(40px) saturate(1.8);
    color: var(--text);
    box-shadow: var(--shadow);
    animation: rise 0.22s cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  dialog::backdrop { background: rgb(0 0 0 / 0.22); animation: fade 0.2s; }
  @keyframes rise { from { opacity: 0; transform: scale(0.96); } }
  @keyframes fade { from { opacity: 0; } }

  .body { display: flex; flex-direction: column; max-height: calc(100vh - 60px); padding: 20px; }
  header { display: flex; align-items: center; gap: 12px; }
  header div { flex: 1; min-width: 0; }
  h2 { font-size: 15px; font-weight: 600; }
  p { font-size: 11px; color: var(--text-2); }
  h3 { margin: 18px 0 7px 2px; font-size: 11px; font-weight: 600; color: var(--text-2); }
  ul { overflow-y: auto; border-radius: 14px; background: var(--sheet-card); }
  li { display: flex; align-items: center; gap: 10px; padding: 8px 12px; }
  li + li { box-shadow: inset 0 1px var(--line); }
  .name { flex: 1; min-width: 0; display: grid; }
  .name > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { font-size: 11px; color: var(--text-2); }
  form { display: flex; justify-content: flex-end; margin-top: 16px; }
  form .btn { min-width: 72px; }
</style>
