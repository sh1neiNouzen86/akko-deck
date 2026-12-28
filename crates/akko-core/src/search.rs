use crate::catalog::{all_shortcuts, Category, OsScope, Shortcut};
use crate::led::{all_battery_levels, all_indicators, all_led_effects};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default)]
pub struct QueryFilter {
    pub query: Option<String>,
    pub category: Option<Category>,
    pub model: Option<String>,
    pub os: Option<OsScope>,
    pub include_all_sections: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub score: i32,
    pub kind: &'static str,
    pub id: String,
    pub category: String,
    pub keys: String,
    pub alt_keys: Vec<String>,
    pub title: String,
    pub hold_duration: Option<String>,
    pub os_scope: String,
    pub led_feedback: String,
    pub details: String,
    pub models: Vec<String>,
    pub hid_opcode: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Table,
    Full,
    Json,
    Markdown,
    Rofi,
    Walker,
    Flow,
    Raycast,
    Plain,
}

impl OutputFormat {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "table" => Some(Self::Table),
            "full" | "detailed" | "all" => Some(Self::Full),
            "json" => Some(Self::Json),
            "md" | "markdown" => Some(Self::Markdown),
            "rofi" | "wofi" | "fuzzel" | "dmenu" => Some(Self::Rofi),
            "walker" | "omarchy" => Some(Self::Walker),
            "flow" | "flow-launcher" | "powertoys" => Some(Self::Flow),
            "raycast" | "alfred" => Some(Self::Raycast),
            "plain" | "tsv" => Some(Self::Plain),
            _ => None,
        }
    }
}

fn score_text(haystack: &str, needle: &str, weight: i32) -> i32 {
    if needle.is_empty() {
        return 0;
    }
    let h = haystack.to_ascii_lowercase();
    if h == needle {
        return weight * 4;
    }
    if h.starts_with(needle) {
        return weight * 3;
    }
    if h.contains(needle) {
        return weight * 2;
    }
    // Simple subsequence fuzzy match
    let mut hi = h.chars();
    let mut matched = true;
    for nc in needle.chars() {
        if !hi.any(|c| c == nc) {
            matched = false;
            break;
        }
    }
    if matched {
        weight
    } else {
        0
    }
}

fn score_shortcut(s: &Shortcut, tokens: &[String]) -> i32 {
    if tokens.is_empty() {
        return 100;
    }
    let mut total = 0;
    for tok in tokens {
        let mut best = 0;
        best = best.max(score_text(s.keys, tok, 30));
        for alt in s.alt_keys {
            best = best.max(score_text(alt, tok, 25));
        }
        best = best.max(score_text(s.action, tok, 28));
        best = best.max(score_text(s.category.label(), tok, 20));
        best = best.max(score_text(s.category.slug(), tok, 20));
        best = best.max(score_text(s.led_feedback, tok, 18));
        best = best.max(score_text(s.details, tok, 14));
        if let Some(op) = s.hid_opcode {
            best = best.max(score_text(op, tok, 24));
        }
        for t in s.tags {
            best = best.max(score_text(t, tok, 26));
        }
        for m in s.models {
            best = best.max(score_text(m, tok, 18));
        }
        if best == 0 {
            return 0; // require all tokens to match somewhere
        }
        total += best;
    }
    total
}

