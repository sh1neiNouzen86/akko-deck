#!/usr/bin/env bash
# Sends an instant desktop notification (Mako / SwayNC / Dunst) with live Akko HID telemetry

set -euo pipefail
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:$PATH"

SUMMARY="$(akko-deck hardware --raw | head -n 16)"
if command -v notify-send >/dev/null 2>&1; then
  notify-send -a "Akko Deck" -t 10000 "Akko Live Hardware & LEDs" "$SUMMARY"
else
  printf '%s\n' "$SUMMARY"
fi
