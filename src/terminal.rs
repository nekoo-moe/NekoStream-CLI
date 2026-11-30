//! Native rendition of the published 2026.11.1 CLI theme (cli/theme.ts,
//! ui.ts and prompts-wrapper.ts). No Node process is used to draw the UI.
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind,
        KeyModifiers,
    },
    execute,
    terminal::{self, BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate},
};
use serde_json::Value;
use std::{
    io::{self, IsTerminal, Write},
    sync::{LazyLock, Mutex},
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

mod updater;
pub use updater::{UpdateProgress, UpdateStage, render_update_progress};

const PRIMARY: &str = "250;178;131";
const ACCENT: &str = "157;124;216";
const TEXT: &str = "238;238;238";
const SOFT: &str = "181;181;181";
const MUTED: &str = "128;128;128";
const SUBTLE: &str = "95;95;95";
const BORDER: &str = "72;72;72";
const LOGO: [&str; 3] = [
    "█▄  █ █▀▀▀ █  █ █▀▀█   ▄▀▀▀ ▀▀█▀▀ █▀▀█ █▀▀▀ █▀▀█ █▀▄▀█",
    "█ ▀▄█ █▀▀  █▄▀  █  █   ▀▀▀▄   █   █▀▀▄ █▀▀  █▄▄█ █ █ █",
    "▀   ▀ ▀▀▀▀ ▀  ▀ ▀▀▀▀   ▀▀▀▀   ▀   ▀  ▀ ▀▀▀▀ ▀  ▀ ▀   ▀",
];

#[derive(Clone, Default)]
enum Screen {
    #[default]
    Brand,
    Home(String, String),
    Detail(Value),
    Notice(String),
}
static SCREEN: LazyLock<Mutex<Screen>> = LazyLock::new(|| Mutex::new(Screen::Brand));

pub struct Choice {
    pub title: String,
    pub description: String,
    pub section: String,
}
impl Choice {
    pub fn new(
        title: impl Into<String>,
        description: impl Into<String>,
        section: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            section: section.into(),
        }
    }
}
pub fn home(provider: &str, identity: &str) {
    if let Ok(mut screen) = SCREEN.lock() {
        *screen = Screen::Home(provider.into(), identity.into());
    }
}
pub fn detail(value: &Value) {
    if let Ok(mut screen) = SCREEN.lock() {
        *screen = Screen::Detail(value.clone());
    }
}
pub fn notice(message: &str) {
    if let Ok(mut screen) = SCREEN.lock() {
        *screen = Screen::Notice(message.into());
    }
}
fn value_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(value_text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(_) => ["name", "title", "en", "ja", "slug"]
            .iter()
            .find_map(|key| value[*key].as_str())
            .map(str::to_owned)
            .or_else(|| value.get("titles").map(value_text))
            .unwrap_or_default(),
        Value::Number(n) => n.as_f64().map(|n| n.to_string()).unwrap_or_default(),
        Value::Bool(v) => v.to_string(),
    }
}
fn status_text(value: &Value) -> String {
    let text = value_text(value);
    match text.to_ascii_lowercase().as_str() {
        "ongoing" | "airing" => "Đang phát".into(),
        "completed" | "finished airing" => "Hoàn thành".into(),
        "upcoming" | "not yet aired" => "Sắp chiếu".into(),
        _ => text,
    }
}
/// Compact provider facts, without downloading each card's detail page.
pub fn anime_summary(value: &Value) -> String {
    let mut parts = Vec::new();
    for key in ["type", "year"] {
        let text = value_text(&value[key]);
        if !text.is_empty() {
            parts.push(text);
        }
    }
    let total = value
        .get("totalEpisodes")
        .or_else(|| value.get("episodeCount"))
        .map(value_text)
        .unwrap_or_default();
    let current = value
        .get("currentEpisode")
        .map(value_text)
        .unwrap_or_default();
    if !current.is_empty() {
        parts.push(format!(
            "Tập {current}{}",
            if total.is_empty() {
                String::new()
            } else {
                format!("/{total}")
            }
        ));
    } else if !total.is_empty() {
        parts.push(format!("{total} tập"));
    }
    let status = status_text(&value["status"]);
    if !status.is_empty() {
        parts.push(status);
    }
    let language = value_text(&value["subtitleLanguages"]);
    if !language.is_empty() {
        parts.push(language);
    }
    parts.join(" · ")
}
/// Human-readable full metadata; raw provider fields remain available in --json.
pub fn detail_text(value: &Value) -> String {
    let mut lines = vec![value_text(&value["title"]), anime_summary(value)];
    for (label, key) in [
        ("Tên khác", "titleAlt"),
        ("Tên gọi", "synonyms"),
        ("Thể loại", "genres"),
        ("Chủ đề", "themes"),
        ("Studio", "studios"),
        ("Nhà sản xuất", "producers"),
        ("Bản quyền", "licensors"),
        ("Điểm", "rating"),
        ("Lượt đánh giá", "ratingCount"),
        ("Tập đã có", "availableEpisodeCount"),
        ("Thời lượng", "duration"),
        ("Mùa phát", "premiered"),
        ("Mùa", "season"),
        ("Ngày bắt đầu", "aired_from"),
        ("Ngày kết thúc", "aired_to"),
        ("Phụ đề", "subtitleLanguages"),
        ("Chất lượng", "quality"),
        ("Lượt xem", "views"),
        ("Phân loại tuổi (provider)", "contentRating"),
        ("Nguồn", "sourceMaterial"),
        ("Phong cách", "animeStyles"),
    ] {
        let text = value_text(&value[key]);
        if !text.is_empty() && text != "Unknown" {
            lines.push(format!("{label}: {text}"));
        }
    }
    if let Some(aired) = value["aired"].as_object() {
        let range = [aired.get("from"), aired.get("to")]
            .into_iter()
            .flatten()
            .map(value_text)
            .filter(|s| !s.is_empty() && s != "Unknown")
            .collect::<Vec<_>>()
            .join(" → ");
        if !range.is_empty() {
            lines.push(format!("Lịch phát: {range}"));
        }
    }
    if let Some(groups) = value["animeGroups"].as_array() {
        let groups = groups
            .iter()
            .map(value_text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        if !groups.is_empty() {
            lines.push(format!("Bộ phim liên quan: {groups}"));
        }
    }
    let description = ["descriptionVi", "description", "descriptionEn", "synopsis"]
        .iter()
        .find_map(|key| value[*key].as_str().filter(|s| !s.is_empty()))
        .unwrap_or("");
    if !description.is_empty() {
        let text = scraper::Html::parse_fragment(description)
            .root_element()
            .text()
            .collect::<Vec<_>>()
            .join(" ");
        lines.extend([String::new(), "NỘI DUNG".into(), text]);
    }
    for (label, key) in [("URL", "url"), ("ID", "id")] {
        let text = value_text(&value[key]);
        if !text.is_empty() {
            lines.push(format!("{label}: {text}"));
        }
    }
    lines.join("\n")
}
/// Scrollable metadata keeps long descriptions readable in short terminals.
pub fn document(title: &str, text: &str) -> Result<(), String> {
    let _raw = RawTerminal::enter()?;
    let mut offset: usize = 0;
    loop {
        let (cols, rows) = dimensions();
        let width = cols.saturating_sub(4).clamp(4, 104);
        let content_width = width.saturating_sub(6).max(1);
        let pad = " ".repeat(cols.saturating_sub(width) / 2);
        let mut content = Vec::new();
        for paragraph in text.lines() {
            let mut line = String::new();
            for word in clean(paragraph).split_whitespace() {
                if line.width() + word.width() + 1 > content_width && !line.is_empty() {
                    content.push(line);
                    line = String::new();
                }
                // URLs and identifiers can be wider than a whole terminal.
                if word.width() > content_width {
                    if !line.is_empty() {
                        content.push(std::mem::take(&mut line));
                    }
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        if chunk.width() + ch.width().unwrap_or(0) > content_width
                            && !chunk.is_empty()
                        {
                            content.push(chunk);
                            chunk = String::new();
                        }
                        chunk.push(ch);
                    }
                    line = chunk;
                } else {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    line.push_str(word);
                }
            }
            content.push(line);
        }
        let size = rows.saturating_sub(8).max(1);
        offset = offset.min(content.len().saturating_sub(size));
        let mut lines = vec![
            String::new(),
            format!("{pad}{}", rule(width, '╭', '╮')),
            format!(
                "{pad}{}",
                frame_row(&format!("  {title}"), "", width, false)
            ),
            format!("{pad}{}", rule(width, '├', '┤')),
        ];
        lines.extend(
            content
                .iter()
                .skip(offset)
                .take(size)
                .map(|line| format!("{pad}{}", frame_row(&format!("  {line}"), "", width, false))),
        );
        lines.push(format!("{pad}{}", rule(width, '├', '┤')));
        lines.push(format!(
            "{pad}{}",
            frame_row(
                "  ↑↓ · PgUp/PgDn · Esc về",
                &format!("{}/{} ", offset + 1, content.len()),
                width,
                false
            )
        ));
        lines.push(format!("{pad}{}", rule(width, '╰', '╯')));
        paint(&lines)?;
        match read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                KeyCode::Esc | KeyCode::Enter => return Ok(()),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(aborted());
                }
                KeyCode::Up => offset = offset.saturating_sub(1),
                KeyCode::Down => offset = offset.saturating_add(1),
                KeyCode::PageUp => offset = offset.saturating_sub(size),
                KeyCode::PageDown => offset = offset.saturating_add(size),
                KeyCode::Home => offset = 0,
                KeyCode::End => offset = content.len(),
                _ => {}
            },
            _ => {}
        }
    }
}
fn color_enabled() -> bool {
    io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").is_ok_and(|v| v != "dumb")
}
fn color(text: impl AsRef<str>, rgb: &str) -> String {
    if color_enabled() {
        format!("\x1b[38;2;{rgb}m{}\x1b[0m", text.as_ref())
    } else {
        text.as_ref().into()
    }
}
fn clean(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}
fn truncate(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.into();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let next = c.width().unwrap_or(0);
        if used + next > width.saturating_sub(1) {
            break;
        }
        out.push(c);
        used += next;
    }
    if width > 0 {
        out.push('…');
    }
    out
}
fn normalized(text: &str) -> String {
    text.to_lowercase()
        .replace('đ', "d")
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}
fn dimensions() -> (usize, usize) {
    let (cols, rows) = terminal::size().unwrap_or((80, 30));
    (usize::from(cols).max(8), usize::from(rows).max(8))
}
fn centered(text: &str, plain_width: usize, cols: usize) -> String {
    format!(
        "{}{}",
        " ".repeat(cols.saturating_sub(plain_width) / 2),
        text
    )
}
fn header(cols: usize, rows: usize) -> Vec<String> {
    let screen = SCREEN.lock().map(|s| s.clone()).unwrap_or_default();
    if let Screen::Notice(message) = &screen {
        let width = cols.saturating_sub(8).clamp(1, 72);
        let mut lines = vec![
            String::new(),
            centered(&color("✶ nekostream", ACCENT), 12, cols),
            String::new(),
        ];
        let pad = " ".repeat(cols.saturating_sub(width) / 2);
        let mut line = String::new();
        for word in clean(message).split_whitespace() {
            if line.width() + word.width() + 1 > width && !line.is_empty() {
                lines.push(format!("{pad}{}", color(&line, SOFT)));
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(format!("{pad}{}", color(truncate(&line, width), SOFT)));
        }
        lines.push(String::new());
        return lines;
    }
    if let Screen::Detail(value) = &screen {
        let width = cols.saturating_sub(6).min(72);
        let pad = " ".repeat(cols.saturating_sub(width + 2) / 2);
        let rail = color("▍", ACCENT);
        let mut lines = vec![
            String::new(),
            format!(
                "{pad}{rail} {}",
                color(
                    truncate(value["title"].as_str().unwrap_or("Anime"), width),
                    TEXT
                )
            ),
        ];
        if let Some(alt) = value["titleAlt"].as_str().filter(|s| !s.is_empty()) {
            lines.push(format!(
                "{pad}{rail} {}",
                color(truncate(alt, width), MUTED)
            ));
        }
        lines.push(format!(
            "{pad}{rail} {}",
            color(truncate(&anime_summary(value), width), SOFT)
        ));
        if let Some(genres) = value["genres"].as_array() {
            let genres = genres
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!(
                "{pad}{rail} {}",
                color(truncate(&genres, width), MUTED)
            ));
        }
        if rows >= 28 {
            let mut extra = Vec::new();
            if let Some(rating) = value["rating"].as_f64() {
                extra.push(format!("Điểm {rating}"));
            }
            if let Some(duration) = value["duration"].as_str() {
                extra.push(clean(duration));
            }
            if let Some(studios) = value["studios"].as_array() {
                let studios = studios
                    .iter()
                    .map(value_text)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                if !studios.is_empty() {
                    extra.push(studios);
                }
            }
            if !extra.is_empty() {
                lines.push(format!(
                    "{pad}{rail} {}",
                    color(truncate(&extra.join("  ·  "), width), MUTED)
                ));
            }
        }
        let description = ["descriptionVi", "description", "descriptionEn"]
            .iter()
            .find_map(|key| value[*key].as_str().filter(|s| !s.is_empty()))
            .unwrap_or("");
        let mut wrapped = String::new();
        let mut count = 0;
        let description = scraper::Html::parse_fragment(description)
            .root_element()
            .text()
            .collect::<Vec<_>>()
            .join(" ");
        for word in clean(&description).split_whitespace() {
            if wrapped.width() + word.width() + 1 > width && !wrapped.is_empty() {
                lines.push(format!("{pad}{rail} {}", color(&wrapped, SOFT)));
                wrapped.clear();
                count += 1;
                if count >= if rows < 28 { 2 } else { 5 } {
                    break;
                }
            }
            if !wrapped.is_empty() {
                wrapped.push(' ');
            }
            wrapped.push_str(word);
        }
        if !wrapped.is_empty() {
            lines.push(format!(
                "{pad}{rail} {}",
                color(truncate(&wrapped, width), SOFT)
            ));
        }
        lines.push(String::new());
        return lines;
    }
    let mut lines = vec![String::new()];
    if cols >= 60 && rows >= 25 {
        for (line, shade) in LOGO.iter().zip([TEXT, "168;168;168", "110;110;110"]) {
            lines.push(centered(&color(line, shade), line.width(), cols));
        }
        let tagline = format!(
            "{} {}",
            color("✶", ACCENT),
            color("stream anime, right in your terminal", SUBTLE)
        );
        lines.push(centered(&tagline, 36, cols));
        lines.push(centered(&color("─".repeat(54), BORDER), 54, cols));
    } else {
        lines.push(centered(&color("✶ nekostream", ACCENT), 12, cols));
    }
    if let Screen::Home(provider, identity) = screen {
        let dot = if identity == "chưa đăng nhập" {
            "○"
        } else {
            "●"
        };
        let text = clean(&format!(
            "{dot} {provider}  ·  {identity}  ·  v{}",
            env!("CARGO_PKG_VERSION")
        ));
        let text = truncate(&text, cols.saturating_sub(4));
        lines.push(centered(&color(&text, MUTED), text.width(), cols));
    }
    lines.push(String::new());
    lines
}
struct RawTerminal;
impl RawTerminal {
    fn enter() -> Result<Self, String> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err("usage: menu cần TTY; dùng nekostream help để xem lệnh".into());
        }
        terminal::enable_raw_mode().map_err(|e| e.to_string())?;
        let guard = Self;
        execute!(io::stdout(), Hide, EnableBracketedPaste).map_err(|e| e.to_string())?;
        Ok(guard)
    }
}
impl Drop for RawTerminal {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            EndSynchronizedUpdate,
            Show,
            DisableBracketedPaste
        );
        let _ = terminal::disable_raw_mode();
    }
}
fn frame_row(left: &str, right: &str, width: usize, selected: bool) -> String {
    let inner = width.saturating_sub(2);
    let safe = |s: &str| {
        s.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
    };
    let left = safe(left);
    let right = safe(right);
    let reserved = right.width().min(inner / 2);
    let left = truncate(
        &left,
        inner.saturating_sub(if reserved > 0 { reserved + 2 } else { 0 }),
    );
    let right = truncate(&right, inner.saturating_sub(left.width() + 2));
    let content = format!(
        "{left}{}{right}",
        " ".repeat(inner.saturating_sub(left.width() + right.width()))
    );
    let content = if selected && color_enabled() {
        format!("\x1b[48;2;{PRIMARY}m\x1b[38;2;30;30;30m{content}\x1b[0m")
    } else {
        color(content, if selected { TEXT } else { SOFT })
    };
    format!("{}{content}{}", color("│", BORDER), color("│", BORDER))
}
fn rule(width: usize, left: char, right: char) -> String {
    color(
        format!("{left}{}{right}", "─".repeat(width.saturating_sub(2))),
        BORDER,
    )
}
fn paint(lines: &[String]) -> Result<(), String> {
    let mut out = io::stdout().lock();
    execute!(
        out,
        BeginSynchronizedUpdate,
        MoveTo(0, 0),
        Clear(ClearType::All)
    )
    .map_err(|e| e.to_string())?;
    write!(out, "{}\r\n", lines.join("\r\n")).map_err(|e| e.to_string())?;
    execute!(out, EndSynchronizedUpdate).map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())
}
fn read() -> Result<Event, String> {
    event::read().map_err(|e| format!("terminal: {e}"))
}
fn aborted() -> String {
    "cancelled: đã quay lại".into()
}