pub fn query_shortcuts(filter: &QueryFilter) -> Vec<SearchHit> {
    let tokens: Vec<String> = filter
        .query
        .as_deref()
        .unwrap_or("")
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();

    let model_lc = filter.model.as_deref().map(|m| m.to_ascii_lowercase());
    let mut hits = Vec::new();

    for s in all_shortcuts() {
        if let Some(cat) = filter.category {
            if s.category != cat {
                continue;
            }
        }
        if let Some(os) = filter.os {
            if os != OsScope::All && s.os_scope != OsScope::All && s.os_scope != OsScope::Firmware && s.os_scope != os {
                continue;
            }
        }
        if let Some(ref m) = model_lc {
            let matches_model = s.models.iter().any(|sm| {
                let sl = sm.to_ascii_lowercase();
                sl.contains("all") || sl.contains(m)
            });
            if !matches_model {
                continue;
            }
        }
        let sc = score_shortcut(&s, &tokens);
        if sc > 0 {
            hits.push(SearchHit {
                score: sc,
                kind: "shortcut",
                id: s.id.to_string(),
                category: s.category.label().to_string(),
                keys: s.keys.to_string(),
                alt_keys: s.alt_keys.iter().map(|x| x.to_string()).collect(),
                title: s.action.to_string(),
                hold_duration: s.hold_duration.map(|x| x.to_string()),
                os_scope: s.os_scope.label().to_string(),
                led_feedback: s.led_feedback.to_string(),
                details: s.details.to_string(),
                models: s.models.iter().map(|x| x.to_string()).collect(),
                hid_opcode: s.hid_opcode.map(|x| x.to_string()),
                tags: s.tags.iter().map(|x| x.to_string()).collect(),
            });
        }
    }

    // Also include LED effects, Indicators, and Battery levels when searching or include_all_sections is set!
    let include_extras = filter.include_all_sections || !tokens.is_empty();
    if include_extras {
        if filter.category.is_none() || filter.category == Some(Category::MainLed) {
            for e in all_led_effects() {
                let mut sc = if tokens.is_empty() { 80 } else { 0 };
                if !tokens.is_empty() {
                    let mut all_ok = true;
                    for tok in &tokens {
                        let mut b = score_text(e.name, tok, 28)
                            .max(score_text(e.category, tok, 16))
                            .max(score_text(e.description, tok, 14))
                            .max(score_text(&format!("led effect #{} rgb", e.id), tok, 18));
                        for a in e.aliases {
                            b = b.max(score_text(a, tok, 24));
                        }
                        if b == 0 {
                            all_ok = false;
                            break;
                        }
                        sc += b;
                    }
                    if !all_ok {
                        sc = 0;
                    }
                }
                if sc > 0 {
                    hits.push(SearchHit {
                        score: sc,
                        kind: "led-effect",
                        id: format!("led-effect-{:02}", e.id),
                        category: "Main Backlight & RGB (Effect Preset)".to_string(),
                        keys: format!("LED Mode #{:02} (Fn + Del)", e.id),
                        alt_keys: e.aliases.iter().map(|x| x.to_string()).collect(),
                        title: format!("RGB Effect #{:02}: {}", e.id, e.name),
                        hold_duration: None,
                        os_scope: "Onboard Firmware".to_string(),
                        led_feedback: format!(
                            "{} | Color:{} Dazzle:{} Speed:{} Dir:{}",
                            e.visual_preview,
                            if e.supports_single_color { "Yes" } else { "No" },
                            if e.supports_rgb_dazzle { "Yes" } else { "No" },
                            if e.supports_speed { "Yes" } else { "No" },
                            if e.supports_direction { "Yes" } else { "No" },
                        ),
                        details: e.description.to_string(),
                        models: vec!["All RGB Akko & MonsGeek".to_string()],
                        hid_opcode: Some(format!("0x07 SET_LEDPARAM mode={}", e.id)),
                        tags: vec!["led".into(), "rgb".into(), "effect".into(), e.category.to_ascii_lowercase()],
                    });
                }
            }
        }

        if filter.category.is_none() || filter.category == Some(Category::Indicators) {
            for ind in all_indicators() {
                let mut sc = if tokens.is_empty() { 75 } else { 0 };
                if !tokens.is_empty() {
                    let mut all_ok = true;
                    for tok in &tokens {
                        let b = score_text(ind.state_name, tok, 28)
                            .max(score_text(ind.location, tok, 22))
                            .max(score_text(ind.color, tok, 24))
                            .max(score_text(ind.pattern, tok, 24))
                            .max(score_text(ind.meaning, tok, 16))
                            .max(score_text(ind.trigger_or_fix, tok, 14))
                            .max(score_text("indicator led blink status", tok, 15));
                        if b == 0 {
                            all_ok = false;
                            break;
                        }
                        sc += b;
                    }
                    if !all_ok {
                        sc = 0;
                    }
                }
                if sc > 0 {
                    hits.push(SearchHit {
                        score: sc,
                        kind: "indicator",
                        id: format!("ind-{}", ind.id),
                        category: "Indicators & Status LEDs".to_string(),
                        keys: format!("{} [{}]", ind.location, ind.pattern),
                        alt_keys: vec![format!("Color: {} ({})", ind.color, ind.hex)],
                        title: format!("LED Indicator: {}", ind.state_name),
                        hold_duration: None,
                        os_scope: "Onboard Firmware".to_string(),
                        led_feedback: format!("{} — {}", ind.color, ind.pattern),
                        details: format!("{} | Action/Fix: {}", ind.meaning, ind.trigger_or_fix),
                        models: ind.models.iter().map(|x| x.to_string()).collect(),
                        hid_opcode: None,
                        tags: vec!["indicator".into(), "led".into(), "status".into(), "blink".into()],
                    });
                }
            }
        }

        if filter.category.is_none() || filter.category == Some(Category::PowerBattery) {
            for b in all_battery_levels() {
                let mut sc = if tokens.is_empty() { 70 } else { 0 };
                if !tokens.is_empty() {
                    let mut all_ok = true;
                    for tok in &tokens {
                        let m = score_text(b.range_pct, tok, 24)
                            .max(score_text(b.spacebar_color, tok, 26))
                            .max(score_text(b.number_row_keys, tok, 20))
                            .max(score_text(b.status_label, tok, 18))
                            .max(score_text("battery power spacebar fn+spacebar", tok, 18));
                        if m == 0 {
                            all_ok = false;
                            break;
                        }
                        sc += m;
                    }
                    if !all_ok {
                        sc = 0;
                    }
                }
                if sc > 0 {
                    hits.push(SearchHit {
                        score: sc,
                        kind: "battery-led",
                        id: format!("bat-{}", b.range_pct.replace(' ', "")),
                        category: "Power, Battery & Sleep".to_string(),
                        keys: format!("Fn + Spacebar -> {}", b.spacebar_color),
                        alt_keys: vec![b.number_row_keys.to_string()],
                        title: format!("Battery LED {}: {}", b.range_pct, b.status_label),
                        hold_duration: Some("Hold Fn + Spacebar in wireless mode".to_string()),
                        os_scope: "Onboard Firmware".to_string(),
                        led_feedback: format!("Spacebar {} ({}) / {}", b.spacebar_color, b.spacebar_hex, b.number_row_keys),
                        details: b.action.to_string(),
                        models: vec!["All Tri-Mode Akko & MonsGeek".to_string()],
                        hid_opcode: Some("0xF7 GET_BATTERY".to_string()),
                        tags: vec!["battery".into(), "led".into(), "spacebar".into(), "power".into()],
                    });
                }
            }
        }
    }

    if !tokens.is_empty() {
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    }
    hits
}

