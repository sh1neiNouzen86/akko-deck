use akko_core::{
    all_battery_levels, all_color_presets, all_indicators, all_led_effects, all_models,
    all_protocol_opcodes, all_side_led_effects, probe_connected_device, query_shortcuts,
    set_main_led, Category, HidProbeReport, LedEffect, OsScope, QueryFilter, SearchHit,
};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table, Tabs, Wrap},
    Frame, Terminal,
};
use std::io;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Shortcuts = 0,
    Leds = 1,
    Indicators = 2,
    Hardware = 3,
    ModelsProtocol = 4,
}

impl Tab {
    fn titles() -> Vec<&'static str> {
        vec![
            " [1] All Shortcuts ",
            " [2] LEDs & RGB ",
            " [3] Indicators & Battery ",
            " [4] Live Hardware HID ",
            " [5] Models & Protocol ",
        ]
    }

    fn from_index(i: usize) -> Self {
        match i % 5 {
            0 => Tab::Shortcuts,
            1 => Tab::Leds,
            2 => Tab::Indicators,
            3 => Tab::Hardware,
            _ => Tab::ModelsProtocol,
        }
    }
}

struct App {
    tab: Tab,
    search_mode: bool,
    query: String,
    category_idx: Option<usize>,
    os_idx: usize, // 0=All, 1=Win, 2=Mac, 3=Linux
    hits: Vec<SearchHit>,
    list_state: ListState,
    led_effects: Vec<LedEffect>,
    led_state: ListState,
    ind_state: ListState,
    model_state: ListState,
    hw_scroll: u16,
    hardware: HidProbeReport,
    status_msg: String,
}

impl App {
    fn new(initial_query: Option<String>) -> Self {
        let hardware = probe_connected_device();
        let status_msg = if hardware.connected {
            let model = hardware
                .target_interface
                .as_ref()
                .map(|t| t.guessed_model.clone())
                .unwrap_or_else(|| "Akko HID".into());
            let bat = hardware
                .battery_percent
                .map(|b| format!(" | Battery {}%", b))
                .unwrap_or_default();
            format!("LIVE: {}{}", model, bat)
        } else {
            "Offline Mode (plug in USB-C or 2.4GHz dongle for live VID 0x3151 HID telemetry)".into()
        };

        let mut app = Self {
            tab: Tab::Shortcuts,
            search_mode: false,
            query: initial_query.unwrap_or_default(),
            category_idx: None,
            os_idx: 0,
            hits: Vec::new(),
            list_state: ListState::default(),
            led_effects: all_led_effects(),
            led_state: ListState::default(),
            ind_state: ListState::default(),
            model_state: ListState::default(),
            hw_scroll: 0,
            hardware,
            status_msg,
        };
        app.led_state.select(Some(0));
        app.ind_state.select(Some(0));
        app.model_state.select(Some(0));
        app.refresh_hits();
        app
    }

    fn current_category(&self) -> Option<Category> {
        self.category_idx.and_then(|i| Category::all().get(i).copied())
    }

    fn current_os(&self) -> OsScope {
        match self.os_idx % 4 {
            0 => OsScope::All,
            1 => OsScope::Windows,
            2 => OsScope::Mac,
            _ => OsScope::Linux,
        }
    }

    fn refresh_hits(&mut self) {
        self.hits = query_shortcuts(&QueryFilter {
            query: if self.query.is_empty() {
                None
            } else {
                Some(self.query.clone())
            },
            category: self.current_category(),
            model: None,
            os: Some(self.current_os()),
            include_all_sections: true,
        });
        if self.hits.is_empty() {
            self.list_state.select(None);
        } else {
            self.list_state.select(Some(0));
        }
    }

    fn move_selection(&mut self, delta: isize) {
        match self.tab {
            Tab::Shortcuts => {
                let len = self.hits.len();
                if len == 0 {
                    return;
                }
                let cur = self.list_state.selected().unwrap_or(0) as isize;
                let next = (cur + delta).rem_euclid(len as isize) as usize;
                self.list_state.select(Some(next));
            }
            Tab::Leds => {
                let len = self.led_effects.len();
                let cur = self.led_state.selected().unwrap_or(0) as isize;
                let next = (cur + delta).rem_euclid(len as isize) as usize;
                self.led_state.select(Some(next));
            }
            Tab::Indicators => {
                let len = all_indicators().len();
                let cur = self.ind_state.selected().unwrap_or(0) as isize;
                let next = (cur + delta).rem_euclid(len as isize) as usize;
                self.ind_state.select(Some(next));
            }
            Tab::Hardware => {
                if delta > 0 {
                    self.hw_scroll = self.hw_scroll.saturating_add(delta as u16);
                } else {
                    self.hw_scroll = self.hw_scroll.saturating_sub((-delta) as u16);
                }
            }
            Tab::ModelsProtocol => {
                let len = all_models().len();
                let cur = self.model_state.selected().unwrap_or(0) as isize;
                let next = (cur + delta).rem_euclid(len as isize) as usize;
                self.model_state.select(Some(next));
            }
        }
    }
}