/// Searchable, paginated menu with the published CLI's centered card and full
/// orange selection bar. Returning the source index keeps labels out of routing.
pub fn select(prompt: &str, choices: &[Choice]) -> Result<usize, String> {
    if choices.is_empty() {
        return Err("not_found: danh sách trống".into());
    }
    let _raw = RawTerminal::enter()?;
    let mut query = String::new();
    let mut selected: usize = 0;
    loop {
        let (cols, rows) = dimensions();
        let mut lines = header(cols, rows);
        let width = cols.saturating_sub(4).clamp(4, 104);
        let pad = " ".repeat(cols.saturating_sub(width) / 2);
        let term = normalized(&query);
        let filtered: Vec<_> = choices
            .iter()
            .enumerate()
            .filter(|(_, c)| normalized(&format!("{} {}", c.title, c.description)).contains(&term))
            .collect();
        selected = selected.min(filtered.len().saturating_sub(1));
        // Reserve space for card chrome, optional section labels and the prompt.
        let page_size = rows.saturating_sub(lines.len() + 12).clamp(1, 12);
        let start = selected / page_size * page_size;
        let mut card = vec![
            rule(width, '╭', '╮'),
            frame_row(
                &format!("  {prompt}"),
                if query.is_empty() { "esc  " } else { &query },
                width,
                false,
            ),
            rule(width, '├', '┤'),
        ];
        if !query.is_empty() {
            card.push(frame_row(&format!("  ❯ {query}"), "", width, false));
        }
        let mut section = String::new();
        for (position, (_, choice)) in filtered.iter().enumerate().skip(start).take(page_size) {
            if query.is_empty() && !choice.section.is_empty() && choice.section != section {
                section.clone_from(&choice.section);
                card.push(frame_row(
                    &format!("  ── {}", section.to_uppercase()),
                    "",
                    width,
                    false,
                ));
            }
            let prefix = if position < 9 {
                format!("{}", position + 1)
            } else {
                "·".into()
            };
            card.push(frame_row(
                &format!(
                    " {} {prefix} {}",
                    if position == selected { "›" } else { " " },
                    choice.title
                ),
                &format!("{}  ", choice.description),
                width,
                position == selected,
            ));
        }
        if filtered.is_empty() {
            card.push(frame_row("  không tìm thấy mục phù hợp", "", width, false));
        }
        card.push(rule(width, '├', '┤'));
        let page = format!(
            "{}/{}  ",
            if filtered.is_empty() {
                0
            } else {
                start / page_size + 1
            },
            filtered.len().div_ceil(page_size)
        );
        let hints = if width >= 68 {
            "  ↑↓ · 1–9 nhanh · enter chọn · gõ lọc · esc về"
        } else {
            "  ↑↓ · enter · esc"
        };
        card.push(frame_row(hints, &page, width, false));
        card.push(rule(width, '╰', '╯'));
        lines.extend(card.into_iter().map(|line| format!("{pad}{line}")));
        paint(&lines)?;
        match read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                KeyCode::Esc => return Err(aborted()),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(aborted());
                }
                KeyCode::Enter if !filtered.is_empty() => return Ok(filtered[selected].0),
                KeyCode::Up if !filtered.is_empty() => {
                    selected = (selected + filtered.len() - 1) % filtered.len()
                }
                KeyCode::Down if !filtered.is_empty() => selected = (selected + 1) % filtered.len(),
                KeyCode::Home => selected = 0,
                KeyCode::End => selected = filtered.len().saturating_sub(1),
                KeyCode::PageUp => selected = selected.saturating_sub(page_size),
                KeyCode::PageDown => {
                    selected = (selected + page_size).min(filtered.len().saturating_sub(1))
                }
                KeyCode::Backspace => {
                    query.pop();
                    selected = 0;
                }
                KeyCode::Char(c @ '1'..='9')
                    if query.is_empty() && usize::from(c as u8 - b'1') < filtered.len() =>
                {
                    selected = usize::from(c as u8 - b'1')
                }
                KeyCode::Char(c)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    query.push(c);
                    selected = 0;
                }
                _ => {}
            },
            Event::Paste(value) => {
                query.push_str(&clean(&value));
                selected = 0;
            }
            _ => {}
        }
    }
}
pub fn text(prompt: &str) -> Result<String, String> {
    let _raw = RawTerminal::enter()?;
    let mut value = String::new();
    loop {
        let (cols, rows) = dimensions();
        let width = cols.saturating_sub(4).clamp(4, 74);
        let pad = " ".repeat(cols.saturating_sub(width) / 2);
        let mut lines = header(cols, rows);
        let input = format!("  ❯ {}▏", truncate(&value, width.saturating_sub(8)));
        let card = [
            rule(width, '╭', '╮'),
            frame_row(&format!("  {prompt}"), "esc  ", width, false),
            rule(width, '├', '┤'),
            frame_row(&input, "", width, false),
            rule(width, '├', '┤'),
            frame_row("  enter xác nhận · esc quay lại", "", width, false),
            rule(width, '╰', '╯'),
        ];
        lines.extend(card.into_iter().map(|line| format!("{pad}{line}")));
        paint(&lines)?;
        match read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                KeyCode::Esc => return Err(aborted()),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(aborted());
                }
                KeyCode::Enter => return Ok(value.trim().into()),
                KeyCode::Backspace => {
                    value.pop();
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    value.clear()
                }
                KeyCode::Char(c)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    value.push(c)
                }
                _ => {}
            },
            Event::Paste(pasted) => value.push_str(&clean(&pasted)),
            _ => {}
        }
    }
}
pub fn confirm(prompt: &str) -> Result<bool, String> {
    select(
        prompt,
        &[
            Choice::new("Quay lại", "", ""),
            Choice::new("Xác nhận", "", ""),
        ],
    )
    .map(|i| i == 1)
}

