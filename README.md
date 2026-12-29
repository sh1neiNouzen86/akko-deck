# ⌨ Akko Deck

**Complete Akko / MonsGeek keyboard firmware shortcut explorer, LED & indicator decoder, and live USB/2.4GHz HID telemetry toolkit for Windows, macOS, Omarchy, and Hyprland — zero hiding.**

---

## What's Included (Nothing Hidden)

- **12 Complete Firmware Categories**:
  1. Connectivity & Wireless (`Fn+E/R/T` BT 1–3, `Fn+Y` 2.4GHz, `Fn+U` USB-C, hidden physical switches under CapsLock/rear)
  2. Main Backlight & RGB (`Fn+L`, `Fn+↑/↓`, `Fn+-/=`, `Fn+←/→`, `Fn+\`, `Fn+Del`, bank keys `Home/PgUp/End/PgDn`)
  3. **All 23 Main RGB Lighting Effects** + **6 Side / Underglow RGB Modes** + **9 Onboard Color Presets**
  4. **Every Indicator LED & Blink Pattern** (Fast/Slow BT & 2.4G blinks, Charging Red/Green, Low Battery Red, CapsLock/WinLock white, 3x limit/OS/reset flashes, Custom RGB recording blink)
  5. OS Modes & System Layers (`Fn+Q` Win/Linux, `Fn+O` macOS, Mac native F1–F12, 60%/65% F-row & tilde layer)
  6. Media, Volume & System Apps (`Fn+F1..F8`, `Fn+M`, `Fn+<`, `Fn+>`, `Fn+C`, `Fn+P`, `Fn+I`)
  7. Hardware Locks & Resets (`Fn+Left Win` WinLock, `Fn+W` WASD↔Arrows, `Fn+Right Ctrl` Menu/APP, Factory Reset combos, NKRO/6KRO)
  8. Rotary Knob & TFT LCD Screen controls (5075B Plus, M1W, MOD 007B, 5098B, Jin01)
  9. Magnetic / Hall-Effect / Gaming Firmware (Rapid Trigger profiles, DKS, SOCD/Snap-Tap, Mod-Tap, TGL, Calibration, Polling Rate & Debounce)
  10. Onboard Profiles (1–4), Per-Key Custom RGB Recording (`Fn+~`), and Macros
  11. Power, Battery & Sleep (`Fn+Spacebar` Spacebar color bar + `1–0` key bar, 2-stage sleep timers)
  12. **Full RongYuan `VID 0x3151` Vendor HID Protocol Reference** (every GET/SET opcode, Bit7/Bit8 checksums, raw hex frame inspector)
- **Live USB / 2.4GHz Hardware Probing & LED Control (`VID 0x3151`)**:
  - Auto-detects connected Akko / MonsGeek wired & 2.4GHz keyboards (including `3151:5006` Akko Air 01 / Tri-Mode 2.4G dongle).
  - Probes live firmware version (`0x8F`), battery % (`0xF7`), active profile (`0x84`), LED on/off (`0x85`), debounce (`0x86`), main LED state (`0x87`), side LED (`0x88`), KB options (`0x89`), polling rate (`0x83`), sleep timers (`0x91`), and dumps raw TX/RX hex frames.
  - Optional live LED switching (`akko-deck led-set` or press `Enter`/`a` in TUI or `Apply LED Live` in Win32 GUI).

---

## Platform Apps & Plugins

| Platform | App / Plugin | Location |
| :--- | :--- | :--- |
| **All OS (Win/Mac/Linux)** | `akko-deck` CLI + 5-tab interactive TUI | `crates/akko-cli` |
| **Windows** | Native Direct2D [`kuro-ui`](https://github.com/sh1neiNouzen86/kuro-ui) Win10 Fluent Acrylic GUI + System Tray + Global Hotkey (`Ctrl+Alt+K`) | `crates/akko-win` (`akko-deck-win.exe`) |
| **Windows** | Flow Launcher plugin (`akko <query>`, `akko hw`) | `plugins/windows/flow-launcher/` |
| **macOS** | Raycast Extension (`Search Akko Shortcuts & LEDs`, `Akko Live Hardware & LED Control`) | `plugins/macos/raycast/` |
| **macOS** | SwiftBar / xbar Menu Bar Plugin (live battery + shortcuts + LED switcher) | `plugins/macos/swiftbar/akko-deck.30s.sh` |
| **macOS** | SketchyBar Status Item | `plugins/macos/sketchybar/akko_deck.sh` |
| **Omarchy / Hyprland** | Hyprland Drop-In Keybinds & Floating TUI Overlay (`Super+Shift+A`, `Super+Alt+A`, `Super+Ctrl+A`) | `plugins/omarchy-hyprland/hyprland/akko-deck.conf` |
| **Omarchy / Hyprland** | Walker / Fuzzel / Wofi / Rofi Searchable Menu + Walker Provider | `plugins/omarchy-hyprland/omarchy/` |
| **Omarchy / Hyprland** | Waybar JSON Module + Tooltip + CSS | `plugins/omarchy-hyprland/waybar/` |
| **Arch / Linux** | Non-root `VID 0x3151` / `0x320F` udev rules | `plugins/omarchy-hyprland/udev/99-akko-hid.rules` |

---

## Quick Start

### Build Everything (Rust)
```bash
cargo build --release --workspace
cargo test --workspace
```

### CLI & TUI Examples
```bash
# Full interactive 5-tab TUI dashboard (zero hiding)
akko-deck

# Fuzzy query anything (keys, LEDs, indicators, opcodes)
akko-deck query bluetooth
akko-deck query side led
akko-deck query wasd
akko-deck query --category main-led --format table

# Dump EVERYTHING without hiding
akko-deck list
akko-deck leds
akko-deck indicators
akko-deck models
akko-deck protocol

# Live hardware telemetry + raw HID TX/RX hex frames
akko-deck hardware --raw
akko-deck hardware --waybar
akko-deck hardware --swiftbar

# Live LED switch over HID 0x07
akko-deck led-set --mode 4 --brightness 4 --speed 2 --dazzle
akko-deck led-set --mode 1 --brightness 4 --rgb 00E5FF
```

### Platform Installers
- **Windows**: `.\plugins\windows\install-windows.ps1 -BuildRelease -InstallFlowPlugin`
- **macOS**: `./plugins/macos/install-macos.sh`
- **Omarchy / Hyprland**: `./plugins/omarchy-hyprland/install-omarchy.sh`

## Releases and Updates

- **Downloads**: [GitHub Releases](https://github.com/sh1neiNouzen86/akko-deck/releases): Windows MSI and portable ZIP; Linux and macOS CLI/TUI archives.
- **Versioning**: SemVer, sourced from `Cargo.toml`. Release with `.\scripts\bump.ps1 X.Y.Z`, commit, then push the tag `vX.Y.Z`.
- **Signing**: Windows binaries and MSI are Authenticode-signed and timestamped with the self-signed certificate in `packaging/codesign.cer` (SmartScreen may warn). macOS binaries are ad-hoc signed, not notarized. Every release has a signed `SHA256SUMS`.
- **Auto-update**: the GUI and TUI install newer signed releases automatically. Control it with `akko-deck auto-update on|off|status`; update manually with `akko-deck update`.
