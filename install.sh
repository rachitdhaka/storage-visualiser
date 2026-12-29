#!/usr/bin/env bash
# Installs Storage Visualiser for the current user. Build first: npx tauri build --no-bundle
# To remove it, delete the three files below.
set -euo pipefail
cd "$(dirname "$0")"
id=storage-visualiser
data="${XDG_DATA_HOME:-$HOME/.local/share}"

install -Dm755 "src-tauri/target/release/$id" "$HOME/.local/bin/$id"
install -Dm644 src-tauri/icons/icon.svg "$data/icons/hicolor/scalable/apps/$id.svg"
install -d "$data/applications"
cat > "$data/applications/$id.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Storage Visualiser
GenericName=Disk Usage
Comment=See what is using space on your drives
Exec="$HOME/.local/bin/$id"
Icon=$id
Terminal=false
Categories=System;Filesystem;
Keywords=disk;space;storage;usage;cache;
StartupWMClass=$id
EOF
desktop-file-validate "$data/applications/$id.desktop"
update-desktop-database -q "$data/applications"
echo "Installed Storage Visualiser"
