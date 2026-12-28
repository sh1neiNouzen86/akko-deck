use crate::led::all_led_effects;
use serde::{Deserialize, Serialize};
use std::thread;
use std::time::Duration;

pub const KNOWN_VID_RONGYUAN: u16 = 0x3151;
pub const KNOWN_VID_SONIX: u16 = 0x320F;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidDeviceInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub vid_pid: String,
    pub guessed_model: String,
    pub manufacturer: String,
    pub product: String,
    pub serial: String,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub is_vendor_control: bool,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedParams {
    pub mode_id: u8,
    pub mode_name: String,
    pub speed: u8,
    pub brightness: u8,
    pub options: u8,
    pub dazzle: bool,
    pub rgb: [u8; 3],
    pub hex_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideLedParams {
    pub mode_id: u8,
    pub speed: u8,
    pub brightness: u8,
    pub options: u8,
    pub rgb: [u8; 3],
    pub hex_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawCommandResult {
    pub opcode: u8,
    pub name: String,
    pub tx_hex: String,
    pub rx_hex: Option<String>,
    pub ok: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidProbeReport {
    pub connected: bool,
    pub target_interface: Option<HidDeviceInfo>,
    pub bluetooth_devices: Vec<String>,
    pub all_akko_interfaces: Vec<HidDeviceInfo>,
    pub device_id: Option<u32>,
    pub firmware_version: Option<String>,
    pub battery_percent: Option<u8>,
    pub battery_charging: Option<bool>,
    pub wireless_online: Option<bool>,
    pub active_profile: Option<u8>,
    pub led_on: Option<bool>,
    pub debounce_ms: Option<u8>,
    pub polling_rate_hz: Option<u16>,
    pub main_led: Option<LedParams>,
    pub side_led: Option<SideLedParams>,
    pub kb_options_raw: Option<Vec<u8>>,
    pub sleep_led_sec: Option<u16>,
    pub sleep_deep_sec: Option<u16>,
    pub raw_commands: Vec<RawCommandResult>,
    pub errors: Vec<String>,
}

pub fn guess_model_name(vid: u16, pid: u16, product: &str) -> String {
    if vid == KNOWN_VID_RONGYUAN {
        match pid {
            0x5006 => "Akko 2.4G Wireless Keyboard (Air 01 / Tri-Mode 2.4G Receiver)".into(),
            0x5005 => "Akko Air 01 (Wired USB)".into(),
            0x5004 => "Akko 5075B Plus / Tri-Mode".into(),
            0x4015 => "Akko 5075B Plus / MonsGeek M1W".into(),
            0x4011 | 0x4010 => "Akko 3068B Plus".into(),
            0x4012 | 0x4013 | 0x4014 => "Akko 3084B / 3098B".into(),
            0x4016 | 0x4017 => "Akko 5087B / 5108B".into(),
            0x4020 | 0x5018 | 0x5020 => "Akko MOD 007B / HE".into(),
            0x5010 | 0x5012 => "Akko MU01 / MU02".into(),
            0x5022 | 0x5024 => "Akko 5098B / Jin01 LCD".into(),
            0x5026 | 0x502F | 0x5030 => "MonsGeek FUN60 / M1 V5 HE / Akko HE".into(),
            0x1020 => "RongYuan 2.4G Wireless Receiver (Mouse/Accessory)".into(),
            _ => {
                if !product.is_empty() {
                    format!("Akko/MonsGeek RongYuan ({})", product)
                } else {
                    format!("Akko/MonsGeek RongYuan (3151:{:04X})", pid)
                }
            }
        }
    } else if !product.is_empty() {
        product.to_string()
    } else {
        format!("HID Device {:04X}:{:04X}", vid, pid)
    }
}

pub fn is_akko_vid(vid: u16) -> bool {
    vid == KNOWN_VID_RONGYUAN || vid == KNOWN_VID_SONIX
}

pub fn is_vendor_control_interface(usage_page: u16, usage: u16, iface: i32) -> bool {
    (usage_page == 0xFFFF && (usage == 0x02 || usage == 0x01))
        || (usage_page >= 0xFF00 && iface == 2)
        || usage_page == 0xFFFF
}

pub fn build_bit7_frame(cmd: u8, params: &[u8]) -> [u8; 65] {
    let mut buf = [0u8; 65];
    buf[0] = 0x00; // Report ID 0
    buf[1] = cmd;
    for (i, &b) in params.iter().take(6).enumerate() {
        buf[2 + i] = b;
    }
    let sum: u32 = buf[1..8].iter().map(|&b| b as u32).sum();
    buf[8] = (255u32.wrapping_sub(sum & 0xFF)) as u8;
    buf
}

pub fn build_bit8_frame(cmd: u8, params: &[u8]) -> [u8; 65] {
    let mut buf = [0u8; 65];
    buf[0] = 0x00; // Report ID 0
    buf[1] = cmd;
    for (i, &b) in params.iter().take(7).enumerate() {
        buf[2 + i] = b;
    }
    let sum: u32 = buf[1..9].iter().map(|&b| b as u32).sum();
    buf[9] = (255u32.wrapping_sub(sum & 0xFF)) as u8;
    buf
}

fn to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

fn effect_name_by_id(id: u8) -> String {
    all_led_effects()
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.name.to_string())
        .unwrap_or_else(|| format!("Custom / Firmware Mode #{}", id))
}

pub fn enumerate_akko_devices() -> Result<Vec<HidDeviceInfo>, String> {
    let api = hidapi::HidApi::new().map_err(|e| format!("Failed to initialize hidapi: {}", e))?;
    let mut out = Vec::new();
    for dev in api.device_list() {
        let vid = dev.vendor_id();
        let pid = dev.product_id();
        let product = dev.product_string().unwrap_or("").to_string();
        let manufacturer = dev.manufacturer_string().unwrap_or("").to_string();
        let serial = dev.serial_number().unwrap_or("").to_string();
        let looks_akko = is_akko_vid(vid)
            || product.to_ascii_lowercase().contains("akko")
            || product.to_ascii_lowercase().contains("monsgeek")
            || manufacturer.to_ascii_lowercase().contains("akko")
            || manufacturer.to_ascii_lowercase().contains("royuan");

        if looks_akko {
            let up = dev.usage_page();
            let u = dev.usage();
            let iface = dev.interface_number();
            out.push(HidDeviceInfo {
                vendor_id: vid,
                product_id: pid,
                vid_pid: format!("{:04X}:{:04X}", vid, pid),
                guessed_model: guess_model_name(vid, pid, &product),
                manufacturer,
                product,
                serial,
                interface_number: iface,
                usage_page: up,
                usage: u,
                is_vendor_control: is_vendor_control_interface(up, u, iface),
                path: dev.path().to_string_lossy().into_owned(),
            });
        }
    }
    Ok(out)
}

fn select_best_control_interface(devices: &[HidDeviceInfo]) -> Option<HidDeviceInfo> {
    // Prefer keyboard PID (not mouse receiver 0x1020) with usage_page 0xFFFF & usage 0x02 or MI_02
    let mut scored: Vec<(i32, &HidDeviceInfo)> = devices
        .iter()
        .filter(|d| d.is_vendor_control)
        .map(|d| {
            let mut s = 0;
            if d.vendor_id == KNOWN_VID_RONGYUAN {
                s += 50;
            }
            if d.product_id != 0x1020 {
                s += 40; // avoid mouse-only receiver when keyboard is present
            }
            if d.product.to_ascii_lowercase().contains("keyboard")
                || d.product.to_ascii_lowercase().contains("akko")
            {
                s += 30;
            }
            if d.usage_page == 0xFFFF && d.usage == 0x02 {
                s += 60;
            } else if d.usage_page == 0xFFFF {
                s += 40;
            }
            if d.interface_number == 2 {
                s += 25;
            }
            (s, d)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.first().map(|(_, d)| (*d).clone())
}

fn exchange_feature_report(
    dev: &hidapi::HidDevice,
    tx: &[u8; 65],
    delay_ms: u64,
) -> Result<Vec<u8>, String> {
    dev.send_feature_report(tx)
        .map_err(|e| format!("send_feature_report failed: {}", e))?;
    thread::sleep(Duration::from_millis(delay_ms));

    for attempt in 0..3 {
        let mut rx = [0u8; 65];
        rx[0] = 0x00;
        match dev.get_feature_report(&mut rx) {
            Ok(n) if n > 0 => {
                // Check if non-zero payload arrived
                let has_data = rx[..n].iter().any(|&b| b != 0);
                if has_data || attempt == 2 {
                    return Ok(rx[..n].to_vec());
                }
            }
            Ok(_) => {}
            Err(e) if attempt == 2 => {
                return Err(format!("get_feature_report failed: {}", e));
            }
            Err(_) => {}
        }
        thread::sleep(Duration::from_millis(25));
    }
    Ok(vec![])
}

/// Strip leading report ID 0x00 if present so byte[0] is the command/status byte.
fn normalize_rx(rx: &[u8], expected_cmd: u8) -> &[u8] {
    if rx.len() >= 2 && rx[0] == 0x00 && rx[1] == expected_cmd {
        &rx[1..]
    } else if rx.len() >= 2 && rx[0] == 0x00 && rx[1] != 0x00 {
        &rx[1..]
    } else {
        rx
    }
}

pub fn probe_connected_device() -> HidProbeReport {
    let mut report = HidProbeReport {
        connected: false,
        target_interface: None,
        bluetooth_devices: Vec::new(),
        all_akko_interfaces: Vec::new(),
        device_id: None,
        firmware_version: None,
        battery_percent: None,
        battery_charging: None,
        wireless_online: None,
        active_profile: None,
        led_on: None,
        debounce_ms: None,
        polling_rate_hz: None,
        main_led: None,
        side_led: None,
        kb_options_raw: None,
        sleep_led_sec: None,
        sleep_deep_sec: None,
        raw_commands: Vec::new(),
        errors: Vec::new(),
    };

    let devices = match enumerate_akko_devices() {
        Ok(d) => d,
        Err(e) => {
            report.errors.push(e);
            return report;
        }
    };
    report.all_akko_interfaces = devices.clone();

    // Collect distinct Bluetooth-connected Akko devices (interface_number == -1 or "-BT" in product)
    for d in &devices {
        if d.interface_number == -1 || d.product.to_ascii_uppercase().contains("-BT") {
            let label = format!("{} [{}] ({})", d.product, d.vid_pid, d.guessed_model);
            if !report.bluetooth_devices.contains(&label) {
                report.bluetooth_devices.push(label);
            }
        }
    }

    let target = match select_best_control_interface(&devices) {
        Some(t) => t,
        None => {
            if devices.is_empty() {
                report.errors.push(
                    "No Akko / MonsGeek (VID 0x3151) USB/2.4G HID devices detected. Plug in wired USB-C or 2.4GHz dongle (Bluetooth hides vendor HID 0xFFFF)."
                        .into(),
                );
            } else {
                report.errors.push(
                    "Akko HID device detected, but no vendor control interface (Usage Page 0xFFFF / MI_02) is exposed (or missing udev permissions on Linux)."
                        .into(),
                );
            }
            return report;
        }
    };

    report.connected = true;
    report.target_interface = Some(target.clone());

    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            report.errors.push(format!("HidApi init error: {}", e));
            return report;
        }
    };

    let cpath = match std::ffi::CString::new(target.path.as_str()) {
        Ok(p) => p,
        Err(e) => {
            report.errors.push(format!("Invalid HID path: {}", e));
            return report;
        }
    };

    let dev = match api.open_path(&cpath) {
        Ok(d) => d,
        Err(e) => {
            report.errors.push(format!(
                "Could not open vendor HID interface {} ({}): {}. On Linux/Omarchy, install 99-akko-hid.rules.",
                target.vid_pid, target.path, e
            ));
            return report;
        }
    };

    let probes: &[(u8, &str)] = &[
        (0x8F, "GET_USB_VERSION"),
        (0xF7, "GET_BATTERY"),
        (0x84, "GET_PROFILE"),
        (0x85, "GET_LEDONOFF"),
        (0x86, "GET_DEBOUNCE"),
        (0x87, "GET_LEDPARAM"),
        (0x88, "GET_SLEDPARAM"),
        (0x89, "GET_KBOPTION"),
        (0x83, "GET_REPORT_RATE"),
        (0x91, "GET_SLEEPTIME"),
    ];

    for &(cmd, name) in probes {
        let tx = build_bit7_frame(cmd, &[]);
        let tx_hex = to_hex(&tx[1..10]);
        match exchange_feature_report(&dev, &tx, 30) {
            Ok(rx) if !rx.is_empty() => {
                let norm = normalize_rx(&rx, cmd);
                let rx_hex = to_hex(&norm[..norm.len().min(16)]);
                let mut note = String::new();

                match cmd {
                    0x8F => {
                        if norm.len() >= 9 && norm[0] == 0x8F {
                            let dev_id = u32::from_le_bytes([norm[1], norm[2], norm[3], norm[4]]);
                            let fw = u16::from_le_bytes([norm[7], norm[8]]);
                            report.device_id = Some(dev_id);
                            report.firmware_version = Some(format!("0x{:04X} (v{}.{:02})", fw, fw >> 8, fw & 0xFF));
                            note = format!("DeviceID={} FW=0x{:04X}", dev_id, fw);
                        }
                    }
                    0xF7 => {
                        // RongYuan 2.4G dongle status:
                        // When keyboard is asleep or switched to Bluetooth/USB, 3151:5006 returns
                        // [00, 00, 00, 00, 01, 01, 00, ...] (dongle present, wireless link offline).
                        let dongle_offline_pattern = norm.len() >= 6
                            && norm[0] == 0x00
                            && norm[1] == 0x00
                            && norm[2] == 0x00
                            && norm[3] == 0x00
                            && norm[4] == 0x01
                            && norm[5] == 0x01;

                        if dongle_offline_pattern {
                            report.wireless_online = Some(false);
                            note = "2.4G dongle ready, keyboard offline/asleep or currently in BT/USB mode (press Fn+Y for 2.4G)".into();
                        } else if norm.len() >= 5 && norm[0] == 0xF7 {
                            let b1 = norm[1];
                            let b2 = norm[2];
                            if (1..=100).contains(&b1) {
                                report.battery_percent = Some(b1);
                                report.battery_charging = Some(b2 == 1);
                                report.wireless_online = Some(true);
                                note = format!("Battery={}% Charging={}", b1, b2 == 1);
                            } else if (1..=100).contains(&b2) {
                                report.battery_percent = Some(b2);
                                report.wireless_online = Some(b1 != 0);
                                note = format!("Battery={}% Online={}", b2, b1 != 0);
                            } else {
                                report.wireless_online = Some(false);
                                note = "Dongle responded; keyboard asleep or wired".into();
                            }
                        } else if norm.len() >= 5 && norm[0] != 0x00 {
                            for &idx in &[1usize, 2, 3] {
                                if idx < norm.len() && (1..=100).contains(&norm[idx]) {
                                    report.battery_percent = Some(norm[idx]);
                                    report.wireless_online = Some(true);
                                    note = format!("Decoded Battery={}% (offset {})", norm[idx], idx);
                                    break;
                                }
                            }
                        } else {
                            report.wireless_online = Some(false);
                            note = "No active 2.4G telemetry frame (keyboard may be asleep or on Bluetooth)".into();
                        }
                    }
                    0x84 => {
                        if norm.len() >= 2 && norm[0] == 0x84 {
                            report.active_profile = Some(norm[1].saturating_add(1));
                            note = format!("Profile #{}", norm[1].saturating_add(1));
                        }
                    }
                    0x85 => {
                        if norm.len() >= 2 && norm[0] == 0x85 {
                            report.led_on = Some(norm[1] != 0);
                            note = format!("Main LED {}", if norm[1] != 0 { "ON" } else { "OFF" });
                        }
                    }
                    0x86 => {
                        if norm.len() >= 2 && norm[0] == 0x86 {
                            report.debounce_ms = Some(norm[1]);
                            note = format!("Debounce={}ms", norm[1]);
                        }
                    }
                    0x87 => {
                        if norm.len() >= 8 && norm[0] == 0x87 {
                            let mode_id = norm[1];
                            let speed = norm[2];
                            let brightness = norm[3];
                            let options = norm[4];
                            let rgb = [norm[5], norm[6], norm[7]];
                            let mode_name = effect_name_by_id(mode_id);
                            let hex_color = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                            let dazzle = (options & 0x07) == 0x07 || (options & 0x80) != 0;
                            note = format!(
                                "Mode={}({}) Spd={} Bri={} RGB={}",
                                mode_id, mode_name, speed, brightness, hex_color
                            );
                            report.main_led = Some(LedParams {
                                mode_id,
                                mode_name,
                                speed,
                                brightness,
                                options,
                                dazzle,
                                rgb,
                                hex_color,
                            });
                        }
                    }
                    0x88 => {
                        if norm.len() >= 8 && norm[0] == 0x88 {
                            let rgb = [norm[5], norm[6], norm[7]];
                            let hex_color = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                            note = format!(
                                "SideMode={} Spd={} Bri={} RGB={}",
                                norm[1], norm[2], norm[3], hex_color
                            );
                            report.side_led = Some(SideLedParams {
                                mode_id: norm[1],
                                speed: norm[2],
                                brightness: norm[3],
                                options: norm[4],
                                rgb,
                                hex_color,
                            });
                        }
                    }
                    0x89 => {
                        if norm.len() >= 2 && norm[0] == 0x89 {
                            let slice = norm[1..norm.len().min(9)].to_vec();
                            note = format!("KB Options raw={}", to_hex(&slice));
                            report.kb_options_raw = Some(slice);
                        }
                    }
                    0x83 => {
                        if norm.len() >= 2 && norm[0] == 0x83 {
                            let hz = match norm[1] {
                                0 => Some(1000),
                                1 => Some(500),
                                2 => Some(250),
                                3 => Some(125),
                                4 => Some(2000),
                                5 => Some(4000),
                                6 => Some(8000),
                                _ => None,
                            };
                            report.polling_rate_hz = hz;
                            if let Some(h) = hz {
                                note = format!("Polling={}Hz", h);
                            }
                        }
                    }
                    0x91 => {
                        if norm.len() >= 5 && norm[0] == 0x91 {
                            let led_s = u16::from_le_bytes([norm[1], norm[2]]);
                            let deep_s = u16::from_le_bytes([norm[3], norm[4]]);
                            report.sleep_led_sec = Some(led_s);
                            report.sleep_deep_sec = Some(deep_s);
                            note = format!("LED sleep={}s, Deep sleep={}s", led_s, deep_s);
                        }
                    }
                    _ => {}
                }

                report.raw_commands.push(RawCommandResult {
                    opcode: cmd,
                    name: name.into(),
                    tx_hex,
                    rx_hex: Some(rx_hex),
                    ok: true,
                    note,
                });
            }
            Ok(_) => {
                report.raw_commands.push(RawCommandResult {
                    opcode: cmd,
                    name: name.into(),
                    tx_hex,
                    rx_hex: None,
                    ok: false,
                    note: "Empty response".into(),
                });
            }
            Err(e) => {
                report.raw_commands.push(RawCommandResult {
                    opcode: cmd,
                    name: name.into(),
                    tx_hex,
                    rx_hex: None,
                    ok: false,
                    note: e,
                });
            }
        }
    }

    report
}

/// Live write main LED parameters via RongYuan 0x07 SET_LEDPARAM (Bit8 checksum).
pub fn set_main_led(
    mode: u8,
    speed: u8,
    brightness: u8,
    dazzle: bool,
    rgb: [u8; 3],
) -> Result<String, String> {
    let devices = enumerate_akko_devices()?;
    let target = select_best_control_interface(&devices)
        .ok_or_else(|| "No Akko/MonsGeek vendor HID interface (0xFFFF) found".to_string())?;
    let api = hidapi::HidApi::new().map_err(|e| format!("HidApi init error: {}", e))?;
    let cpath = std::ffi::CString::new(target.path.as_str())
        .map_err(|e| format!("Invalid path: {}", e))?;
    let dev = api
        .open_path(&cpath)
        .map_err(|e| format!("Failed to open {}: {}", target.vid_pid, e))?;

    let options: u8 = if dazzle { 0x07 } else { 0x00 };
    let tx = build_bit8_frame(
        0x07,
        &[mode, speed, brightness, options, rgb[0], rgb[1], rgb[2]],
    );
    dev.send_feature_report(&tx)
        .map_err(|e| format!("SET_LEDPARAM failed: {}", e))?;
    Ok(format!(
        "Sent SET_LEDPARAM (0x07) to {} -> mode={} ({}) speed={} brightness={} dazzle={} rgb=#{:02X}{:02X}{:02X} [TX: {}]",
        target.vid_pid,
        mode,
        effect_name_by_id(mode),
        speed,
        brightness,
        dazzle,
        rgb[0],
        rgb[1],
        rgb[2],
        to_hex(&tx[1..10])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_match_rongyuan_spec() {
        let f8f = build_bit7_frame(0x8F, &[]);
        assert_eq!(f8f[1], 0x8F);
        assert_eq!(f8f[8], 0x70); // 255 - 0x8F = 0x70

        let ff7 = build_bit7_frame(0xF7, &[]);
        assert_eq!(ff7[1], 0xF7);
        assert_eq!(ff7[8], 0x08); // 255 - 0xF7 = 0x08

        let f07 = build_bit8_frame(0x07, &[1, 2, 4, 0, 255, 0, 128]);
        let sum: u32 = f07[1..9].iter().map(|&b| b as u32).sum();
        assert_eq!(f07[9], (255u32.wrapping_sub(sum & 0xFF)) as u8);
    }
}
