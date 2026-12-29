mod tui;
mod update;

use akko_core::{
    all_battery_levels, all_color_presets, all_indicators, all_led_effects, all_models,
    all_protocol_opcodes, all_side_led_effects, format_output, probe_connected_device,
    query_shortcuts, set_main_led, Category, HidProbeReport, OsScope, OutputFormat, QueryFilter,
};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "akko-deck",
    version,
    about = "Complete Akko / MonsGeek firmware shortcut explorer, LED & indicator guide, and live VID 0x3151 HID tool (Windows / macOS / Omarchy / Hyprland)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Check for and install a newer signed release
    Update {
        /// Only report whether an update exists
        #[arg(long)]
        check: bool,
    },
    /// Show or change automatic updates for the GUI and TUI
    AutoUpdate {
        #[arg(value_parser = ["on", "off", "status"], default_value = "status")]
        state: String,
    },
    /// Launch full-screen interactive TUI dashboard (default when run without arguments)
    Tui {
        /// Initial search filter
        #[arg(short, long)]
        query: Option<String>,
    },
    /// Query shortcuts, LED effects, indicators, and battery codes with fuzzy matching
    Query {
        /// Search terms (e.g. "bluetooth", "side led", "battery", "wasd", "0x87")
        terms: Vec<String>,
        /// Filter by category (connectivity, main-led, side-led, indicators, os-layers, media-apps, hardware-toggles, knob-screen, hall-effect, profiles-macros, power-battery, vendor-protocol)
        #[arg(short, long)]
        category: Option<String>,
        /// Filter by model (e.g. air-01, 5075, 3068, m1w, mod007, mu01, fun60)
        #[arg(short, long)]
        model: Option<String>,
        /// Filter by OS (all, windows, mac, linux, firmware)
        #[arg(short, long)]
        os: Option<String>,
        /// Output format: full, table, json, markdown, rofi, walker, flow, raycast, plain
        #[arg(short, long, default_value = "full")]
        format: String,
        /// Include LED effects, indicators, and battery color bar even when query is empty
        #[arg(short, long)]
        all: bool,
    },
    /// Show EVERY shortcut, LED effect, indicator, and protocol detail (zero hiding)
    List {
        /// Optional category filter
        #[arg(short, long)]
        category: Option<String>,
        /// Output format: full, table, json, markdown, rofi, walker, flow, raycast, plain
        #[arg(short, long, default_value = "full")]
        format: String,
    },
    /// Show all 23 main RGB lighting effects, side LED modes, and onboard color presets
    Leds {
        #[arg(long)]
        json: bool,
    },
    /// Show every LED indicator state, blink pattern, and battery level color chart
    Indicators {
        #[arg(long)]
        json: bool,
    },
    /// Show supported Akko / MonsGeek keyboard models, hidden switch positions, and reset combos
    Models {
        #[arg(long)]
        json: bool,
    },
    /// Show complete RongYuan VID 0x3151 vendor HID protocol opcodes & checksum specs
    Protocol {
        #[arg(long)]
        json: bool,
    },
    /// Probe connected Akko / MonsGeek keyboard live over USB / 2.4GHz HID
    Hardware {
        /// Output raw JSON report
        #[arg(long)]
        json: bool,
        /// Output Waybar custom module JSON (for Omarchy / Hyprland)
        #[arg(long)]
        waybar: bool,
        /// Output SwiftBar / xbar menu bar format (for macOS)
        #[arg(long)]
        swiftbar: bool,
        /// Include raw TX/RX hex frames and all enumerated HID interfaces (default: true in text mode)
        #[arg(long, default_value_t = true)]
        raw: bool,
    },
    /// Live-set main keyboard LED effect via RongYuan 0x07 SET_LEDPARAM
    LedSet {
        /// Effect mode ID, range 0..=22 (0=Off, 1=Constant, 2=Breathing, 3=Neon, 4=Wave, 5=Ripple, ... 20=Layered)
        #[arg(short, long, value_parser = clap::value_parser!(u8).range(0..=22))]
        mode: u8,
        /// Animation speed, range 0..=4
        #[arg(short, long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=4))]
        speed: u8,
        /// Brightness level, range 0..=4
        #[arg(short, long, default_value_t = 4, value_parser = clap::value_parser!(u8).range(0..=4))]
        brightness: u8,
        /// Static RGB hex color, e.g. 00E5FF or #FF4081
        #[arg(short, long, default_value = "00E5FF")]
        rgb: String,
        /// Enable rainbow dazzle multi-color mode
        #[arg(short, long)]
        dazzle: bool,
    },
}

