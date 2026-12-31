#!/bin/sh
set -e
folder="$HOME/.local/bin"
game="$folder/shadow-powers"

if command -v apt-get >/dev/null; then
    sound=libasound2t64
    apt-cache show "$sound" >/dev/null 2>&1 || sound=libasound2
    echo "Installing what the game needs (this may ask for your password)..."
    sudo apt-get install -y curl "$sound" libwayland-client0 libxkbcommon-x11-0 mesa-vulkan-drivers
fi

mkdir -p "$folder" "$HOME/.local/share/applications"
echo "Downloading Shadow Powers..."
curl -fL --retry 3 -o "$game.download" https://github.com/pankajyadav-blitz/shadow-powers/releases/latest/download/ShadowPowers-linux
chmod +x "$game.download"
mv "$game.download" "$game"

cat > "$HOME/.local/share/applications/shadow-powers.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=Shadow Powers
Exec=$game
Categories=Game;
ENTRY

echo "Done. Next time, open Shadow Powers from your apps, or run: $game"
exec "$game"