pub fn run_tui(initial_query: Option<String>) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(initial_query);

    let updates = crate::update::spawn_background();

    let res = loop {
        if let Ok(message) = updates.try_recv() {
            app.status_msg = message;
        }
        terminal.draw(|f| draw_ui(f, &mut app))?;

        if event::poll(std::time::Duration::from_millis(120))? {
            if let Event::Key(key) = event::read()? {
                if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                    break Ok(());
                }

                if app.search_mode {
                    match key.code {
                        KeyCode::Esc | KeyCode::Enter => {
                            app.search_mode = false;
                        }
                        KeyCode::Backspace => {
                            app.query.pop();
                            app.refresh_hits();
                        }
                        KeyCode::Char(c) => {
                            app.query.push(c);
                            app.refresh_hits();
                        }
                        _ => {}
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break Ok(()),
                    KeyCode::Char('1') => app.tab = Tab::Shortcuts,
                    KeyCode::Char('2') => app.tab = Tab::Leds,
                    KeyCode::Char('3') => app.tab = Tab::Indicators,
                    KeyCode::Char('4') => app.tab = Tab::Hardware,
                    KeyCode::Char('5') => app.tab = Tab::ModelsProtocol,
                    KeyCode::Tab => {
                        app.tab = Tab::from_index((app.tab as usize) + 1);
                    }
                    KeyCode::BackTab => {
                        app.tab = Tab::from_index((app.tab as usize) + 4);
                    }
                    KeyCode::Char('/') => {
                        app.tab = Tab::Shortcuts;
                        app.search_mode = true;
                    }
                    KeyCode::Char('x') => {
                        app.query.clear();
                        app.category_idx = None;
                        app.os_idx = 0;
                        app.refresh_hits();
                        app.status_msg = "Cleared all filters — showing 100% of items".into();
                    }
                    KeyCode::Char('c') => {
                        app.tab = Tab::Shortcuts;
                        let total = Category::all().len();
                        app.category_idx = match app.category_idx {
                            None => Some(0),
                            Some(i) if i + 1 < total => Some(i + 1),
                            _ => None,
                        };
                        app.refresh_hits();
                    }
                    KeyCode::Char('o') => {
                        app.tab = Tab::Shortcuts;
                        app.os_idx = (app.os_idx + 1) % 4;
                        app.refresh_hits();
                    }
                    KeyCode::Char('r') => {
                        app.hardware = probe_connected_device();
                        app.status_msg = if app.hardware.connected {
                            format!(
                                "Re-probed LIVE hardware: {} (bat: {:?}%)",
                                app.hardware
                                    .target_interface
                                    .as_ref()
                                    .map(|t| t.vid_pid.as_str())
                                    .unwrap_or("?"),
                                app.hardware.battery_percent
                            )
                        } else {
                            "Re-probed: No VID 0x3151 device found".into()
                        };
                    }
                    KeyCode::Char('a') | KeyCode::Enter if app.tab == Tab::Leds => {
                        if let Some(idx) = app.led_state.selected() {
                            if let Some(eff) = app.led_effects.get(idx) {
                                match set_main_led(eff.id, 2, 4, eff.supports_rgb_dazzle, [0, 229, 255]) {
                                    Ok(msg) => {
                                        app.status_msg = msg;
                                        app.hardware = probe_connected_device();
                                    }
                                    Err(e) => {
                                        app.status_msg = format!("LED Apply Error: {}", e);
                                    }
                                }
                            }
                        }
                    }
                    KeyCode::Down | KeyCode::Char('j') => app.move_selection(1),
                    KeyCode::Up | KeyCode::Char('k') => app.move_selection(-1),
                    KeyCode::PageDown => app.move_selection(8),
                    KeyCode::PageUp => app.move_selection(-8),
                    _ => {}
                }
            }
        }
    };

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    res
}