fn parse_os(s: &str) -> Option<OsScope> {
    match s.trim().to_ascii_lowercase().as_str() {
        "all" => Some(OsScope::All),
        "win" | "windows" => Some(OsScope::Windows),
        "mac" | "macos" | "osx" | "darwin" => Some(OsScope::Mac),
        "linux" | "hyprland" | "omarchy" | "arch" => Some(OsScope::Linux),
        "fw" | "firmware" => Some(OsScope::Firmware),
        _ => None,
    }
}

fn parse_category(c: Option<&str>) -> Option<Category> {
    let c = c?;
    match Category::from_str_loose(c) {
        Some(x) => Some(x),
        None => {
            eprintln!(
                "error: unknown category '{}'. Valid: connectivity, main-led, side-led, indicators, os-layers, media-apps, hardware-toggles, knob-screen, hall-effect, profiles-macros, power-battery, vendor-protocol",
                c
            );
            std::process::exit(2);
        }
    }
}

fn parse_os_arg(o: Option<&str>) -> Option<OsScope> {
    let o = o?;
    match parse_os(o) {
        Some(x) => Some(x),
        None => {
            eprintln!("error: unknown os '{}'. Valid: all, windows, mac, linux, firmware", o);
            std::process::exit(2);
        }
    }
}

fn parse_hex_rgb(s: &str) -> Result<[u8; 3], String> {
    let clean = s.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return Err(format!("Expected 6 hex digits like 00E5FF, got '{}'", s));
    }
    let r = u8::from_str_radix(&clean[0..2], 16).map_err(|e| e.to_string())?;
    let g = u8::from_str_radix(&clean[2..4], 16).map_err(|e| e.to_string())?;
    let b = u8::from_str_radix(&clean[4..6], 16).map_err(|e| e.to_string())?;
    Ok([r, g, b])
}

fn print_waybar(report: &HidProbeReport) {
    let model = report
        .target_interface
        .as_ref()
        .map(|t| t.guessed_model.as_str())
        .unwrap_or("Akko (Offline)");

    let text = if !report.connected {
        "󰌌 Akko".to_string()
    } else if let Some(bat) = report.battery_percent {
        let chg = if report.battery_charging == Some(true) {
            "⚡"
        } else {
            ""
        };
        format!("󰌌 {}{}%", chg, bat)
    } else if let Some(ref led) = report.main_led {
        format!("󰌌 {}", led.mode_name)
    } else {
        "󰌌 Akko".to_string()
    };

    let mut tip_lines = vec![format!("<b>{}</b>", model)];
    if let Some(ref t) = report.target_interface {
        tip_lines.push(format!("USB: {} (IF {} / UP 0x{:04X})", t.vid_pid, t.interface_number, t.usage_page));
    }
    if let Some(ref fw) = report.firmware_version {
        tip_lines.push(format!("Firmware: {}", fw));
    }
    if let Some(bat) = report.battery_percent {
        tip_lines.push(format!("Battery: {}%", bat));
    }
    if let Some(ref led) = report.main_led {
        tip_lines.push(format!(
            "LED: #{} {} | Bri {} | Spd {} | {}",
            led.mode_id, led.mode_name, led.brightness, led.speed, led.hex_color
        ));
    }
    if let Some(p) = report.active_profile {
        tip_lines.push(format!("Profile: #{}", p));
    }
    tip_lines.push(String::new());
    tip_lines.push("Quick Firmware Shortcuts:".into());
    tip_lines.push("  Fn+E/R/T : BT 1/2/3   | Fn+Y : 2.4G | Fn+U : USB".into());
    tip_lines.push("  Fn+L : LED On/Off     | Fn+Del : Next RGB Effect".into());
    tip_lines.push("  Fn+↑/↓ : Brightness   | Fn+\\ : Cycle Color".into());
    tip_lines.push("  Fn+Space : Battery    | Fn+Win : WinLock".into());
    tip_lines.push("  Fn+W : WASD↔Arrows    | Fn+Q/O : Win/Mac Mode".into());
    tip_lines.push("Click to open full Akko Deck TUI (zero hiding)".into());

    let class = if !report.connected {
        "disconnected"
    } else if report.battery_percent.map(|b| b <= 20).unwrap_or(false) {
        "warning"
    } else {
        "connected"
    };

    let out = serde_json::json!({
        "text": text,
        "tooltip": tip_lines.join("\n"),
        "class": class,
        "percentage": report.battery_percent.unwrap_or(100),
    });
    println!("{}", out);
}

