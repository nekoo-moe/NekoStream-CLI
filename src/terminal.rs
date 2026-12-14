//! Native interactive terminal UI for NekoStream.
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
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
mod view;
pub use updater::{UpdateProgress, UpdateStage, render_update_progress};
pub use view::LOGO;
use view::{Action, Theme, Viewport};

#[derive(Clone, Default)]
enum Screen {
    #[default]
    Brand,
    Home(String, String),
    Detail(Value),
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
    let theme = Theme::detect(true);
    let mut offset: usize = 0;
    loop {
        let (panel, size, last) =
            view::document(Viewport::current(theme), title, text, &mut offset);
        paint(&panel.lines)?;
        match read()? {
            Event::Key(key) => match key.code {
                KeyCode::Esc | KeyCode::Enter => return Ok(()),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(aborted());
                }
                KeyCode::Up => offset = offset.saturating_sub(1),
                KeyCode::Down => offset = (offset + 1).min(last),
                KeyCode::PageUp => offset = offset.saturating_sub(size),
                KeyCode::PageDown => offset = (offset + size).min(last),
                KeyCode::Home => offset = 0,
                KeyCode::End => offset = last,
                _ => {}
            },
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => offset = offset.saturating_sub(3),
                MouseEventKind::ScrollDown => offset = (offset + 3).min(last),
                _ => match panel.clicked(mouse) {
                    Some(Action::Back) => return Ok(()),
                    Some(Action::ScrollTo(line)) => offset = line,
                    _ => {}
                },
            },
            _ => {}
        }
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
    if width == 0 {
        return String::new();
    }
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
    out.push('…');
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
fn current_screen() -> Screen {
    SCREEN.lock().map(|s| s.clone()).unwrap_or_default()
}

struct RawTerminal {
    mouse: bool,
    bracketed_paste: bool,
}
impl RawTerminal {
    fn enter() -> Result<Self, String> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err("usage: menu cần TTY; dùng nekostream help để xem lệnh".into());
        }
        terminal::enable_raw_mode().map_err(|e| e.to_string())?;
        let mut guard = Self {
            mouse: false,
            bracketed_paste: false,
        };
        let mut out = io::stdout().lock();
        execute!(out, Hide).map_err(|e| e.to_string())?;
        if view::ansi_available() {
            guard.bracketed_paste = true;
            execute!(out, EnableBracketedPaste).map_err(|e| e.to_string())?;
        }
        // A terminal that declines mouse reporting can still use every key.
        guard.mouse = execute!(out, EnableMouseCapture).is_ok();
        Ok(guard)
    }
}
impl Drop for RawTerminal {
    fn drop(&mut self) {
        let mut out = io::stdout().lock();
        if self.mouse {
            let _ = execute!(out, DisableMouseCapture);
        }
        if self.bracketed_paste {
            let _ = execute!(out, DisableBracketedPaste);
        }
        let _ = execute!(out, EndSynchronizedUpdate, Show);
        let _ = terminal::disable_raw_mode();
    }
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
    loop {
        let event = event::read().map_err(|e| format!("terminal: {e}"))?;
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => {}
            Event::Mouse(mouse)
                if !matches!(
                    mouse.kind,
                    MouseEventKind::Down(MouseButton::Left)
                        | MouseEventKind::ScrollUp
                        | MouseEventKind::ScrollDown
                ) => {}
            Event::FocusGained | Event::FocusLost => {}
            _ => return Ok(event),
        }
    }
}
fn aborted() -> String {
    "cancelled: đã quay lại".into()
}

fn filter_choices<'a>(choices: &'a [Choice], query: &str) -> Vec<(usize, &'a Choice)> {
    let term = normalized(query);
    choices
        .iter()
        .enumerate()
        .filter(|(_, choice)| {
            term.is_empty()
                || normalized(&format!("{} {}", choice.title, choice.description)).contains(&term)
        })
        .collect()
}