/// Keep long provider requests visibly active without polluting JSON output.
pub async fn loading<T>(
    message: &str,
    future: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    if !io::stdout().is_terminal() {
        return future.await;
    }
    tokio::pin!(future);
    let mut ticker = tokio::time::interval(std::time::Duration::from_millis(80));
    let frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    let mut frame = 0;
    loop {
        tokio::select! {
            result = &mut future => return result,
            _ = ticker.tick() => {
                let (cols, rows) = dimensions();
                let mut lines = header(cols, rows);
                let text = truncate(&format!("{} {message}", frames[frame % frames.len()]), cols.saturating_sub(4));
                lines.push(centered(&color(&text, PRIMARY), text.width(), cols));
                paint(&lines)?;
                frame += 1;
            }
        }
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn metadata_keeps_provider_facts_and_nested_studio_names_readable() {
        let v = json!({"title":"Anime", "type":"TV", "currentEpisode":8,"totalEpisodes":12,"year":2026,"status":"Ongoing","subtitleLanguages":"Vi,En","studios":[{"titles":{"en":"Studio Name"}}],"description":"<p>Long plot.</p>","rating":9,"aired":{"from":"2026-11-01","to":"Unknown"}});
        assert_eq!(
            anime_summary(&v),
            "TV · 2026 · Tập 8/12 · Đang phát · Vi,En"
        );
        let text = detail_text(&v);
        assert!(text.contains("Studio: Studio Name"));
        assert!(text.contains("Điểm: 9"));
        assert!(text.contains("Long plot."));
        assert!(text.contains("Lịch phát: 2026-11-01"));
        assert!(!text.contains("Unknown"));
        assert!(!text.contains("null"));
    }
}