fn print_swiftbar(report: &HidProbeReport) {
    if !report.connected {
        println!("⌨ Akko");
    } else if let Some(bat) = report.battery_percent {
        println!("⌨ Akko {}%", bat);
    } else {
        println!("⌨ Akko Live");
    }
    println!("---");
    if let Some(ref t) = report.target_interface {
        println!("{} ({}) | color=#00E5FF", t.guessed_model, t.vid_pid);
    } else {
        println!("No VID 0x3151 Akko USB/2.4G device detected");
    }
    if let Some(ref fw) = report.firmware_version {
        println!("Firmware: {}", fw);
    }
    if let Some(bat) = report.battery_percent {
        println!("Battery: {}%", bat);
    }
    if let Some(ref led) = report.main_led {
        println!(
            "LED: #{} {} (Bri {} / Spd {} / {})",
            led.mode_id, led.mode_name, led.brightness, led.speed, led.hex_color
        );
    }
    println!("---");
    println!("Open Full Akko Deck TUI | bash=akko-deck terminal=true");
    println!("---");
    println!("Core Shortcuts (Mac/Win/LED)");
    println!("--Fn + O (3s): Mac Mode (Win->Opt, Alt->Cmd)");
    println!("--Fn + Q (3s): Windows / Linux Mode");
    println!("--Fn + E / R / T: Bluetooth 1 / 2 / 3 (Hold 3s pair)");
    println!("--Fn + Y: 2.4GHz Wireless (Hold 3s pair)");
    println!("--Fn + U: USB-C Wired Mode");
    println!("--Fn + Spacebar: Check Wireless Battery LED");
    println!("--Fn + L: Backlight On/Off | Fn + Del: Next Effect");
    println!("--Fn + ↑/↓: Brightness | Fn + -/=: Speed | Fn + \\: Color");
    println!("--Fn + Left Ctrl / Z / X: Side RGB Mode / Bri / Speed");
    println!("--Fn + Left Win: WinLock | Fn + W: Swap WASD↔Arrows");
    println!("--Fn + ~ (5s) or LWin+RWin (5s): Factory Reset");
    println!("Quick LED Switch (Live HID)");
    println!("--Constant Cyan | bash=akko-deck param1=led-set param2=--mode param3=1 param4=--rgb param5=00E5FF terminal=false refresh=true");
    println!("--Breathing Purple | bash=akko-deck param1=led-set param2=--mode param3=2 param4=--rgb param5=7C4DFF terminal=false refresh=true");
    println!("--Rainbow Wave | bash=akko-deck param1=led-set param2=--mode param3=4 param4=--dazzle terminal=false refresh=true");
    println!("--Ripple Reactive | bash=akko-deck param1=led-set param2=--mode param3=5 param4=--dazzle terminal=false refresh=true");
    println!("--LEDs Off (Save Battery) | bash=akko-deck param1=led-set param2=--mode param3=0 terminal=false refresh=true");
}

