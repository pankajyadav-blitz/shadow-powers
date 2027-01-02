#!/bin/sh
set -e
folder="$HOME/.local/bin"
game="$folder/rise-of-fighters"

if command -v apt-get >/dev/null; then
    sound=libasound2t64
    apt-cache show "$sound" >/dev/null 2>&1 || sound=libasound2
    echo "Installing what the game needs (this may ask for your password)..."
    sudo apt-get install -y curl "$sound" libwayland-client0 libxkbcommon-x11-0 mesa-vulkan-drivers
fi

icons="$HOME/.local/share/icons/hicolor/256x256/apps"
entry="$HOME/.local/share/applications/rise-of-fighters.desktop"
mkdir -p "$folder" "$icons" "$HOME/.local/share/applications"
echo "Downloading Rise of Fighters..."
curl -fL --retry 3 -o "$game.download" https://github.com/pankajyadav-blitz/rise-of-fighters/releases/latest/download/RiseOfFighters-linux
chmod +x "$game.download"
mv "$game.download" "$game"

curl -fsSL --retry 3 -o "$icons/rise-of-fighters.png" https://raw.githubusercontent.com/pankajyadav-blitz/rise-of-fighters/main/crates/shadow_powers/icon/icon_256.png || true

cat > "$entry" <<ENTRY
[Desktop Entry]
Type=Application
Name=Rise of Fighters
Exec=$game
Icon=$icons/rise-of-fighters.png
StartupWMClass=rise-of-fighters
Categories=Game;
ENTRY

desktop=$(xdg-user-dir DESKTOP 2>/dev/null || true)
if [ -d "$desktop" ] && [ "$desktop" != "$HOME" ]; then
    cp "$entry" "$desktop/rise-of-fighters.desktop"
    chmod +x "$desktop/rise-of-fighters.desktop"
    gio set "$desktop/rise-of-fighters.desktop" metadata::trusted true 2>/dev/null || true
fi

# The game had another name before version 5.
rm -f "$folder/shadow-powers" "$HOME/.local/share/applications/shadow-powers.desktop" "$icons/shadow-powers.png"
[ -z "$desktop" ] || rm -f "$desktop/shadow-powers.desktop"

echo "Done. Next time, open Rise of Fighters from your apps, or run: $game"
exec "$game"
