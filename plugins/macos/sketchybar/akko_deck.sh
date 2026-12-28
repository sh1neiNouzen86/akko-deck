#!/usr/bin/env bash
# SketchyBar macOS item script for Akko Deck
# Example sketchybarrc:
#   sketchybar --add item akko_deck right \
#     --set akko_deck update_freq=30 script="~/.config/sketchybar/plugins/akko_deck.sh" \
#     click_script="open -a Terminal --args akko-deck"

export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
JSON=$(akko-deck hardware --waybar 2>/dev/null || echo '{"text":"⌨ Akko"}')
LABEL=$(printf '%s' "$JSON" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("text","⌨ Akko"))' 2>/dev/null || echo "⌨ Akko")
sketchybar --set "$NAME" label="$LABEL"
