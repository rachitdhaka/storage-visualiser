# Storage Visualiser

A macOS-style storage viewer for Linux. It shows what is using space on each drive, sorted into categories such as Applications, Caches, Photos and Videos.

It only reads your drives. It never changes or deletes your files.

## Features

- Used and available space for every mounted drive, with repeated mounts counted once
- Categories based on folders, file types and installed Pacman packages
- The largest files and folders in each category
- Real disk use on Btrfs, including compression and shared data
- Live progress, and saved results for the next launch
- Light and dark mode, with a Liquid Glass slider

## Requirements

Built and tested on Omarchy (Arch Linux with Hyprland). You need Rust, Node.js and `webkit2gtk-4.1`:

```bash
sudo pacman -S --needed webkit2gtk-4.1
```

## Build and install

```bash
npm install
npx tauri build --no-bundle
./install.sh
```

`install.sh` adds the app, its icon and a launcher entry for the current user only.

### Hyprland on Omarchy

To open it as a floating window without Omarchy's title bar, add this to `~/.config/hypr/hyprland.lua`:

```lua
o.window("^storage-visualiser$", { float = true })
o.window("^storage-visualiser$", { center = true })
o.window("^storage-visualiser$", { size = { 880, 800 } })
o.window("^storage-visualiser$", { suppress_event = "maximize fullscreen" })
o.window("^storage-visualiser$", { rounding = 16 })
if hl.plugin.hyprbars then
  o.window("^storage-visualiser$", { ["hyprbars:no_bar"] = true })
end
```

## Command line

The scanner also works on its own:

```bash
cd scanner
cargo run --release -- --help
```

## Development

| Folder | Contents |
|---|---|
| `src` | The window, in Svelte and CSS |
| `src-tauri` | The desktop app, in Rust with Tauri |
| `scanner` | The disk scanner, in Rust |

- `npm run dev` opens the page in a browser with sample data.
- `npm run check` checks the types.
- `cargo test` in `scanner` runs the scanner's tests.

## Known limits

- Folders that need administrator access are counted under System & Snapshots.
- Everything in `~/.cache` counts as Caches, even if you keep project files there. Check before deleting anything.
- Sizes on Btrfs are close estimates, because compressed sizes are not fully visible without root.

## Credits

Uses the [Inter](https://rsms.me/inter/) font, under the SIL Open Font License. Not affiliated with Apple.