fn draw_ui(f: &mut Frame, app: &mut App) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(f.area());

    // Top Header Tabs
    let titles: Vec<Line> = Tab::titles().into_iter().map(Line::from).collect();
    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled(
                    " ⌨ AKKO DECK — Full Firmware Shortcuts, LEDs, Indicators & Live HID (No Hiding) ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .select(app.tab as usize)
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    f.render_widget(tabs, outer[0]);

    match app.tab {
        Tab::Shortcuts => draw_shortcuts_tab(f, app, outer[1]),
        Tab::Leds => draw_leds_tab(f, app, outer[1]),
        Tab::Indicators => draw_indicators_tab(f, app, outer[1]),
        Tab::Hardware => draw_hardware_tab(f, app, outer[1]),
        Tab::ModelsProtocol => draw_models_tab(f, app, outer[1]),
    }

    // Bottom Status & Help Bar
    let help = if app.search_mode {
        " SEARCHING: Type to filter across ALL keys, LEDs, indicators & opcodes | [Enter/Esc] Done "
    } else if app.tab == Tab::Leds {
        " [↑/↓] Select LED | [Enter/a] Apply Live to Keyboard (HID 0x07) | [1-5/Tab] Switch Tab | [r] Re-probe HID | [q] Quit "
    } else {
        " [/] Search | [c] Category | [o] OS | [x] Clear Filters | [r] Re-probe HID | [1-5/Tab] Tabs | [↑/↓] Scroll | [q] Quit "
    };

    let footer = Paragraph::new(vec![
        Line::from(Span::styled(
            format!(" {} ", app.status_msg),
            Style::default().fg(Color::Green),
        )),
        Line::from(Span::styled(
            help,
            Style::default().fg(Color::Black).bg(Color::Gray),
        )),
    ]);
    f.render_widget(footer, outer[2]);
}