fn print_hardware_text(report: &HidProbeReport, show_raw: bool) {
    println!("═══════════════════════════════════════════════════════════════════════════");
    println!("  AKKO DECK — LIVE HARDWARE & VENDOR HID TELEMETRY (VID 0x3151 / NO HIDING)");
    println!("═══════════════════════════════════════════════════════════════════════════");
    println!(
        "  Status           : {}",
        if report.connected { "CONNECTED" } else { "NOT CONNECTED" }
    );
    if let Some(ref t) = report.target_interface {
        println!("  Detected Model   : {}", t.guessed_model);
        println!("  VID:PID          : {}", t.vid_pid);
        println!("  Product String   : {}", t.product);
        println!("  Manufacturer     : {}", t.manufacturer);
        println!(
            "  Control Endpoint : IF={} UsagePage=0x{:04X} Usage=0x{:04X}",
            t.interface_number, t.usage_page, t.usage
        );
    }
    if !report.bluetooth_devices.is_empty() {
        println!("  Bluetooth Active : {}", report.bluetooth_devices.join(" | "));
    }
    if report.wireless_online == Some(false) {
        println!("  2.4G Radio Link  : Standby / Keyboard on BT or Asleep (press Fn+Y for live 2.4G HID, or plug USB-C)");
    }
    if let Some(id) = report.device_id {
        println!("  Device ID        : {} (0x{:08X})", id, id);
    }
    if let Some(ref fw) = report.firmware_version {
        println!("  Firmware Version : {}", fw);
    }
    if let Some(bat) = report.battery_percent {
        println!(
            "  Battery Level    : {}% (Charging: {:?}, Online: {:?})",
            bat, report.battery_charging, report.wireless_online
        );
    }
    if let Some(p) = report.active_profile {
        println!("  Active Profile   : Profile #{}", p);
    }
    if let Some(on) = report.led_on {
        println!("  Main Backlight   : {}", if on { "ON" } else { "OFF" });
    }
    if let Some(ref led) = report.main_led {
        println!(
            "  Main LED State   : Mode #{} ({}) | Brightness={} | Speed={} | Dazzle={} | RGB={} (opts=0x{:02X})",
            led.mode_id, led.mode_name, led.brightness, led.speed, led.dazzle, led.hex_color, led.options
        );
    }
    if let Some(ref side) = report.side_led {
        println!(
            "  Side LED State   : Mode #{} | Brightness={} | Speed={} | RGB={} (opts=0x{:02X})",
            side.mode_id, side.brightness, side.speed, side.hex_color, side.options
        );
    }
    if let Some(db) = report.debounce_ms {
        println!("  Debounce Time    : {} ms", db);
    }
    if let Some(hz) = report.polling_rate_hz {
        println!("  Polling Rate     : {} Hz", hz);
    }
    if let (Some(l), Some(d)) = (report.sleep_led_sec, report.sleep_deep_sec) {
        println!("  Sleep Timers     : LED off {}s | Deep sleep {}s", l, d);
    }
    if let Some(ref opts) = report.kb_options_raw {
        let hex: Vec<String> = opts.iter().map(|b| format!("{:02X}", b)).collect();
        println!("  KB Options Raw   : {}", hex.join(" "));
    }

    if !report.errors.is_empty() {
        println!("\n  [Diagnostics]");
        for e in &report.errors {
            println!("   ! {}", e);
        }
    }

    if show_raw {
        println!(
            "\n── All Enumerated Akko / RongYuan HID Interfaces ({}) ─────────────────────",
            report.all_akko_interfaces.len()
        );
        for d in &report.all_akko_interfaces {
            println!(
                "  {} | IF={:<2} | UP=0x{:04X} U=0x{:04X} | Ctrl={:<5} | {} | {}",
                d.vid_pid,
                d.interface_number,
                d.usage_page,
                d.usage,
                d.is_vendor_control,
                d.product,
                d.guessed_model
            );
        }

        if !report.raw_commands.is_empty() {
            println!("\n── Raw HID Feature Report Probe Log (TX -> RX) ────────────────────────────");
            for r in &report.raw_commands {
                println!(
                    "  [0x{:02X}] {:<16} | OK={:<5} | TX: {}",
                    r.opcode, r.name, r.ok, r.tx_hex
                );
                if let Some(ref rx) = r.rx_hex {
                    println!("         RX: {}  --> {}", rx, r.note);
                } else {
                    println!("         ERR: {}", r.note);
                }
            }
        }
    }
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Some(Commands::Update { check }) => std::process::exit(update::run(check)),
        Some(Commands::AutoUpdate { state }) => std::process::exit(update::auto(&state)),
        None => {
            if let Err(e) = tui::run_tui(None) {
                eprintln!("TUI error: {}", e);
                std::process::exit(1);
            }
        }
        Some(Commands::Tui { query }) => {
            if let Err(e) = tui::run_tui(query) {
                eprintln!("TUI error: {}", e);
                std::process::exit(1);
            }
        }
        Some(Commands::Query {
            terms,
            category,
            model,
            os,
            format,
            all,
        }) => {
            let q = if terms.is_empty() {
                None
            } else {
                Some(terms.join(" "))
            };
            let cat = parse_category(category.as_deref());
            let os_scope = parse_os_arg(os.as_deref());
            let fmt = OutputFormat::from_str_loose(&format).unwrap_or(OutputFormat::Full);
            let hits = query_shortcuts(&QueryFilter {
                query: q,
                category: cat,
                model,
                os: os_scope,
                include_all_sections: all,
            });
            println!("{}", format_output(&hits, fmt));
        }
        Some(Commands::List { category, format }) => {
            let cat = parse_category(category.as_deref());
            let fmt = OutputFormat::from_str_loose(&format).unwrap_or(OutputFormat::Full);
            let hits = query_shortcuts(&QueryFilter {
                query: None,
                category: cat,
                model: None,
                os: None,
                include_all_sections: true,
            });
            println!("{}", format_output(&hits, fmt));
        }
        Some(Commands::Leds { json }) => {
            let main = all_led_effects();
            let side = all_side_led_effects();
            let colors = all_color_presets();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "main_effects": main,
                        "side_effects": side,
                        "color_presets": colors,
                    }))
                    .unwrap()
                );
            } else {
                println!("=== MAIN RGB LIGHTING EFFECTS (23 MODES — NO HIDING) ===");
                for e in &main {
                    println!(
                        "  #{:02} {:<26} [{}] {} | Color:{} Dazzle:{} Spd:{} Dir:{}",
                        e.id,
                        e.name,
                        e.category,
                        e.visual_preview,
                        if e.supports_single_color { "Y" } else { "N" },
                        if e.supports_rgb_dazzle { "Y" } else { "N" },
                        if e.supports_speed { "Y" } else { "N" },
                        if e.supports_direction { "Y" } else { "N" },
                    );
                    println!("      Aliases : {}", e.aliases.join(", "));
                    println!("      Details : {}", e.description);
                }
                println!("\n=== SIDE / UNDERGLOW RGB EFFECTS ===");
                for s in &side {
                    println!("  #{:02} {:<30} | {}", s.id, s.name, s.shortcut_hint);
                    println!("      {}", s.description);
                }
                println!("\n=== ONBOARD COLOR PRESETS (Fn + \\ or Fn + /) ===");
                for c in &colors {
                    println!(
                        "  #{:02} {:<26} {:<9} RGB({:3},{:3},{:3}) — {}",
                        c.index, c.name, c.hex, c.rgb[0], c.rgb[1], c.rgb[2], c.note
                    );
                }
            }
        }
        Some(Commands::Indicators { json }) => {
            let inds = all_indicators();
            let bat = all_battery_levels();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "indicators": inds,
                        "battery_levels": bat,
                    }))
                    .unwrap()
                );
            } else {
                println!("=== LED INDICATORS & BLINK PATTERNS (COMPLETE) ===");
                for i in &inds {
                    println!(
                        "  [{}] {} | {} ({})",
                        i.state_name, i.location, i.color, i.pattern
                    );
                    println!("      Meaning : {}", i.meaning);
                    println!("      Action  : {}", i.trigger_or_fix);
                }
                println!("\n=== WIRELESS BATTERY METER (Hold Fn + Spacebar) ===");
                for b in &bat {
                    println!(
                        "  {:<10} | Spacebar: {:<32} | Keys: {:<24} | {} — {}",
                        b.range_pct, b.spacebar_color, b.number_row_keys, b.status_label, b.action
                    );
                }
            }
        }
        Some(Commands::Models { json }) => {
            let models = all_models();
            if json {
                println!("{}", serde_json::to_string_pretty(&models).unwrap());
            } else {
                println!("=== SUPPORTED AKKO & MONSGEEK MODELS (ZERO HIDING) ===");
                for m in &models {
                    println!("━━━ {} [{}]", m.name, m.layout);
                    println!("    USB IDs      : {}", m.usb_ids.join(", "));
                    println!("    Connectivity : {}", m.connectivity);
                    println!(
                        "    Hardware     : Knob={} | SideLED={} | LCD={} | HallEffect={}",
                        m.has_knob, m.has_side_led, m.has_lcd, m.is_hall_effect
                    );
                    println!("    Switch Map   : {}", m.physical_switch);
                    println!("    Factory Reset: {}", m.factory_reset);
                    println!("    Battery LED  : {}", m.battery_indicator);
                    println!("    Notes        : {}", m.notes);
                }
            }
        }
        Some(Commands::Protocol { json }) => {
            let ops = all_protocol_opcodes();
            if json {
                println!("{}", serde_json::to_string_pretty(&ops).unwrap());
            } else {
                println!("=== RONGYUAN VID 0x3151 VENDOR HID PROTOCOL OPCODES ===");
                for o in &ops {
                    println!("  {:<12} {:<30} [{}]", o.hex, o.name, o.direction);
                    println!("      Checksum : {}", o.checksum);
                    println!("      TX Frame : {}", o.payload_layout);
                    println!("      RX Frame : {}", o.response_layout);
                    println!("      Details  : {}", o.description);
                }
            }
        }
        Some(Commands::Hardware {
            json,
            waybar,
            swiftbar,
            raw,
        }) => {
            let report = probe_connected_device();
            if waybar {
                print_waybar(&report);
            } else if swiftbar {
                print_swiftbar(&report);
            } else if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                print_hardware_text(&report, raw);
            }
        }
        Some(Commands::LedSet {
            mode,
            speed,
            brightness,
            rgb,
            dazzle,
        }) => match parse_hex_rgb(&rgb) {
            Ok(rgb_arr) => match set_main_led(mode, speed, brightness, dazzle, rgb_arr) {
                Ok(msg) => println!("OK: {}", msg),
                Err(e) => {
                    eprintln!("ERROR: {}", e);
                    std::process::exit(1);
                }
            },
            Err(e) => {
                eprintln!("Invalid RGB color: {}", e);
                std::process::exit(1);
            }
        },
    }
}