/// Searchable, paginated menu. The visible row links to the original choice
/// index so filtering and paging keep the caller's routing intact.
pub fn select(prompt: &str, choices: &[Choice]) -> Result<usize, String> {
    if choices.is_empty() {
        return Err("not_found: danh sách trống".into());
    }
    let _raw = RawTerminal::enter()?;
    let theme = Theme::detect(true);
    let screen = current_screen();
    let mut query = String::new();
    let mut selected: usize = 0;
    loop {
        let filtered = filter_choices(choices, &query);
        let last = filtered.len().saturating_sub(1);
        selected = selected.min(last);
        let (panel, page) = view::menu(
            Viewport::current(theme),
            &screen,
            prompt,
            &query,
            &filtered,
            selected,
        );
        paint(&panel.lines)?;
        match read()? {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Err(aborted()),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(aborted());
                }
                KeyCode::Enter if !filtered.is_empty() => return Ok(filtered[selected].0),
                KeyCode::Up if !filtered.is_empty() => {
                    selected = (selected + filtered.len() - 1) % filtered.len();
                }
                KeyCode::Down if !filtered.is_empty() => selected = (selected + 1) % filtered.len(),
                KeyCode::Home => selected = 0,
                KeyCode::End => selected = last,
                KeyCode::PageUp => selected = page.previous.unwrap_or(0),
                KeyCode::PageDown => selected = page.next.unwrap_or(last),
                KeyCode::Backspace => {
                    query.pop();
                    selected = 0;
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    query.clear();
                    selected = 0;
                }
                KeyCode::Char(c @ '1'..='9')
                    if query.is_empty() && usize::from(c as u8 - b'1') < filtered.len() =>
                {
                    selected = usize::from(c as u8 - b'1');
                }
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key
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
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => selected = selected.saturating_sub(1),
                MouseEventKind::ScrollDown => selected = (selected + 1).min(last),
                _ => match panel.clicked(mouse) {
                    Some(Action::Choose(index)) => return Ok(index),
                    Some(Action::Back) => return Err(aborted()),
                    Some(Action::Focus(index)) => selected = index,
                    _ => {}
                },
            },
            _ => {}
        }
    }
}