fn draw_shortcuts_tab(f: &mut Frame, app: &mut App, area: Rect) {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(6)])
        .split(area);

    let cat_label = app
        .current_category()
        .map(|c| c.label())
        .unwrap_or("ALL Categories (Zero Hiding)");
    let search_title = if app.search_mode {
        " Search [ACTIVE — type now] "
    } else {
        " Search (press '/' to query anything) "
    };
    let search_bar = Paragraph::new(Line::from(vec![
        Span::styled(" Query: ", Style::default().fg(Color::Yellow)),
        Span::styled(
            if app.query.is_empty() {
                "<all items shown>"
            } else {
                &app.query
            },
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("   |   "),
        Span::styled("Category [c]: ", Style::default().fg(Color::Cyan)),
        Span::raw(cat_label),
        Span::raw("   |   "),
        Span::styled("OS [o]: ", Style::default().fg(Color::Magenta)),
        Span::raw(app.current_os().label()),
        Span::raw(format!("   |   Matches: {}", app.hits.len())),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(search_title)
            .border_style(if app.search_mode {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default().fg(Color::DarkGray)
            }),
    );
    f.render_widget(search_bar, v[0]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(v[1]);

    let items: Vec<ListItem> = app
        .hits
        .iter()
        .map(|h| {
            let badge_color = match h.kind {
                "led-effect" => Color::Magenta,
                "indicator" => Color::Yellow,
                "battery-led" => Color::Green,
                _ => Color::Cyan,
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:<24} ", h.keys),
                    Style::default()
                        .fg(badge_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(&h.title),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Shortcuts, LEDs & Indicators ({}) ", app.hits.len())),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, cols[0], &mut app.list_state);

    // Full Unhidden Detail Pane
    let detail_lines = if let Some(sel) = app.list_state.selected().and_then(|i| app.hits.get(i)) {
        let mut lines = vec![
            Line::from(vec![
                Span::styled("KEYS        : ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(&sel.keys, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(vec![
                Span::styled("ACTION      : ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(&sel.title, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(vec![
                Span::styled("CATEGORY    : ", Style::default().fg(Color::Cyan)),
                Span::raw(format!("{}  [{}]", sel.category, sel.kind)),
            ]),
            Line::from(vec![
                Span::styled("OS SCOPE    : ", Style::default().fg(Color::Cyan)),
                Span::raw(&sel.os_scope),
            ]),
        ];
        if !sel.alt_keys.is_empty() {
            lines.push(Line::from(vec![
                Span::styled("ALT KEYS    : ", Style::default().fg(Color::Cyan)),
                Span::styled(sel.alt_keys.join("  |  "), Style::default().fg(Color::LightCyan)),
            ]));
        }
        if let Some(ref hold) = sel.hold_duration {
            lines.push(Line::from(vec![
                Span::styled("HOLD/TRIGGER: ", Style::default().fg(Color::Cyan)),
                Span::styled(hold, Style::default().fg(Color::LightYellow)),
            ]));
        }
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::styled("LED FEEDBACK: ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::styled(&sel.led_feedback, Style::default().fg(Color::LightMagenta)),
        ]));
        if let Some(ref op) = sel.hid_opcode {
            lines.push(Line::from(vec![
                Span::styled("HID OPCODE  : ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::styled(op, Style::default().fg(Color::LightGreen)),
            ]));
        }
        lines.push(Line::raw(""));
        lines.push(Line::from(Span::styled(
            "FULL DETAILS (NO HIDING):",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::raw(&sel.details)));
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::styled("MODELS      : ", Style::default().fg(Color::Gray)),
            Span::raw(sel.models.join(", ")),
        ]));
        lines.push(Line::from(vec![
            Span::styled("TAGS        : ", Style::default().fg(Color::Gray)),
            Span::raw(sel.tags.join(", ")),
        ]));
        lines
    } else {
        vec![Line::from("No matching items. Press 'x' to reset filters.")]
    };

    let detail = Paragraph::new(detail_lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Full Unredacted Inspector "),
        );
    f.render_widget(detail, cols[1]);
}

fn draw_leds_tab(f: &mut Frame, app: &mut App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(area);

    let items: Vec<ListItem> = app
        .led_effects
        .iter()
        .map(|e| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("#{:02} ", e.id),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<24} ", e.name),
                    Style::default().fg(Color::Cyan),
                ),
                Span::styled(e.visual_preview, Style::default().fg(Color::Magenta)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" All 23 Main RGB Effects ([Enter/a] Apply Live via HID 0x07) "),
        )
        .highlight_style(Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, cols[0], &mut app.led_state);

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(30), Constraint::Percentage(28)])
        .split(cols[1]);

    // Selected LED detail
    let sel_lines = if let Some(e) = app.led_state.selected().and_then(|i| app.led_effects.get(i)) {
        vec![
            Line::from(vec![
                Span::styled(format!("Mode #{:02}: {}", e.id, e.name), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(format!("  [{}]", e.category)),
            ]),
            Line::from(format!("Preview : {}", e.visual_preview)),
            Line::from(format!("Aliases : {}", e.aliases.join(", "))),
            Line::from(format!(
                "Flags   : SingleColor={} | Dazzle={} | Speed={} | Direction={}",
                e.supports_single_color, e.supports_rgb_dazzle, e.supports_speed, e.supports_direction
            )),
            Line::from(format!("Palette : {}", e.hex_palette.join("  "))),
            Line::raw(""),
            Line::from(e.description),
        ]
    } else {
        vec![]
    };
    f.render_widget(
        Paragraph::new(sel_lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Selected Main RGB Effect ")),
        right[0],
    );

    // Side LED effects
    let side_lines: Vec<Line> = all_side_led_effects()
        .into_iter()
        .map(|s| {
            Line::from(vec![
                Span::styled(format!("#{} {} ", s.id, s.name), Style::default().fg(Color::LightCyan)),
                Span::raw(format!("— {}", s.shortcut_hint)),
            ])
        })
        .collect();
    f.render_widget(
        Paragraph::new(side_lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Side / Underglow RGB Modes (Fn+LCtrl / Z / X) ")),
        right[1],
    );

    // Onboard Color Presets
    let color_lines: Vec<Line> = all_color_presets()
        .into_iter()
        .map(|c| {
            Line::from(vec![
                Span::styled(
                    format!("■ #{:02} {:<16} ", c.index, c.name),
                    Style::default().fg(Color::Rgb(c.rgb[0], c.rgb[1], c.rgb[2])),
                ),
                Span::raw(format!("{}  {}", c.hex, c.note)),
            ])
        })
        .collect();
    f.render_widget(
        Paragraph::new(color_lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Onboard 7/8 Color Presets + Dazzle (Fn+\\) ")),
        right[2],
    );
}

fn draw_indicators_tab(f: &mut Frame, app: &mut App, area: Rect) {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
        .split(v[0]);

    let inds = all_indicators();
    let items: Vec<ListItem> = inds
        .iter()
        .map(|i| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<28} ", i.state_name), Style::default().fg(Color::Yellow)),
                Span::styled(i.pattern, Style::default().fg(Color::Cyan)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" Every LED Indicator & Blink Pattern "))
        .highlight_style(Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, cols[0], &mut app.ind_state);

    let sel_lines = if let Some(ind) = app.ind_state.selected().and_then(|i| inds.get(i)) {
        vec![
            Line::from(vec![
                Span::styled("STATE    : ", Style::default().fg(Color::Cyan)),
                Span::styled(ind.state_name, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(format!("LOCATION : {}", ind.location)),
            Line::from(format!("COLOR    : {} ({})", ind.color, ind.hex)),
            Line::from(format!("PATTERN  : {}", ind.pattern)),
            Line::raw(""),
            Line::from(vec![
                Span::styled("MEANING  : ", Style::default().fg(Color::Green)),
                Span::raw(ind.meaning),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::styled("TRIGGER / FIX: ", Style::default().fg(Color::Magenta)),
                Span::raw(ind.trigger_or_fix),
            ]),
            Line::raw(""),
            Line::from(format!("MODELS   : {}", ind.models.join(", "))),
        ]
    } else {
        vec![]
    };
    f.render_widget(
        Paragraph::new(sel_lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Indicator Decoder ")),
        cols[1],
    );

    // Battery table
    let rows: Vec<Row> = all_battery_levels()
        .into_iter()
        .map(|b| {
            Row::new(vec![
                Cell::from(b.range_pct),
                Cell::from(b.spacebar_color),
                Cell::from(b.number_row_keys),
                Cell::from(b.status_label),
                Cell::from(b.action),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Length(28),
            Constraint::Length(24),
            Constraint::Length(18),
            Constraint::Min(24),
        ],
    )
    .header(
        Row::new(vec!["Battery %", "Spacebar LED Color", "Number Row (1–0)", "Status", "Recommended Action"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Wireless Battery LED Chart (Hold Fn + Spacebar) "),
    );
    f.render_widget(table, v[1]);
}

fn draw_hardware_tab(f: &mut Frame, app: &App, area: Rect) {
    let h = &app.hardware;
    let mut lines = vec![
        Line::from(vec![
            Span::styled("CONNECTION STATUS : ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled(
                if h.connected { "CONNECTED LIVE" } else { "NOT DETECTED" },
                Style::default()
                    .fg(if h.connected { Color::Green } else { Color::Red })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("   (Press 'r' to re-probe live)"),
        ]),
    ];

    if let Some(ref t) = h.target_interface {
        lines.push(Line::from(format!(
            "DETECTED MODEL    : {}  [VID:PID {} | Product: '{}' | IF={} UP=0x{:04X} U=0x{:04X}]",
            t.guessed_model, t.vid_pid, t.product, t.interface_number, t.usage_page, t.usage
        )));
    }
    if !h.bluetooth_devices.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("BLUETOOTH ACTIVE  : {}", h.bluetooth_devices.join(" | ")),
            Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
        )));
    }
    if h.wireless_online == Some(false) {
        lines.push(Line::from(Span::styled(
            "2.4G RADIO LINK   : Dongle ready — keyboard is currently on BT or asleep (press Fn+Y for live 2.4G HID, or plug USB-C)",
            Style::default().fg(Color::Yellow),
        )));
    }
    if let Some(id) = h.device_id {
        lines.push(Line::from(format!("DEVICE ID         : {} (0x{:08X})", id, id)));
    }
    if let Some(ref fw) = h.firmware_version {
        lines.push(Line::from(format!("FIRMWARE VERSION  : {}", fw)));
    }
    if let Some(bat) = h.battery_percent {
        lines.push(Line::from(Span::styled(
            format!("BATTERY LEVEL     : {}% (Charging: {:?} | Online: {:?})", bat, h.battery_charging, h.wireless_online),
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
        )));
    }
    if let Some(p) = h.active_profile {
        lines.push(Line::from(format!("ACTIVE PROFILE    : Profile #{}", p)));
    }
    if let Some(on) = h.led_on {
        lines.push(Line::from(format!("MAIN LED POWER    : {}", if on { "ON" } else { "OFF" })));
    }
    if let Some(ref led) = h.main_led {
        lines.push(Line::from(Span::styled(
            format!(
                "MAIN LED STATE    : Mode #{} ({}) | Bri={} | Spd={} | Dazzle={} | RGB={} (opts=0x{:02X})",
                led.mode_id, led.mode_name, led.brightness, led.speed, led.dazzle, led.hex_color, led.options
            ),
            Style::default().fg(Color::Magenta),
        )));
    }
    if let Some(ref side) = h.side_led {
        lines.push(Line::from(format!(
            "SIDE LED STATE    : Mode #{} | Bri={} | Spd={} | RGB={}",
            side.mode_id, side.brightness, side.speed, side.hex_color
        )));
    }
    if let Some(db) = h.debounce_ms {
        lines.push(Line::from(format!("DEBOUNCE          : {} ms", db)));
    }
    if let Some(hz) = h.polling_rate_hz {
        lines.push(Line::from(format!("POLLING RATE      : {} Hz", hz)));
    }
    if let (Some(l), Some(d)) = (h.sleep_led_sec, h.sleep_deep_sec) {
        lines.push(Line::from(format!("SLEEP TIMERS      : LED off {}s | Deep sleep {}s", l, d)));
    }
    if !h.errors.is_empty() {
        lines.push(Line::raw(""));
        for e in &h.errors {
            lines.push(Line::from(Span::styled(format!("! {}", e), Style::default().fg(Color::Red))));
        }
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        format!("── ALL ENUMERATED AKKO / RONGYUAN HID INTERFACES ({}) ──", h.all_akko_interfaces.len()),
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
    )));
    for d in &h.all_akko_interfaces {
        lines.push(Line::from(format!(
            "  {} | IF={:<2} | UP=0x{:04X} U=0x{:04X} | Ctrl={:<5} | {} ({})",
            d.vid_pid, d.interface_number, d.usage_page, d.usage, d.is_vendor_control, d.product, d.guessed_model
        )));
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "── RAW HID FEATURE REPORT LOG (TX -> RX, NOTHING HIDDEN) ──",
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
    )));
    for r in &h.raw_commands {
        lines.push(Line::from(vec![
            Span::styled(format!("  [0x{:02X}] {:<16} ", r.opcode, r.name), Style::default().fg(Color::Cyan)),
            Span::raw(format!("TX: {}  |  ", r.tx_hex)),
            Span::styled(
                r.rx_hex.as_deref().unwrap_or("NO RESPONSE"),
                Style::default().fg(if r.ok { Color::Green } else { Color::Red }),
            ),
            Span::raw(format!("  ({})", r.note)),
        ]));
    }

    let para = Paragraph::new(lines)
        .scroll((app.hw_scroll, 0))
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Live VID 0x3151 USB/2.4G HID Inspector ([↑/↓] Scroll, [r] Re-probe) "),
        );
    f.render_widget(para, area);
}

fn draw_models_tab(f: &mut Frame, app: &mut App, area: Rect) {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(v[0]);

    let models = all_models();
    let items: Vec<ListItem> = models
        .iter()
        .map(|m| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<24} ", m.id), Style::default().fg(Color::Cyan)),
                Span::raw(m.name),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" Akko & MonsGeek Models "))
        .highlight_style(Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, cols[0], &mut app.model_state);

    let mlines = if let Some(m) = app.model_state.selected().and_then(|i| models.get(i)) {
        vec![
            Line::from(Span::styled(m.name, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
            Line::from(format!("Layout        : {}", m.layout)),
            Line::from(format!("USB VID:PID   : {}", m.usb_ids.join(", "))),
            Line::from(format!("Connectivity  : {}", m.connectivity)),
            Line::from(format!(
                "Features      : Knob={} | SideLED={} | LCD={} | HallEffect={}",
                m.has_knob, m.has_side_led, m.has_lcd, m.is_hall_effect
            )),
            Line::from(format!("Switch Map    : {}", m.physical_switch)),
            Line::from(format!("Factory Reset : {}", m.factory_reset)),
            Line::from(format!("Battery Check : {}", m.battery_indicator)),
            Line::raw(""),
            Line::from(m.notes),
        ]
    } else {
        vec![]
    };
    f.render_widget(
        Paragraph::new(mlines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Model Details & Hidden Switch Map ")),
        cols[1],
    );

    let rows: Vec<Row> = all_protocol_opcodes()
        .into_iter()
        .map(|o| {
            Row::new(vec![
                Cell::from(o.hex),
                Cell::from(o.name),
                Cell::from(o.direction),
                Cell::from(o.payload_layout),
                Cell::from(o.description),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Length(26),
            Constraint::Length(10),
            Constraint::Length(38),
            Constraint::Min(28),
        ],
    )
    .header(
        Row::new(vec!["Opcode", "Command", "Dir", "Frame Layout", "Description"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(" RongYuan VID 0x3151 Vendor HID Protocol Reference (Complete) "),
    );
    f.render_widget(table, v[1]);
}
