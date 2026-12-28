#!/usr/bin/env bash
# SwiftBar / xbar macOS menu bar plugin for Akko Deck (refreshes every 30s)
# Drop this file into your SwiftBar plugins folder and `chmod +x akko-deck.30s.sh`

export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

if ! command -v akko-deck >/dev/null 2>&1; then
  echo "⌨ Akko (?)"
  echo "---"
  echo "akko-deck binary not found in PATH"
  exit 0
fi

akko-deck hardware --swiftbar
