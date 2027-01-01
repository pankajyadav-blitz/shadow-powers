#!/bin/sh
# Copies new card pictures into the game: take_cards.sh <folder with fighters_*.webp, portraits_*.webp and so on> <folder "painted" of the menu design>
here=$(dirname "$(readlink -f "$0")")
exec python3 "$here/take_cards.py" "$1" "$2" "$here/../crates/shadow_powers/assets/cards"
