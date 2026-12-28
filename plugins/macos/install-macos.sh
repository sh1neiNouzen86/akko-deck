#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

echo "Building akko-deck release binary for macOS..."
cargo build --release -p akko-cli

INSTALL_DIR="${HOME}/.local/bin"
mkdir -p "$INSTALL_DIR"
cp target/release/akko-deck "$INSTALL_DIR/akko-deck"
chmod +x "$INSTALL_DIR/akko-deck"

echo "Installed: $INSTALL_DIR/akko-deck"
echo ""
echo "Optional integrations:"
echo "  1. SwiftBar menu bar: cp plugins/macos/swiftbar/akko-deck.30s.sh ~/Library/Application\\ Support/SwiftBar/Plugins/ && chmod +x ..."
echo "  2. Raycast extension: cd plugins/macos/raycast && npm install && npm run dev"
echo "  3. SketchyBar widget: cp plugins/macos/sketchybar/akko_deck.sh ~/.config/sketchybar/plugins/"
echo "  4. Interactive TUI  : akko-deck"
