#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("akko-deck-win is the Windows-native GUI. On macOS / Linux / Omarchy, run `akko-deck` (interactive TUI & CLI).");
}

#[cfg(windows)]
mod update;

#[cfg(windows)]
mod win_app {
    use crate::update;
    use akko_core::{
        all_battery_levels, all_color_presets, all_indicators, all_led_effects, all_models,
        all_protocol_opcodes, all_side_led_effects, probe_connected_device, query_shortcuts,
        set_main_led, Category, HidProbeReport, QueryFilter, SearchHit,
    };
    use kuro_ui::{
        anim_id, detect_os_accent_color, run, BackdropEffect, Breakpoint, ButtonVariant,
        ChromeStyle, Color, FrameInfo, IconKind, KuroApp, NavItem, Rect, TextAlign, TextStyle,
        Theme, ThemePreset, Tone, Ui,
    };
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
    };
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, DestroyWindow, GetCursorPos, LoadIconW,
        SetForegroundWindow, ShowWindow, TrackPopupMenu, IDI_APPLICATION, MF_SEPARATOR, MF_STRING,
        SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_HOTKEY,
        WM_LBUTTONDBLCLK, WM_RBUTTONUP, MF_CHECKED, PostMessageW, WM_CLOSE,
    };

    const WM_TRAYICON: u32 = WM_APP + 1;
    const HOTKEY_TOGGLE: i32 = 1;

    const MENU_OPEN: usize = 2001;
    const MENU_REFRESH: usize = 2002;
    const MENU_LED_CYAN: usize = 2003;
    const MENU_LED_WAVE: usize = 2004;
    const MENU_LED_OFF: usize = 2005;
    const MENU_EXIT: usize = 2006;
    const MENU_UPDATE: usize = 2007;
    const MENU_AUTO_UPDATE: usize = 2008;

    const NAV_ITEMS: &[NavItem<'static>] = &[
        NavItem {
            label: "Shortcuts",
            icon: IconKind::Keymaps,
        },
        NavItem {
            label: "RGB & LEDs",
            icon: IconKind::Lightbulb,
        },
        NavItem {
            label: "Indicators",
            icon: IconKind::Bell,
        },
        NavItem {
            label: "Hardware & HID",
            icon: IconKind::Usb,
        },
        NavItem {
            label: "Theme & Effects",
            icon: IconKind::Themes,
        },
    ];

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn add_tray_icon(hwnd: HWND) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
            let tip = wide("Akko Deck — Shortcuts, RGB LEDs & Live HID (Ctrl+Alt+K)");
            let n = tip.len().min(nid.szTip.len() - 1);
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    fn remove_tray_icon(hwnd: HWND) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    fn split_key_tokens(s: &str) -> Vec<String> {
        s.split('+')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .take(4)
            .collect()
    }

    struct AkkoDeckUi {
        hwnd: HWND,
        force_quit: bool,
        active_tab: usize,
        nav_expanded: bool,
        theme_preset: ThemePreset,
        override_acrylic: Option<bool>,
        override_reveal: Option<bool>,
        sync_os_accent: bool,
        hardware: HidProbeReport,
        search_query: String,
        search_focused: bool,
        selected_cat: Option<Category>,
        cached_hits: Vec<SearchHit>,
        selected_shortcut: usize,
        selected_led: usize,
        selected_indicator: usize,
        selected_hw_row: usize,
        scroll_shortcuts: f32,
        scroll_leds: f32,
        scroll_ind: f32,
        scroll_hw: f32,
        status_msg: String,
        start_hidden: bool,
        auto_update_on: bool,
    }

    impl AkkoDeckUi {
        fn new(start_hidden: bool) -> Self {
            let hw = probe_connected_device();
            let status_msg = Self::hw_summary(&hw);
            let mut app = Self {
                hwnd: null_mut(),
                force_quit: false,
                active_tab: 0,
                nav_expanded: true,
                theme_preset: ThemePreset::Win10FluentDark,
                override_acrylic: None,
                override_reveal: None,
                sync_os_accent: false,
                hardware: hw,
                search_query: String::new(),
                search_focused: false,
                selected_cat: None,
                cached_hits: Vec::new(),
                selected_shortcut: 0,
                selected_led: 0,
                selected_indicator: 0,
                selected_hw_row: 0,
                scroll_shortcuts: 0.0,
                scroll_leds: 0.0,
                scroll_ind: 0.0,
                scroll_hw: 0.0,
                status_msg,
                start_hidden,
                auto_update_on: update::APP.auto_enabled(),
            };
            app.rebuild_shortcut_hits();
            app
        }

        fn hw_summary(h: &HidProbeReport) -> String {
            if !h.connected {
                return "Hardware offline (USB-C / 2.4GHz VID 0x3151) · Global Hotkey Ctrl+Alt+K".into();
            }
            let model = h
                .target_interface
                .as_ref()
                .map(|t| format!("{} [{}]", t.guessed_model, t.vid_pid))
                .unwrap_or_else(|| "Akko HID".into());
            let bat = h
                .battery_percent
                .map(|b| format!(" · Battery {}%", b))
                .unwrap_or_default();
            let led = h
                .main_led
                .as_ref()
                .map(|l| format!(" · LED #{} {}", l.mode_id, l.mode_name))
                .unwrap_or_default();
            format!("LIVE: {}{}{}", model, bat, led)
        }

        fn set_auto_update(&mut self, on: bool) {
            match update::APP.set_auto_enabled(on) {
                Ok(()) => {
                    self.status_msg = format!("Automatic updates {}", if on { "on" } else { "off" });
                }
                Err(e) => self.status_msg = format!("Update setting failed: {}", e),
            }
            self.auto_update_on = update::APP.auto_enabled();
        }

        fn refresh_hardware(&mut self) {
            self.hardware = probe_connected_device();
            self.status_msg = Self::hw_summary(&self.hardware);
        }

        fn rebuild_shortcut_hits(&mut self) {
            let q = self.search_query.trim();
            self.cached_hits = query_shortcuts(&QueryFilter {
                query: if q.is_empty() { None } else { Some(q.to_string()) },
                category: self.selected_cat,
                model: None,
                os: None,
                include_all_sections: true,
            });
            if self.selected_shortcut >= self.cached_hits.len() {
                self.selected_shortcut = 0;
            }
            self.scroll_shortcuts = 0.0;
        }

        fn resolved_theme(&self) -> Theme {
            let mut t = Theme::resolve(self.theme_preset);
            if let Some(acr) = self.override_acrylic {
                t.effects.backdrop = if acr {
                    BackdropEffect::Acrylic
                } else {
                    BackdropEffect::Flat
                };
            }
            if let Some(rev) = self.override_reveal {
                t.effects.reveal_highlight = rev;
            }
            if self.sync_os_accent {
                if let Some(acc) = detect_os_accent_color() {
                    t = t.with_accent(acc);
                }
            }
            t
        }

        fn show_tray_menu(&mut self, hwnd: HWND) {
            unsafe {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return;
                }
                AppendMenuW(menu, MF_STRING, MENU_OPEN, wide("Open Akko Deck (Ctrl+Alt+K)").as_ptr());
                AppendMenuW(menu, MF_STRING, MENU_REFRESH, wide("Refresh Live HID Hardware").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, MENU_LED_CYAN, wide("LED: Constant Cyan (Live HID)").as_ptr());
                AppendMenuW(menu, MF_STRING, MENU_LED_WAVE, wide("LED: Rainbow Wave (Live HID)").as_ptr());
                AppendMenuW(menu, MF_STRING, MENU_LED_OFF, wide("LED: Off / Save Battery").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, MENU_UPDATE, wide(concat!("Check for Updates (v", env!("CARGO_PKG_VERSION"), ")")).as_ptr());
                AppendMenuW(
                    menu,
                    MF_STRING | if self.auto_update_on { MF_CHECKED } else { 0 },
                    MENU_AUTO_UPDATE,
                    wide("Automatic Updates").as_ptr(),
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, MENU_EXIT, wide("Exit Akko Deck").as_ptr());

                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                SetForegroundWindow(hwnd);
                let cmd = TrackPopupMenu(
                    menu,
                    TPM_LEFTALIGN | TPM_BOTTOMALIGN | 0x0100, // TPM_RETURNCMD
                    pt.x,
                    pt.y,
                    0,
                    hwnd,
                    null(),
                ) as usize;
                DestroyMenu(menu);

                match cmd {
                    MENU_UPDATE => update::check_now(hwnd as isize),
                    MENU_AUTO_UPDATE => self.set_auto_update(!self.auto_update_on),
                    MENU_OPEN => {
                        ShowWindow(hwnd, SW_SHOW);
                        ShowWindow(hwnd, SW_RESTORE);
                        SetForegroundWindow(hwnd);
                    }
                    MENU_REFRESH => self.refresh_hardware(),
                    MENU_LED_CYAN => {
                        let _ = set_main_led(1, 2, 4, false, [0, 229, 255]);
                        self.refresh_hardware();
                    }
                    MENU_LED_WAVE => {
                        let _ = set_main_led(4, 2, 4, true, [0, 229, 255]);
                        self.refresh_hardware();
                    }
                    MENU_LED_OFF => {
                        let _ = set_main_led(0, 2, 0, false, [0, 0, 0]);
                        self.refresh_hardware();
                    }
                    MENU_EXIT => {
                        self.force_quit = true;
                        DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
        }

        fn render_shortcuts(&mut self, ui: &mut Ui<'_>, area: Rect, info: &FrameInfo, slide_y: f32) {
            let c = ui.theme.colors;
            let lay = ui.theme.layout;
            let area = Rect::new(area.x, area.y + slide_y, area.w, area.h);

            let (main_pane, insp) = if info.viewport.w >= 920.0 {
                area.split_right(lay.inspector_width + 32.0, 0.0)
            } else {
                (area, Rect::default())
            };

            let (hdr, body) = main_pane.split_top(lay.header_height + 74.0, 0.0);
            ui.hairline_h(hdr.x, hdr.right(), hdr.bottom() - 0.5);

            let h_in = hdr.inset_xy(18.0, 10.0);
            let is_fluent = lay.chrome == ChromeStyle::FluentNavView;
            let (title_block, controls_block) = h_in.split_top(if is_fluent { 52.0 } else { 42.0 }, 8.0);
            let (t1, t2) = title_block.split_top(if is_fluent { 30.0 } else { 22.0 }, 2.0);
            ui.canvas.draw_text("Akko Firmware Shortcuts", t1, if is_fluent { TextStyle::Hero } else { TextStyle::Title }, TextAlign::Left, true, c.text_primary);
            ui.canvas.draw_text(
                &format!("{} entries · Global toggle Ctrl+Alt+K", self.cached_hits.len()),
                t2,
                TextStyle::Caption,
                TextAlign::Left,
                true,
                c.text_muted,
            );

            let (search_r, chips_r) = controls_block.split_top(32.0, 8.0);
            let prev_q = self.search_query.clone();
            if ui.search_box(
                search_r,
                &mut self.search_query,
                "Search Fn combos, Bluetooth, Win/Mac, Battery, Knob...",
                self.search_focused,
            ) {
                self.search_focused = true;
            } else if ui.input.mouse_just_pressed && !ui.is_hovered(search_r) {
                self.search_focused = false;
            }
            if self.search_query != prev_q {
                self.rebuild_shortcut_hits();
            }

            // Category filter chips
            let mut cx = chips_r.x;
            let chip_h = 24.0;
            if ui.filter_chip(Rect::new(cx, chips_r.y, 44.0, chip_h), "All", self.selected_cat.is_none()) {
                self.selected_cat = None;
                self.rebuild_shortcut_hits();
            }
            cx += 50.0;
            for &cat in Category::all().iter().take(7) {
                let lbl = cat.label();
                let short = lbl
                    .split('(')
                    .next()
                    .unwrap_or(lbl)
                    .split('&')
                    .next()
                    .unwrap_or(lbl)
                    .trim();
                let cw = (short.len() as f32 * 7.0 + 18.0).clamp(52.0, 128.0);
                if cx + cw > chips_r.right() {
                    break;
                }
                if ui.filter_chip(Rect::new(cx, chips_r.y, cw, chip_h), short, self.selected_cat == Some(cat)) {
                    self.selected_cat = Some(cat);
                    self.rebuild_shortcut_hits();
                }
                cx += cw + 6.0;
            }

            // Table header
            let col_hdr = Rect::new(body.x, body.y, body.w, 28.0);
            ui.canvas.fill_rect(col_hdr, c.bg_surface.with_alpha(0.65));
            ui.hairline_h(col_hdr.x, col_hdr.right(), col_hdr.bottom() - 0.5);
            let px = body.x + 18.0;
            let act_x = px + 164.0;
            let cat_x = (body.right() - 156.0).max(act_x + 120.0);
            ui.canvas.draw_text("KEYS", Rect::new(px, body.y, 158.0, 28.0), TextStyle::Caption, TextAlign::Left, true, c.text_muted);
            ui.canvas.draw_text("ACTION", Rect::new(act_x, body.y, (cat_x - act_x - 8.0).max(0.0), 28.0), TextStyle::Caption, TextAlign::Left, true, c.text_muted);
            ui.canvas.draw_text("CATEGORY", Rect::new(cat_x, body.y, 140.0, 28.0), TextStyle::Caption, TextAlign::Left, true, c.text_muted);

            let list_r = Rect::new(body.x, body.y + 28.0, body.w, (body.h - 28.0).max(0.0));
            let row_h = lay.row_height;
            let total_h = self.cached_hits.len() as f32 * row_h;
            let scroll = ui.apply_scroll(anim_id("akko_sc_scroll"), list_r, &mut self.scroll_shortcuts, total_h);

            ui.canvas.push_clip(list_r);
            let mut ry = list_r.y - scroll;
            for (idx, hit) in self.cached_hits.iter().enumerate() {
                let row_r = Rect::new(list_r.x, ry, list_r.w - 8.0, row_h);
                if row_r.bottom() >= list_r.y && row_r.y <= list_r.bottom() {
                    let sel = self.selected_shortcut == idx;
                    let hov = ui.is_hovered(row_r);
                    if sel {
                        ui.canvas.fill_rect(row_r, c.bg_active.with_alpha(0.65));
                        ui.canvas.fill_rect(Rect::new(row_r.x, row_r.y + 6.0, 3.0, row_r.h - 12.0), c.accent);
                    } else if hov {
                        ui.canvas.fill_rect(row_r, c.bg_hover.with_alpha(0.38));
                    }
                    ui.apply_reveal(row_r, 0.0, hov, hov && ui.input.mouse_down);
                    ui.hairline_h(row_r.x, row_r.right(), row_r.bottom() - 0.5);

                    let toks = split_key_tokens(&hit.keys);
                    let refs: Vec<&str> = toks.iter().map(|s| s.as_str()).collect();
                    let ky = ry + (row_h - 21.0) * 0.5;
                    if refs.len() <= 3 && hit.keys.len() <= 20 {
                        ui.key_chord(px, ky, &refs);
                    } else {
                        ui.canvas.draw_text(&hit.keys, Rect::new(px, ry, 156.0, row_h), TextStyle::Mono, TextAlign::Left, true, c.text_primary);
                    }

                    ui.canvas.draw_text(
                        &hit.title,
                        Rect::new(act_x, ry, (cat_x - act_x - 10.0).max(0.0), row_h),
                        if sel { TextStyle::BodyStrong } else { TextStyle::Body },
                        TextAlign::Left,
                        true,
                        if sel { c.text_primary } else { c.text_secondary },
                    );
                    ui.canvas.draw_text(
                        &hit.category,
                        Rect::new(cat_x, ry, 138.0, row_h),
                        TextStyle::Caption,
                        TextAlign::Left,
                        true,
                        c.text_muted,
                    );

                    if ui.clicked(row_r) {
                        self.selected_shortcut = idx;
                    }
                }
                ry += row_h;
            }
            ui.canvas.pop_clip();

            // Right Detail Inspector
            if insp.w > 1.0 {
                ui.canvas.fill_rect(insp, c.bg_surface);
                ui.hairline_v(insp.x + 0.5, insp.y, insp.bottom());
                let mut y = insp.y + 14.0;
                ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 20.0), "SHORTCUT INSPECTOR");
                y += 26.0;

                if let Some(hit) = self.cached_hits.get(self.selected_shortcut) {
                    ui.canvas.draw_text(&hit.title, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 26.0), TextStyle::Heading, TextAlign::Left, true, c.text_primary);
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Keys", &hit.keys);
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "OS Scope", &hit.os_scope);
                    y += 30.0;
                    if let Some(ref hold) = hit.hold_duration {
                        ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Trigger", hold);
                        y += 30.0;
                    }
                    if let Some(ref op) = hit.hid_opcode {
                        ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "HID Opcode", op);
                        y += 30.0;
                    }
                    y += 10.0;
                    ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 18.0), "LED FEEDBACK");
                    y += 20.0;
                    ui.canvas.draw_text(&hit.led_feedback, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 56.0), TextStyle::Body, TextAlign::Left, false, c.accent_secondary);
                    y += 62.0;
                    ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 18.0), "DETAILS");
                    y += 20.0;
                    ui.canvas.draw_text(&hit.details, Rect::new(insp.x + 14.0, y, insp.w - 28.0, (insp.bottom() - y - 14.0).max(40.0)), TextStyle::Body, TextAlign::Left, false, c.text_secondary);
                }
            }
        }

        fn render_leds(&mut self, ui: &mut Ui<'_>, area: Rect, info: &FrameInfo, slide_y: f32) {
            let c = ui.theme.colors;
            let lay = ui.theme.layout;
            let area = Rect::new(area.x, area.y + slide_y, area.w, area.h);

            let (main_pane, insp) = if info.viewport.w >= 860.0 {
                area.split_right(lay.inspector_width + 20.0, 0.0)
            } else {
                (area, Rect::default())
            };

            let (hdr, body) = main_pane.split_top(lay.header_height, 0.0);
            ui.hairline_h(hdr.x, hdr.right(), hdr.bottom() - 0.5);
            let h_in = hdr.inset_xy(lay.pane_padding, 10.0);
            let is_fluent = lay.chrome == ChromeStyle::FluentNavView;
            let (t1, t2) = h_in.split_top(if is_fluent { 32.0 } else { 22.0 }, 2.0);
            ui.canvas.draw_text("RGB & LED Effects Deck", t1, if is_fluent { TextStyle::Hero } else { TextStyle::Title }, TextAlign::Left, true, c.text_primary);
            ui.canvas.draw_text("23 onboard effects + live HID 0x07 SET_LEDPARAM · Hover pads for Fluent Reveal", t2, TextStyle::Caption, TextAlign::Left, true, c.text_muted);

            let effects = all_led_effects();
            let max_cols = if info.breakpoint == Breakpoint::Expanded { 3 } else { 2 };
            let pad_area = body.inset(lay.pane_padding);
            let (cells, grid_h) = pad_area.adaptive_grid(effects.len(), max_cols, 88.0, 8.0, info.breakpoint);
            let scroll = ui.apply_scroll(anim_id("akko_led_scroll"), body, &mut self.scroll_leds, grid_h + lay.pane_padding * 2.0);

            ui.canvas.push_clip(body);
            for (i, (ef, &rect)) in effects.iter().zip(cells.iter()).enumerate() {
                let shifted = Rect::new(rect.x, rect.y - scroll, rect.w, rect.h);
                if shifted.bottom() >= body.y && shifted.y <= body.bottom() {
                    let idx_s = format!("#{:02} · {}", ef.id, ef.category);
                    if ui.deck_pad(shifted, &idx_s, ef.name, ef.visual_preview, self.selected_led == i) {
                        self.selected_led = i;
                    }
                }
            }
            ui.canvas.pop_clip();

            if insp.w > 1.0 {
                ui.canvas.fill_rect(insp, c.bg_surface);
                ui.hairline_v(insp.x + 0.5, insp.y, insp.bottom());
                let mut y = insp.y + 14.0;
                ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 20.0), "LED INSPECTOR");
                y += 26.0;

                if let Some(ef) = effects.get(self.selected_led) {
                    ui.canvas.draw_text(ef.name, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 24.0), TextStyle::Heading, TextAlign::Left, true, c.text_primary);
                    y += 28.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Mode ID", &format!("#{:02} (0x{:02X})", ef.id, ef.id));
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Category", ef.category);
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "RGB Dazzle", if ef.supports_rgb_dazzle { "Yes" } else { "Single" });
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Side LEDs", &format!("{} modes", all_side_led_effects().len()));
                    y += 38.0;

                    // Hex swatches
                    let mut sx = insp.x + 14.0;
                    for hex in ef.hex_palette.iter().take(6) {
                        if let Some(col) = Color::from_hex_str(hex) {
                            let sr = Rect::new(sx, y, 22.0, 16.0);
                            ui.canvas.fill_rounded_rect(sr, 2.0, col);
                            ui.canvas.stroke_rounded_rect(sr, 2.0, 1.0, c.border);
                            sx += 26.0;
                        }
                    }
                    y += 28.0;

                    ui.canvas.draw_text(ef.description, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 82.0), TextStyle::Body, TextAlign::Left, false, c.text_secondary);
                    y += 90.0;

                    if ui.button(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 34.0), "Apply LED Live (HID 0x07)", ButtonVariant::Primary) {
                        match set_main_led(ef.id, 2, 4, ef.supports_rgb_dazzle, [0, 229, 255]) {
                            Ok(msg) => {
                                self.status_msg = format!("Applied #{:02} {}: {}", ef.id, ef.name, msg);
                                self.hardware = probe_connected_device();
                            }
                            Err(e) => {
                                self.status_msg = format!("HID Apply error: {}", e);
                            }
                        }
                    }
                    y += 44.0;
                    ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 18.0), "ONBOARD COLORS (FN+\\)");
                    y += 22.0;
                    let mut cx = insp.x + 14.0;
                    for cp in all_color_presets().iter().take(8) {
                        let col = Color::rgb(cp.rgb[0], cp.rgb[1], cp.rgb[2]);
                        let sr = Rect::new(cx, y, 22.0, 18.0);
                        ui.canvas.fill_rounded_rect(sr, 2.0, col);
                        ui.canvas.stroke_rounded_rect(sr, 2.0, 1.0, c.border);
                        if ui.clicked(sr) {
                            match set_main_led(ef.id, 2, 4, false, cp.rgb) {
                                Ok(_) => self.status_msg = format!("Applied {} color to {}", cp.name, ef.name),
                                Err(e) => self.status_msg = format!("HID color error: {}", e),
                            }
                        }
                        cx += 26.0;
                    }
                }
            }
        }

        fn render_indicators(&mut self, ui: &mut Ui<'_>, area: Rect, info: &FrameInfo, slide_y: f32) {
            let c = ui.theme.colors;
            let lay = ui.theme.layout;
            let area = Rect::new(area.x, area.y + slide_y, area.w, area.h);

            let (main_pane, insp) = if info.viewport.w >= 860.0 {
                area.split_right(lay.inspector_width + 20.0, 0.0)
            } else {
                (area, Rect::default())
            };

            let (hdr, body) = main_pane.split_top(lay.header_height, 0.0);
            ui.hairline_h(hdr.x, hdr.right(), hdr.bottom() - 0.5);
            let h_in = hdr.inset_xy(lay.pane_padding, 10.0);
            let is_fluent = lay.chrome == ChromeStyle::FluentNavView;
            let (t1, t2) = h_in.split_top(if is_fluent { 32.0 } else { 22.0 }, 2.0);
            ui.canvas.draw_text("Indicators & Battery Meter", t1, if is_fluent { TextStyle::Hero } else { TextStyle::Title }, TextAlign::Left, true, c.text_primary);
            ui.canvas.draw_text("Physical LED blink diagnostics + Fn+Spacebar battery gauge", t2, TextStyle::Caption, TextAlign::Left, true, c.text_muted);

            let inds = all_indicators();
            let bats = all_battery_levels();
            let row_h = lay.row_height;
            let total_h = (inds.len() + bats.len() + 2) as f32 * row_h;
            let scroll = ui.apply_scroll(anim_id("akko_ind_scroll"), body, &mut self.scroll_ind, total_h);

            ui.canvas.push_clip(body);
            let mut ry = body.y + 8.0 - scroll;
            let px = body.x + lay.pane_padding;
            for (i, ind) in inds.iter().enumerate() {
                let rr = Rect::new(body.x, ry, body.w - 8.0, row_h);
                if rr.bottom() >= body.y && rr.y <= body.bottom() {
                    let sel = self.selected_indicator == i;
                    let hov = ui.is_hovered(rr);
                    if sel {
                        ui.canvas.fill_rect(rr, c.bg_active.with_alpha(0.65));
                        ui.canvas.fill_rect(Rect::new(rr.x, rr.y + 6.0, 3.0, rr.h - 12.0), c.accent);
                    } else if hov {
                        ui.canvas.fill_rect(rr, c.bg_hover.with_alpha(0.38));
                    }
                    ui.apply_reveal(rr, 0.0, hov, hov && ui.input.mouse_down);
                    ui.hairline_h(rr.x, rr.right(), rr.bottom() - 0.5);

                    let dot_col = Color::from_hex_str(ind.hex).unwrap_or(c.accent);
                    ui.canvas.fill_circle(px + 5.0, ry + row_h * 0.5, 4.5, dot_col);
                    ui.canvas.draw_text(ind.state_name, Rect::new(px + 18.0, ry, 210.0, row_h), TextStyle::BodyStrong, TextAlign::Left, true, c.text_primary);
                    ui.canvas.draw_text(ind.location, Rect::new(px + 236.0, ry, 140.0, row_h), TextStyle::Mono, TextAlign::Left, true, c.text_secondary);
                    ui.canvas.draw_text(ind.pattern, Rect::new(px + 382.0, ry, (body.right() - px - 394.0).max(0.0), row_h), TextStyle::Caption, TextAlign::Left, true, c.text_muted);

                    if ui.clicked(rr) {
                        self.selected_indicator = i;
                    }
                }
                ry += row_h;
            }

            ry += 12.0;
            ui.pane_label(Rect::new(px, ry, 300.0, 24.0), "WIRELESS BATTERY GAUGE (HOLD FN + SPACEBAR)");
            ry += 28.0;
            for b in bats {
                let rr = Rect::new(body.x, ry, body.w - 8.0, row_h);
                if rr.bottom() >= body.y && rr.y <= body.bottom() {
                    ui.hairline_h(rr.x, rr.right(), rr.bottom() - 0.5);
                    let col = Color::from_hex_str(b.spacebar_hex).unwrap_or(c.success);
                    ui.canvas.fill_rounded_rect(Rect::new(px, ry + 11.0, 18.0, 16.0), 2.0, col);
                    ui.canvas.draw_text(b.range_pct, Rect::new(px + 26.0, ry, 96.0, row_h), TextStyle::Mono, TextAlign::Left, true, c.text_primary);
                    ui.canvas.draw_text(b.status_label, Rect::new(px + 128.0, ry, 180.0, row_h), TextStyle::BodyStrong, TextAlign::Left, true, c.text_secondary);
                    ui.canvas.draw_text(b.number_row_keys, Rect::new(px + 314.0, ry, (body.right() - px - 326.0).max(0.0), row_h), TextStyle::Caption, TextAlign::Left, true, c.text_muted);
                }
                ry += row_h;
            }
            ui.canvas.pop_clip();

            if insp.w > 1.0 {
                ui.canvas.fill_rect(insp, c.bg_surface);
                ui.hairline_v(insp.x + 0.5, insp.y, insp.bottom());
                let mut y = insp.y + 14.0;
                ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 20.0), "INDICATOR DETAILS");
                y += 26.0;
                if let Some(ind) = inds.get(self.selected_indicator) {
                    ui.canvas.draw_text(ind.state_name, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 24.0), TextStyle::Heading, TextAlign::Left, true, c.text_primary);
                    y += 28.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Location", ind.location);
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Color", ind.color);
                    y += 30.0;
                    ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Pattern", ind.pattern);
                    y += 38.0;
                    ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 18.0), "MEANING");
                    y += 20.0;
                    ui.canvas.draw_text(ind.meaning, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 90.0), TextStyle::Body, TextAlign::Left, false, c.text_secondary);
                    y += 96.0;
                    ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 18.0), "TRIGGER / FIX");
                    y += 20.0;
                    ui.canvas.draw_text(ind.trigger_or_fix, Rect::new(insp.x + 14.0, y, insp.w - 28.0, 90.0), TextStyle::Caption, TextAlign::Left, false, c.text_muted);
                }
            }
        }

        fn render_hardware(&mut self, ui: &mut Ui<'_>, area: Rect, info: &FrameInfo, slide_y: f32) {
            let c = ui.theme.colors;
            let lay = ui.theme.layout;
            let area = Rect::new(area.x, area.y + slide_y, area.w, area.h);

            let (main_pane, insp) = if info.viewport.w >= 860.0 {
                area.split_right(lay.inspector_width + 20.0, 0.0)
            } else {
                (area, Rect::default())
            };

            let (hdr, body) = main_pane.split_top(lay.header_height, 0.0);
            ui.hairline_h(hdr.x, hdr.right(), hdr.bottom() - 0.5);
            let h_in = hdr.inset_xy(lay.pane_padding, 10.0);
            let is_fluent = lay.chrome == ChromeStyle::FluentNavView;
            let (t1, t2) = h_in.split_top(if is_fluent { 32.0 } else { 22.0 }, 2.0);
            ui.canvas.draw_text("Live USB HID & Protocol", t1, if is_fluent { TextStyle::Hero } else { TextStyle::Title }, TextAlign::Left, true, c.text_primary);
            ui.canvas.draw_text(&Self::hw_summary(&self.hardware), t2, TextStyle::Mono, TextAlign::Left, true, if self.hardware.connected { c.success } else { c.text_muted });

            let models = all_models();
            let opcodes = all_protocol_opcodes();
            let row_h = lay.row_height;
            let total_rows = self.hardware.all_akko_interfaces.len() + models.len() + opcodes.len() + 4;
            let scroll = ui.apply_scroll(anim_id("akko_hw_scroll"), body, &mut self.scroll_hw, total_rows as f32 * row_h);

            ui.canvas.push_clip(body);
            let mut ry = body.y + 8.0 - scroll;
            let px = body.x + lay.pane_padding;

            ui.pane_label(Rect::new(px, ry, 300.0, 22.0), "DETECTED VID 0x3151 INTERFACES");
            ry += 24.0;
            if self.hardware.all_akko_interfaces.is_empty() {
                ui.canvas.draw_text("No Akko USB-C or 2.4GHz HID dongle detected. Plug in and click Refresh HID.", Rect::new(px, ry, body.w - 40.0, 28.0), TextStyle::Body, TextAlign::Left, true, c.text_muted);
                ry += 34.0;
            } else {
                for (i, d) in self.hardware.all_akko_interfaces.iter().enumerate() {
                    let rr = Rect::new(body.x, ry, body.w - 8.0, row_h);
                    if rr.bottom() >= body.y && rr.y <= body.bottom() {
                        ui.hairline_h(rr.x, rr.right(), rr.bottom() - 0.5);
                        ui.canvas.draw_text(&d.vid_pid, Rect::new(px, ry, 100.0, row_h), TextStyle::Mono, TextAlign::Left, true, c.accent_secondary);
                        ui.canvas.draw_text(&format!("IF={} {}", d.interface_number, d.product), Rect::new(px + 108.0, ry, 220.0, row_h), TextStyle::BodyStrong, TextAlign::Left, true, c.text_primary);
                        ui.canvas.draw_text(&d.guessed_model, Rect::new(px + 336.0, ry, 180.0, row_h), TextStyle::Caption, TextAlign::Left, true, c.text_secondary);
                        if ui.clicked(rr) {
                            self.selected_hw_row = i;
                        }
                    }
                    ry += row_h;
                }
            }

            ry += 12.0;
            ui.pane_label(Rect::new(px, ry, 300.0, 22.0), "SUPPORTED AKKO MODELS");
            ry += 24.0;
            for m in models {
                let rr = Rect::new(body.x, ry, body.w - 8.0, row_h);
                if rr.bottom() >= body.y && rr.y <= body.bottom() {
                    ui.hairline_h(rr.x, rr.right(), rr.bottom() - 0.5);
                    ui.canvas.draw_text(m.name, Rect::new(px, ry, 180.0, row_h), TextStyle::BodyStrong, TextAlign::Left, true, c.text_primary);
                    ui.canvas.draw_text(m.layout, Rect::new(px + 188.0, ry, 110.0, row_h), TextStyle::Mono, TextAlign::Left, true, c.text_secondary);
                    ui.canvas.draw_text(&m.usb_ids.join(", "), Rect::new(px + 304.0, ry, (body.right() - px - 316.0).max(0.0), row_h), TextStyle::Mono, TextAlign::Left, true, c.text_muted);
                }
                ry += row_h;
            }

            ry += 12.0;
            ui.pane_label(Rect::new(px, ry, 300.0, 22.0), "RONGYUAN VID 0x3151 OPCODES");
            ry += 24.0;
            for op in opcodes {
                let rr = Rect::new(body.x, ry, body.w - 8.0, row_h);
                if rr.bottom() >= body.y && rr.y <= body.bottom() {
                    ui.hairline_h(rr.x, rr.right(), rr.bottom() - 0.5);
                    ui.canvas.draw_text(op.hex, Rect::new(px, ry, 72.0, row_h), TextStyle::Mono, TextAlign::Left, true, c.accent_secondary);
                    ui.canvas.draw_text(op.name, Rect::new(px + 78.0, ry, 165.0, row_h), TextStyle::BodyStrong, TextAlign::Left, true, c.text_primary);
                    ui.canvas.draw_text(op.payload_layout, Rect::new(px + 250.0, ry, (body.right() - px - 262.0).max(0.0), row_h), TextStyle::Caption, TextAlign::Left, true, c.text_muted);
                }
                ry += row_h;
            }
            ui.canvas.pop_clip();

            if insp.w > 1.0 {
                ui.canvas.fill_rect(insp, c.bg_surface);
                ui.hairline_v(insp.x + 0.5, insp.y, insp.bottom());
                let mut y = insp.y + 14.0;
                ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 20.0), "HARDWARE ACTIONS");
                y += 28.0;
                if ui.button(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 34.0), "Refresh Live HID", ButtonVariant::Primary) {
                    self.refresh_hardware();
                }
                y += 46.0;
                ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Status", if self.hardware.connected { "Connected" } else { "Offline" });
                y += 30.0;
                ui.prop_kv_row(Rect::new(insp.x, y, insp.w, 30.0), "Interfaces", &self.hardware.all_akko_interfaces.len().to_string());
                y += 30.0;
                ui.prop_kv_row(
                    Rect::new(insp.x, y, insp.w, 30.0),
                    "Battery",
                    &self.hardware.battery_percent.map(|b| format!("{}%", b)).unwrap_or_else(|| "-".into()),
                );
                y += 30.0;
                ui.prop_kv_row(
                    Rect::new(insp.x, y, insp.w, 30.0),
                    "Firmware",
                    self.hardware.firmware_version.as_deref().unwrap_or("-"),
                );
            }
        }

        fn render_themes(&mut self, ui: &mut Ui<'_>, area: Rect, info: &FrameInfo, slide_y: f32) {
            let c = ui.theme.colors;
            let lay = ui.theme.layout;
            let area = Rect::new(area.x, area.y + slide_y, area.w, area.h);

            let (main_pane, insp) = if info.viewport.w >= 860.0 {
                area.split_right(lay.inspector_width, 0.0)
            } else {
                (area, Rect::default())
            };

            let (hdr, body) = main_pane.split_top(lay.header_height, 0.0);
            ui.hairline_h(hdr.x, hdr.right(), hdr.bottom() - 0.5);
            let h_in = hdr.inset_xy(lay.pane_padding, 10.0);
            let is_fluent = lay.chrome == ChromeStyle::FluentNavView;
            let (t1, t2) = h_in.split_top(if is_fluent { 32.0 } else { 22.0 }, 2.0);
            ui.canvas.draw_text("Theme, Layout & Effects", t1, if is_fluent { TextStyle::Hero } else { TextStyle::Title }, TextAlign::Left, true, c.text_primary);
            ui.canvas.draw_text("Powered by kuro-ui · Switch between Win10 Fluent Acrylic, Omatsuri, and Zed", t2, TextStyle::Caption, TextAlign::Left, true, c.text_muted);

            let content = body.inset(lay.pane_padding);
            let (cells, _) = content.adaptive_grid(ThemePreset::ALL.len(), 2, 100.0, 10.0, info.breakpoint);
            for (&preset, &rect) in ThemePreset::ALL.iter().zip(cells.iter()) {
                let p = Theme::resolve(preset);
                let sel = self.theme_preset == preset;
                let hov = ui.is_hovered(rect);
                let down = hov && ui.input.mouse_down;

                if ui.theme.effects.depth_shadows && (sel || hov) {
                    ui.canvas.draw_soft_shadow(rect, ui.theme.radius.md, ui.theme.is_dark);
                }
                ui.canvas.fill_rounded_rect(rect, ui.theme.radius.md, p.colors.bg_surface);
                ui.canvas.stroke_rounded_rect(rect, ui.theme.radius.md, if sel { 2.0 } else { 1.0 }, if sel { c.accent } else { p.colors.border_strong });
                ui.apply_reveal(rect, ui.theme.radius.md, hov, down);

                let inner = rect.inset_xy(12.0, 10.0);
                let (thumb, text_col) = inner.split_left(58.0, 12.0);
                ui.canvas.fill_rounded_rect(thumb, 2.0, p.colors.bg_canvas);
                ui.canvas.stroke_rounded_rect(thumb, 2.0, 1.0, p.colors.border_strong);
                match p.layout.chrome {
                    ChromeStyle::FluentNavView => {
                        let rail = Rect::new(thumb.x + 1.0, thumb.y + 1.0, 16.0, thumb.h - 2.0);
                        ui.canvas.fill_rect(rail, p.colors.bg_sidebar);
                        ui.canvas.fill_rect(Rect::new(rail.x + 2.0, rail.y + 16.0, 2.0, 10.0), p.colors.accent);
                    }
                    ChromeStyle::TopTabStrip => {
                        let bar = Rect::new(thumb.x + 1.0, thumb.y + 1.0, thumb.w - 2.0, 11.0);
                        ui.canvas.fill_rect(bar, p.colors.bg_sidebar);
                        ui.canvas.fill_rect(Rect::new(bar.x + 10.0, bar.bottom() - 2.0, 14.0, 2.0), p.colors.accent);
                    }
                }
                let (top, rest) = text_col.split_top(20.0, 2.0);
                let (sub, sw_row) = rest.split_top(18.0, 8.0);
                ui.canvas.draw_text(preset.label(), top, TextStyle::BodyStrong, TextAlign::Left, true, p.colors.text_primary);
                ui.canvas.draw_text(preset.subtitle(), sub, TextStyle::Caption, TextAlign::Left, true, p.colors.text_muted);

                let mut sx = sw_row.x;
                for col in [p.colors.bg_canvas, p.colors.bg_sidebar, p.colors.border_strong, p.colors.text_primary, p.colors.accent] {
                    let sr = Rect::new(sx, sw_row.y, 16.0, 14.0);
                    ui.canvas.fill_rounded_rect(sr, 2.0, col);
                    sx += 20.0;
                }
                if ui.clicked(rect) {
                    self.theme_preset = preset;
                    self.override_acrylic = None;
                    self.override_reveal = None;
                    self.status_msg = format!("Theme -> {}", preset.label());
                }
            }

            if insp.w > 1.0 {
                ui.canvas.fill_rect(insp, c.bg_surface);
                ui.hairline_v(insp.x + 0.5, insp.y, insp.bottom());
                let mut y = insp.y + 14.0;
                ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 20.0), "LIVE EFFECTS");
                y += 26.0;

                let mut acrylic_on = ui.theme.effects.backdrop == BackdropEffect::Acrylic;
                if ui.prop_toggle_row(Rect::new(insp.x, y, insp.w, 46.0), "Win10 Acrylic", "DWM blur + micro-noise", &mut acrylic_on) {
                    self.override_acrylic = Some(acrylic_on);
                }
                y += 46.0;
                let mut reveal_on = ui.theme.effects.reveal_highlight;
                if ui.prop_toggle_row(Rect::new(insp.x, y, insp.w, 46.0), "Reveal Highlight", "Cursor radial light", &mut reveal_on) {
                    self.override_reveal = Some(reveal_on);
                }
                y += 46.0;
                ui.prop_toggle_row(Rect::new(insp.x, y, insp.w, 46.0), "Sync Windows Accent", "Use DWM AccentColor", &mut self.sync_os_accent);
                y += 58.0;
                ui.pane_label(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 20.0), concat!("UPDATES · v", env!("CARGO_PKG_VERSION")));
                y += 26.0;
                let mut auto_on = self.auto_update_on;
                if ui.prop_toggle_row(Rect::new(insp.x, y, insp.w, 46.0), "Automatic Updates", "Signed GitHub releases", &mut auto_on) {
                    self.set_auto_update(auto_on);
                }
                y += 54.0;
                if ui.button(Rect::new(insp.x + 14.0, y, insp.w - 28.0, 32.0), "Check for Updates", ButtonVariant::Secondary) {
                    update::check_now(self.hwnd as isize);
                }
            }
        }
    }

    impl KuroApp for AkkoDeckUi {
        fn title(&self) -> &str {
            "Akko Deck — Shortcuts, RGB LEDs & Live HID"
        }

        fn window_class(&self) -> &str {
            "AkkoDeckWinClass"
        }

        fn initial_size(&self) -> (u32, u32) {
            (1180, 720)
        }

        fn start_hidden(&self) -> bool {
            self.start_hidden
        }

        fn theme_preset(&self) -> ThemePreset {
            self.theme_preset
        }

        fn custom_theme(&self) -> Option<Theme> {
            Some(self.resolved_theme())
        }

        fn on_init(&mut self, hwnd: isize) {
            let h = hwnd as HWND;
            self.hwnd = h;
            unsafe {
                RegisterHotKey(h, HOTKEY_TOGGLE, MOD_CONTROL | MOD_ALT, 'K' as u32);
            }
            add_tray_icon(h);
            update::start_auto(hwnd);
        }

        fn on_close_request(&mut self, hwnd: isize) -> bool {
            if self.force_quit {
                true
            } else {
                unsafe {
                    ShowWindow(hwnd as HWND, SW_HIDE);
                }
                false
            }
        }

        fn on_destroy(&mut self, hwnd: isize) {
            let h = hwnd as HWND;
            unsafe {
                UnregisterHotKey(h, HOTKEY_TOGGLE);
            }
            remove_tray_icon(h);
        }

        fn on_native_msg(
            &mut self,
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> Option<isize> {
            let h = hwnd as HWND;
            match msg {
                update::WM_UPDATE_STATUS => {
                    if let Some(text) = update::take_status() {
                        self.status_msg = text;
                    }
                    Some(0)
                }
                update::WM_UPDATE_INSTALLED => {
                    // WM_CLOSE (not DestroyWindow here) so on_destroy runs.
                    if !self.force_quit {
                        self.force_quit = true;
                        unsafe {
                            PostMessageW(h, WM_CLOSE, 0, 0);
                        }
                    }
                    Some(0)
                }
                WM_HOTKEY => {
                    if wparam as i32 == HOTKEY_TOGGLE {
                        unsafe {
                            ShowWindow(h, SW_RESTORE);
                            ShowWindow(h, SW_SHOW);
                            SetForegroundWindow(h);
                        }
                    }
                    Some(0)
                }
                WM_TRAYICON => {
                    let ev = (lparam & 0xFFFF) as u32;
                    if ev == WM_RBUTTONUP {
                        self.show_tray_menu(h);
                    } else if ev == WM_LBUTTONDBLCLK || ev == 0x0201 {
                        unsafe {
                            ShowWindow(h, SW_RESTORE);
                            ShowWindow(h, SW_SHOW);
                            SetForegroundWindow(h);
                        }
                    }
                    Some(0)
                }
                _ => None,
            }
        }

        fn on_key_down(&mut self, vk: u32, ctrl: bool) {
            if self.search_focused {
                if vk == 0x08 {
                    self.search_query.pop();
                    self.rebuild_shortcut_hits();
                    return;
                }
                if vk == 0x1B {
                    self.search_query.clear();
                    self.search_focused = false;
                    self.rebuild_shortcut_hits();
                    return;
                }
            }
            if ctrl {
                match vk {
                    0x31 => self.active_tab = 0,
                    0x32 => self.active_tab = 1,
                    0x33 => self.active_tab = 2,
                    0x34 => self.active_tab = 3,
                    0x35 => self.active_tab = 4,
                    0x42 => self.nav_expanded = !self.nav_expanded,
                    0x46 => {
                        self.active_tab = 0;
                        self.search_focused = true;
                    }
                    0x54 => {
                        self.theme_preset = self.theme_preset.next();
                        self.override_acrylic = None;
                        self.override_reveal = None;
                        self.status_msg = format!("Theme -> {}", self.theme_preset.label());
                    }
                    _ => {}
                }
            }
        }

        fn on_char(&mut self, ch: char) {
            if self.search_focused && !ch.is_control() && self.search_query.len() < 48 {
                self.search_query.push(ch);
                self.rebuild_shortcut_hits();
            }
        }

        fn render(&mut self, ui: &mut Ui<'_>, info: &FrameInfo) {
            let shell = ui.app_shell(
                info.viewport,
                "Akko Deck",
                NAV_ITEMS,
                &mut self.active_tab,
                &mut self.nav_expanded,
                self.theme_preset.label(),
                info.breakpoint,
                info.is_maximized,
                info.is_focused,
            );

            if shell.theme_cycled {
                self.theme_preset = self.theme_preset.next();
                self.override_acrylic = None;
                self.override_reveal = None;
                self.status_msg = format!("Theme -> {}", self.theme_preset.label());
            }

            let slide_y = ui.page_entrance_offset();
            ui.canvas.push_clip(shell.content);
            match self.active_tab {
                0 => self.render_shortcuts(ui, shell.content, info, slide_y),
                1 => self.render_leds(ui, shell.content, info, slide_y),
                2 => self.render_indicators(ui, shell.content, info, slide_y),
                3 => self.render_hardware(ui, shell.content, info, slide_y),
                _ => self.render_themes(ui, shell.content, info, slide_y),
            }
            ui.canvas.pop_clip();

            ui.status_bar(
                shell.status_bar,
                &self.status_msg,
                &format!(
                    "{} · {}",
                    if self.hardware.connected { "HID Live" } else { "HID Offline" },
                    self.theme_preset.label()
                ),
                if self.hardware.connected { Tone::Success } else { Tone::Neutral },
            );
        }
    }

    pub fn run_gui() {
        let hidden = std::env::args().skip(1).any(|a| a == "--minimized");
        let _ = run(AkkoDeckUi::new(hidden));
    }
}

#[cfg(windows)]
fn main() {
    win_app::run_gui();
}
