#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

echo "Building akko-deck release binary for Linux / Omarchy / Hyprland..."
cargo build --release -p akko-cli

BIN_DIR="${HOME}/.local/bin"
HYPR_DIR="${HOME}/.config/hypr"
mkdir -p "$BIN_DIR" "$HYPR_DIR"

cp target/release/akko-deck "$BIN_DIR/akko-deck"
cp plugins/omarchy-hyprland/omarchy/akko-deck-launch-tui.sh "$BIN_DIR/akko-deck-launch-tui.sh"
cp plugins/omarchy-hyprland/omarchy/akko-deck-menu.sh "$BIN_DIR/akko-deck-menu.sh"
cp plugins/omarchy-hyprland/omarchy/akko-deck-notify.sh "$BIN_DIR/akko-deck-notify.sh"
chmod +x "$BIN_DIR/akko-deck" "$BIN_DIR/akko-deck-launch-tui.sh" "$BIN_DIR/akko-deck-menu.sh" "$BIN_DIR/akko-deck-notify.sh"

cp plugins/omarchy-hyprland/hyprland/akko-deck.conf "$HYPR_DIR/akko-deck.conf"

echo ""
echo "Installed Akko Deck binaries & Hyprland config!"
echo "Next steps:"
echo "  1. Add to ~/.config/hypr/hyprland.conf (or Omarchy ~/.config/hypr/bindings.conf):"
echo "       source = ~/.config/hypr/akko-deck.conf"
echo "  2. Install udev rule for non-root live VID 0x3151 HID telemetry:"
echo "       sudo cp plugins/omarchy-hyprland/udev/99-akko-hid.rules /etc/udev/rules.d/"
echo "       sudo udevadm control --reload-rules && sudo udevadm trigger"
echo "  3. Optional Waybar module: merge plugins/omarchy-hyprland/waybar/akko-deck.jsonc"
echo "  4. Optional Walker plugin: append plugins/omarchy-hyprland/omarchy/walker-akko-deck.toml to ~/.config/walker/config.toml"
echo ""
echo "Hotkeys once sourced:"
echo "  Super + Shift + A  -> Floating interactive Akko Deck TUI (all shortcuts, 23 LEDs, live HID)"
echo "  Super + Alt   + A  -> Instant Walker/Fuzzel/Wofi/Rofi query menu"
echo "  Super + Ctrl  + A  -> Live Akko battery/LED notification"