pub fn text(prompt: &str) -> Result<String, String> {
    let _raw = RawTerminal::enter()?;
    let theme = Theme::detect(true);
    let screen = current_screen();
    let mut value = String::new();
    loop {
        let panel = view::form(Viewport::current(theme), &screen, prompt, &value);
        paint(&panel.lines)?;
        match read()? {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Err(aborted()),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(aborted());
                }
                KeyCode::Enter => return Ok(value.trim().into()),
                KeyCode::Backspace => {
                    value.pop();
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    value.clear();
                }
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    value.push(c);
                }
                _ => {}
            },
            Event::Paste(pasted) => value.push_str(&clean(&pasted)),
            Event::Mouse(mouse) => match panel.clicked(mouse) {
                Some(Action::Back) => return Err(aborted()),
                Some(Action::Submit) => return Ok(value.trim().into()),
                _ => {}
            },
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
    let theme = Theme::detect(true);
    let screen = current_screen();
    tokio::pin!(future);
    let mut ticker = tokio::time::interval(std::time::Duration::from_millis(80));
    let frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    let mut frame = 0;
    loop {
        tokio::select! {
            result = &mut future => return result,
            _ = ticker.tick() => {
                let text = format!("{}  {message}", frames[frame % frames.len()]);
                let panel = view::loading(Viewport::current(theme), &screen, &text);
                paint(&panel.lines)?;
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

#[cfg(test)]
mod interaction_tests {
    use super::*;
    use crossterm::event::MouseEvent;
    use view::{Action, Theme, Viewport};

    #[test]
    fn color_is_automatic_when_term_is_unset_and_vt_is_available() {
        assert!(view::use_color(true, false, None, true));
        assert!(!view::use_color(true, true, None, true));
        assert!(!view::use_color(true, false, Some("dumb"), true));
        assert!(!view::use_color(false, false, Some("xterm"), true));
        assert!(!view::use_color(true, false, None, false));
    }

    #[test]
    fn clicking_a_filtered_choice_uses_its_source_index() {
        let choices = [
            Choice::new("Tìm anime", "Tìm theo tên phim", "Khám phá"),
            Choice::new("Lịch chiếu", "Xem lịch trong tuần", "Khám phá"),
        ];
        let filtered = filter_choices(&choices, "lich");
        let (panel, _) = view::menu(
            Viewport::new((80, 40), Theme::plain()),
            &Screen::Brand,
            "Trang chủ",
            "lich",
            &filtered,
            0,
        );
        let row = panel
            .lines
            .iter()
            .position(|line| line.contains("Lịch chiếu"))
            .unwrap();
        let click = |column, kind| MouseEvent {
            kind,
            column,
            row: row as u16,
            modifiers: KeyModifiers::NONE,
        };
        let left = MouseEventKind::Down(MouseButton::Left);
        assert_eq!(panel.clicked(click(20, left)), Some(Action::Choose(1)));
        assert_eq!(panel.clicked(click(0, left)), None);
        assert_eq!(
            panel.clicked(click(20, MouseEventKind::Up(MouseButton::Left))),
            None
        );
        assert_eq!(
            panel.clicked(MouseEvent {
                row: row as u16 + 1,
                ..click(20, left)
            }),
            Some(Action::Choose(1))
        );
    }

    #[test]
    fn menu_fits_small_terminals_and_keeps_the_selected_choice_visible() {
        let choices: Vec<_> = (0..13)
            .map(|i| {
                Choice::new(
                    format!("Mục {i:02}"),
                    "Ｍô tả rất dài".repeat(10),
                    format!("Nhóm {i}"),
                )
            })
            .collect();
        let filtered = filter_choices(&choices, "");
        for size @ (cols, rows) in [(16, 8), (44, 12), (80, 25), (120, 50)] {
            let (panel, _) = view::menu(
                Viewport::new(size, Theme::plain()),
                &Screen::Home("AnimeVietsub".into(), "Chưa đăng nhập".into()),
                "Trang chủ",
                "",
                &filtered,
                12,
            );
            assert!(panel.lines.len() < rows);
            assert!(panel.lines.iter().all(|line| line.width() <= cols));
            assert!(
                panel
                    .lines
                    .iter()
                    .any(|line| line.contains("►") && line.contains("Mục 12"))
            );
        }
    }

    #[test]
    fn long_anime_metadata_stays_within_the_menu_border() {
        let screen = Screen::Detail(serde_json::json!({
            "title": format!("Tên anime {}", "東京".repeat(75)),
            "titleAlt": format!("Другие названия {}", "A long alternate title ".repeat(20)),
            "type": "TV",
            "year": 2024,
            "descriptionVi": format!("<p>Nội dung {}</p>", "mô tả tiếng Việt ".repeat(40)),
        }));
        let choices = [Choice::new("Thông tin đầy đủ", "", "")];
        let filtered = filter_choices(&choices, "");

        for (cols, rows) in [(48, 18), (210, 50)] {
            let (panel, _) = view::menu(
                Viewport::new((cols, rows), Theme::plain()),
                &screen,
                "Thông tin anime",
                "",
                &filtered,
                0,
            );
            let top = panel
                .lines
                .iter()
                .position(|line| line.contains('┏'))
                .unwrap();
            let line_width = panel.lines[top].width();
            assert!(
                panel.lines[top..]
                    .iter()
                    .all(|line| line.width() == line_width)
            );
            for text in [
                "Tên anime",
                "Другие названия",
                "Nội dung",
                "Thông tin đầy đủ",
            ] {
                assert!(
                    panel.lines[top + 1..]
                        .iter()
                        .any(|line| line.contains(text)),
                    "{text} should be visible inside the card at {cols} columns",
                );
            }
            assert!(panel.lines[..top].iter().all(|line| line.trim().is_empty()));
            assert!(panel.lines.len() < rows);
        }
    }

    #[test]
    fn form_buttons_accept_and_cancel_at_their_visible_positions() {
        let panel = view::form(
            Viewport::new((60, 20), Theme::plain()),
            &Screen::Brand,
            "Tìm anime",
            "one",
        );
        let click = |label: &str| {
            let (row, line) = panel
                .lines
                .iter()
                .enumerate()
                .find(|(_, line)| line.contains(label))
                .unwrap();
            let column = line[..line.find(label).unwrap()].width() as u16;
            panel.clicked(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column,
                row: row as u16,
                modifiers: KeyModifiers::NONE,
            })
        };
        assert_eq!(click("Xác nhận"), Some(Action::Submit));
        assert_eq!(click("Quay lại"), Some(Action::Back));
    }
}
