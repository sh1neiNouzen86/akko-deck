#!/usr/bin/env bash
# Omarchy / Hyprland searchable menu plugin for Akko Deck
# Auto-detects Walker (Omarchy default), Fuzzel, Wofi, Rofi, or fzf.
# Shows EVERY shortcut, LED effect, indicator blink, battery code, and HID opcode (zero hiding).

set -euo pipefail
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:$PATH"

ENTRIES="$(akko-deck list --format walker)"

if command -v walker >/dev/null 2>&1; then
  PICK="$(printf '%s\n' "$ENTRIES" | walker --dmenu -p "Akko Firmware Shortcuts & LEDs >" || true)"
elif command -v fuzzel >/dev/null 2>&1; then
  PICK="$(printf '%s\n' "$ENTRIES" | fuzzel --dmenu --width=110 --lines=24 -p "Akko > " || true)"
elif command -v wofi >/dev/null 2>&1; then
  PICK="$(printf '%s\n' "$ENTRIES" | wofi --dmenu --width=1000 --height=650 -p "Akko Firmware Shortcuts" || true)"
elif command -v rofi >/dev/null 2>&1; then
  PICK="$(printf '%s\n' "$ENTRIES" | rofi -dmenu -i -p "Akko" -theme-str 'window {width: 75%;}' || true)"
else
  PICK="$(printf '%s\n' "$ENTRIES" | fzf --prompt="Akko > " || true)"
fi

if [[ -n "$PICK" ]]; then
  if command -v wl-copy >/dev/null 2>&1; then
    printf '%s' "$PICK" | wl-copy
  fi
  if command -v notify-send >/dev/null 2>&1; then
    notify-send -a "Akko Deck" -t 9000 "Akko Shortcut (Copied)" "$PICK"
  fi
fi