pub fn format_output(hits: &[SearchHit], fmt: OutputFormat) -> String {
    match fmt {
        OutputFormat::Json => serde_json::to_string_pretty(hits).unwrap_or_else(|_| "[]".into()),
        OutputFormat::Flow => {
            // Flow Launcher / PowerToys compatible JSON result list
            let results: Vec<serde_json::Value> = hits
                .iter()
                .map(|h| {
                    serde_json::json!({
                        "Title": format!("{}  —  {}", h.keys, h.title),
                        "SubTitle": format!("[{}] LED: {} | {}", h.category, h.led_feedback, h.details),
                        "IcoPath": "icon.png",
                        "CopyText": format!("{} => {} ({})", h.keys, h.title, h.details),
                        "Score": h.score,
                        "Metadata": h,
                    })
                })
                .collect();
            serde_json::to_string_pretty(&serde_json::json!({ "result": results }))
                .unwrap_or_else(|_| "{}".into())
        }
        OutputFormat::Raycast => {
            let items: Vec<serde_json::Value> = hits
                .iter()
                .map(|h| {
                    serde_json::json!({
                        "id": h.id,
                        "kind": h.kind,
                        "title": h.title,
                        "subtitle": h.keys,
                        "category": h.category,
                        "alt_keys": h.alt_keys,
                        "hold_duration": h.hold_duration,
                        "os_scope": h.os_scope,
                        "led_feedback": h.led_feedback,
                        "details": h.details,
                        "models": h.models,
                        "hid_opcode": h.hid_opcode,
                        "tags": h.tags,
                    })
                })
                .collect();
            serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".into())
        }
        OutputFormat::Rofi | OutputFormat::Walker => {
            // Clean searchable lines with full info (no hiding!) for Walker / Fuzzel / Wofi / Rofi
            hits.iter()
                .map(|h| {
                    let hold = h
                        .hold_duration
                        .as_deref()
                        .map(|d| format!(" [{}]", d))
                        .unwrap_or_default();
                    let op = h
                        .hid_opcode
                        .as_deref()
                        .map(|o| format!(" | HID: {}", o))
                        .unwrap_or_default();
                    format!(
                        "{}{}  ::  {}  [{}]  |  LED: {}{}  |  {}",
                        h.keys, hold, h.title, h.category, h.led_feedback, op, h.details
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        OutputFormat::Plain => hits
            .iter()
            .map(|h| {
                format!(
                    "{}\t{}\t{}\t{}\t{}",
                    h.keys, h.title, h.category, h.led_feedback, h.details
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        OutputFormat::Markdown => {
            let mut out = String::from("# Akko Keyboard Firmware Shortcuts & Features (Complete — No Hiding)\n\n");
            for h in hits {
                out.push_str(&format!("### `{}` — {}\n", h.keys, h.title));
                out.push_str(&format!("- **Category**: {} | **OS**: {}\n", h.category, h.os_scope));
                if !h.alt_keys.is_empty() {
                    out.push_str(&format!("- **Alt Keys**: {}\n", h.alt_keys.join(", ")));
                }
                if let Some(ref hold) = h.hold_duration {
                    out.push_str(&format!("- **Hold / Trigger**: {}\n", hold));
                }
                out.push_str(&format!("- **LED Feedback**: {}\n", h.led_feedback));
                if let Some(ref op) = h.hid_opcode {
                    out.push_str(&format!("- **HID Opcode**: `{}`\n", op));
                }
                out.push_str(&format!("- **Models**: {}\n", h.models.join(", ")));
                out.push_str(&format!("- **Details**: {}\n\n", h.details));
            }
            out
        }
        OutputFormat::Table => {
            let mut out = String::new();
            out.push_str(&format!(
                "{:<28} | {:<36} | {:<26} | {}\n",
                "KEYS", "ACTION", "CATEGORY", "LED / FEEDBACK"
            ));
            out.push_str(&"-".repeat(125));
            out.push('\n');
            for h in hits {
                out.push_str(&format!(
                    "{:<28} | {:<36} | {:<26} | {}\n",
                    h.keys, h.title, h.category, h.led_feedback
                ));
            }
            out
        }
        OutputFormat::Full => {
            let mut out = String::new();
            for (idx, h) in hits.iter().enumerate() {
                out.push_str(&format!(
                    "━━━ [{:02}] {}  ::  {}\n",
                    idx + 1,
                    h.keys,
                    h.title
                ));
                out.push_str(&format!("    Category : {} ({})\n", h.category, h.os_scope));
                if !h.alt_keys.is_empty() {
                    out.push_str(&format!("    Alt Keys : {}\n", h.alt_keys.join(" | ")));
                }
                if let Some(ref hold) = h.hold_duration {
                    out.push_str(&format!("    Trigger  : {}\n", hold));
                }
                out.push_str(&format!("    LED/Ind  : {}\n", h.led_feedback));
                if let Some(ref op) = h.hid_opcode {
                    out.push_str(&format!("    HID Cmd  : {}\n", op));
                }
                out.push_str(&format!("    Models   : {}\n", h.models.join(", ")));
                out.push_str(&format!("    Details  : {}\n", h.details));
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_bluetooth_and_led_and_battery() {
        let bt = query_shortcuts(&QueryFilter {
            query: Some("bluetooth".into()),
            ..Default::default()
        });
        assert!(bt.len() >= 3);

        let bat = query_shortcuts(&QueryFilter {
            query: Some("battery".into()),
            ..Default::default()
        });
        assert!(bat.iter().any(|h| h.keys.contains("Spacebar")));

        let all = query_shortcuts(&QueryFilter {
            include_all_sections: true,
            ..Default::default()
        });
        assert!(all.len() >= 60, "expected >= 60 total items, got {}", all.len());
    }
}
