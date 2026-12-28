#!/usr/bin/env bash
# Launches the interactive Akko Deck TUI in a floating Hyprland terminal window
# Supports Ghostty (Omarchy default), Kitty, WezTerm, Alacritty, and Foot.

set -euo pipefail
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:$PATH"

if command -v ghostty >/dev/null 2>&1; then
  exec ghostty --class=akko-deck-tui --title="Akko Deck — Firmware Shortcuts & LEDs" -e akko-deck
elif command -v kitty >/dev/null 2>&1; then
  exec kitty --class akko-deck-tui --title "Akko Deck — Firmware Shortcuts & LEDs" akko-deck
elif command -v wezterm >/dev/null 2>&1; then
  exec wezterm start --class akko-deck-tui -- akko-deck
elif command -v alacritty >/dev/null 2>&1; then
  exec alacritty --class akko-deck-tui --title "Akko Deck — Firmware Shortcuts & LEDs" -e akko-deck
elif command -v foot >/dev/null 2>&1; then
  exec foot --app-id akko-deck-tui --title "Akko Deck — Firmware Shortcuts & LEDs" akko-deck
else
  exec "${TERMINAL:-xterm}" -e akko-deck
fi
