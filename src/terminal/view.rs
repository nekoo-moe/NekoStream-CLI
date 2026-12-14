//! Layout for interactive terminal panels. Click targets use the same cell
//! positions as the visible rows, including after filtering and resizing.
use super::{Choice, Screen, anime_summary, clean, dimensions, truncate, value_text};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use std::{ops::Range, sync::LazyLock};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub const LOGO: [&str; 3] = [
    "█▄  █ █▀▀▀ █  █ █▀▀█   ▄▀▀▀ ▀▀█▀▀ █▀▀█ █▀▀▀ █▀▀█ █▀▄▀█",
    "█ ▀▄█ █▀▀  █▄▀  █  █   ▀▀▀▄   █   █▀▀▄ █▀▀  █▄▄█ █ █ █",
    "▀   ▀ ▀▀▀▀ ▀  ▀ ▀▀▀▀   ▀▀▀▀   ▀   ▀  ▀ ▀▀▀▀ ▀  ▀ ▀   ▀",
];

#[derive(Clone, Copy)]
pub(super) struct Theme(bool);

pub(super) fn use_color(is_terminal: bool, no_color: bool, term: Option<&str>, ansi: bool) -> bool {
    is_terminal && !no_color && term != Some("dumb") && ansi
}

pub(super) fn ansi_available() -> bool {
    #[cfg(windows)]
    return crossterm::ansi_support::supports_ansi();
    #[cfg(not(windows))]
    true
}

impl Theme {
    pub(super) fn detect(is_terminal: bool) -> Self {
        static NO_COLOR: LazyLock<bool> = LazyLock::new(|| std::env::var_os("NO_COLOR").is_some());
        static TERM: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("TERM").ok());
        Self(use_color(
            is_terminal,
            *NO_COLOR,
            TERM.as_deref(),
            ansi_available(),
        ))
    }

    #[cfg(test)]
    pub(super) const fn plain() -> Self {
        Self(false)
    }

    pub(super) fn style(self, text: &str, style: Style) -> String {
        if !self.0 || text.is_empty() {
            return text.into();
        }
        let sgr = match style {
            Style::Accent => "1;38;2;95;145;176",
            Style::SecondaryAccent => "1;38;2;83;131;142",
            Style::Quiet => "39",
            Style::Border => "38;2;75;101;117",
            Style::Header => "1;38;2;211;227;236;48;2;30;43;53",
            Style::Section => "1;38;2;175;203;220;48;2;24;38;47",
            Style::Body => "38;2;199;214;224;48;2;20;27;33",
            Style::Alternate => "38;2;199;214;224;48;2;24;32;39",
            Style::Details => "38;2;155;178;193;48;2;20;27;33",
            Style::AlternateDetails => "38;2;155;178;193;48;2;24;32;39",
            Style::Selected => "1;38;2;224;237;244;48;2;39;62;75",
            Style::Input => "1;38;2;211;227;236;48;2;29;45;56",
            Style::Button => "1;38;2;208;226;236;48;2;43;63;76",
            Style::Success => "1;38;2;60;136;96",
            Style::Error => "1;38;2;184;77;84",
        };
        format!("\x1b[{sgr}m{text}\x1b[0m")
    }
}

#[derive(Clone, Copy)]
pub(super) enum Style {
    Accent,
    SecondaryAccent,
    Quiet,
    Border,
    Header,
    Section,
    Body,
    Alternate,
    Details,
    AlternateDetails,
    Selected,
    Input,
    Button,
    Success,
    Error,
}

#[derive(Clone, Copy)]
pub(super) struct Viewport {
    cols: usize,
    rows: usize,
    theme: Theme,
}

impl Viewport {
    pub(super) fn new((cols, rows): (usize, usize), theme: Theme) -> Self {
        Self { cols, rows, theme }
    }

    pub(super) fn current(theme: Theme) -> Self {
        Self::new(dimensions(), theme)
    }

    fn center(self, text: &str, style: Style, width: usize) -> String {
        let text = truncate(text, self.cols.saturating_sub(2).min(width));
        let pad = " ".repeat((self.cols - text.width()) / 2);
        format!("{pad}{}", self.theme.style(&text, style))
    }

    pub(super) fn header(self, screen: &Screen, budget: usize, width: usize) -> Vec<String> {
        if budget == 0 {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if budget >= 3 {
            lines.push(String::new());
        }
        match screen {
            Screen::Brand | Screen::Home(..) => {
                if self.cols >= 64 && self.rows >= 36 && budget >= 6 {
                    let colors = [Style::Accent, Style::Accent, Style::SecondaryAccent];
                    for (line, style) in LOGO.iter().zip(colors) {
                        lines.push(self.center(line, style, width));
                    }
                } else {
                    lines.push(self.center("◆ NEKOSTREAM", Style::Accent, width));
                }
                if let Screen::Home(provider, identity) = screen {
                    lines.push(self.center(
                        &clean(&format!(
                            "{provider}  ·  {identity}  ·  v{}",
                            env!("CARGO_PKG_VERSION")
                        )),
                        Style::Quiet,
                        width,
                    ));
                }
            }
            Screen::Detail(_) => return Vec::new(),
        }
        if lines.len() < budget && budget >= 4 {
            lines.push(String::new());
        }
        lines.truncate(budget);
        lines
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Choose(usize),
    Focus(usize),
    Back,
    Submit,
    ScrollTo(usize),
}

struct Target {
    row: usize,
    columns: Range<usize>,
    action: Action,
}

#[derive(Clone, Copy)]
struct Span<'a> {
    text: &'a str,
    style: Style,
    action: Option<Action>,
}

impl<'a> Span<'a> {
    fn text(text: &'a str, style: Style) -> Self {
        Self {
            text,
            style,
            action: None,
        }
    }

    fn button(text: &'a str, style: Style, action: Option<Action>) -> Self {
        Self::text(
            text,
            if action.is_some() {
                style
            } else {
                Style::Details
            },
        )
        .with_action(action)
    }

    fn with_action(self, action: Option<Action>) -> Self {
        Self { action, ..self }
    }
}

pub(super) struct Panel {
    pub(super) lines: Vec<String>,
    targets: Vec<Target>,
    view: Viewport,
    x: usize,
    width: usize,
}

impl Panel {
    fn new(view: Viewport, screen: Option<&Screen>, max_width: usize, minimum: usize) -> Self {
        let width = view
            .cols
            .saturating_sub(if view.cols >= 36 { 4 } else { 2 })
            .clamp(2, max_width);
        let lines = screen.map_or_else(Vec::new, |screen| {
            view.header(screen, view.rows.saturating_sub(minimum + 1).min(8), width)
        });
        Self {
            lines,
            targets: Vec::new(),
            view,
            x: (view.cols - width) / 2,
            width,
        }
    }

    fn available(&self) -> usize {
        self.view.rows.saturating_sub(self.lines.len() + 1)
    }

    fn inner(&self) -> usize {
        self.width - 2
    }

    fn rule(&mut self, left: char, right: char) {
        if self.available() > 0 {
            let rule = format!("{left}{}{right}", "━".repeat(self.inner()));
            self.lines.push(format!(
                "{}{}",
                " ".repeat(self.x),
                self.view.theme.style(&rule, Style::Border)
            ));
        }
    }

    fn row(&mut self, spans: &[Span<'_>], surface: Style) {
        if self.available() == 0 {
            return;
        }
        let theme = self.view.theme;
        let border = theme.style("┃", Style::Border);
        let mut line = format!("{}{border}", " ".repeat(self.x));
        let mut used = 0;
        for span in spans {
            let text = truncate(span.text, self.inner() - used);
            let width = text.width();
            if let Some(action) = span.action.filter(|_| width > 0) {
                let start = self.x + 1 + used;
                self.targets.push(Target {
                    row: self.lines.len(),
                    columns: start..start + width,
                    action,
                });
            }
            line.push_str(&theme.style(&text, span.style));
            used += width;
        }
        line.push_str(&theme.style(&" ".repeat(self.inner() - used), surface));
        line.push_str(&border);
        self.lines.push(line);
    }

    fn pair(&mut self, left: Span<'_>, right: &[Span<'_>], surface: Style) {
        let right_width = right.iter().map(|span| span.text.width()).sum::<usize>();
        let available = self.inner().saturating_sub(right_width);
        let left_text = truncate(left.text, available.saturating_sub(1));
        let gap = " ".repeat(available.saturating_sub(left_text.width()));
        let mut spans = vec![
            Span {
                text: &left_text,
                ..left
            },
            Span::text(&gap, surface),
        ];
        spans.extend_from_slice(right);
        self.row(&spans, surface);
    }

    fn start(&mut self, title: &str, back: &str) {
        self.rule('┏', '┓');
        let button = match self.inner() {
            28.. => back,
            14.. => "[ Esc ]",
            _ => " ‹ ",
        };
        self.pair(
            Span::text(&format!("  {}", clean(title)), Style::Header),
            &[Span::button(button, Style::Button, Some(Action::Back))],
            Style::Header,
        );
    }

    fn text(&mut self, text: &str, style: Style) {
        self.row(&[Span::text(text, style)], style);
    }

    fn preview_text(&mut self, text: &str, style: Style, limit: usize) -> usize {
        if limit == 0 || text.is_empty() {
            return 0;
        }
        let width = self.inner().saturating_sub(4).max(1);
        let lines = wrap(text, width);
        let count = lines.len().min(limit);
        let clipped = lines.len() > limit;
        for (index, mut line) in lines.into_iter().take(count).enumerate() {
            if clipped && index + 1 == count {
                line.push('…');
                line = truncate(&line, width);
            }
            self.text(&format!("  {line}"), style);
        }
        count
    }

    fn anime_context(&mut self, screen: &Screen, budget: usize) {
        let Screen::Detail(value) = screen else {
            return;
        };
        if budget == 0 {
            return;
        }
        let title = value["title"].as_str().unwrap_or("Anime");
        let title_limit = if budget >= 5 { 2 } else { 1 };
        let mut left = budget - self.preview_text(title, Style::Section, title_limit);
        left -= self.preview_text(&anime_summary(value), Style::Details, left.min(1));
        if left == 0 {
            return;
        }

        let facts = [
            value_text(&value["titleAlt"]),
            value_text(&value["genres"]),
            value["rating"]
                .as_f64()
                .map(|n| format!("Điểm {n}"))
                .unwrap_or_default(),
            value_text(&value["duration"]),
            value_text(&value["studios"]),
        ];
        let facts = facts
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        left -= self.preview_text(&facts, Style::Details, 1);
        if left == 0 {
            return;
        }

        if let Some(description) = ["descriptionVi", "description", "descriptionEn", "synopsis"]
            .iter()
            .find_map(|key| value[*key].as_str().filter(|s| !s.is_empty()))
        {
            let description = scraper::Html::parse_fragment(description)
                .root_element()
                .text()
                .collect::<Vec<_>>()
                .join(" ");
            self.preview_text(&description, Style::Body, left.min(2));
        }
    }

    fn choice(&mut self, spans: &[Span<'_>], style: Style, source: usize) {
        let row = self.lines.len();
        self.row(spans, style);
        self.bind_choice(row, source);
    }

    fn bind_choice(&mut self, row: usize, source: usize) {
        if self.lines.len() > row {
            self.targets.push(Target {
                row,
                columns: self.x + 1..self.x + self.width - 1,
                action: Action::Choose(source),
            });
        }
    }

    pub(super) fn clicked(&self, event: MouseEvent) -> Option<Action> {
        if event.kind != MouseEventKind::Down(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|target| {
                target.row == usize::from(event.row)
                    && target.columns.contains(&usize::from(event.column))
            })
            .map(|target| target.action)
    }

    fn navigation(
        &mut self,
        label: &str,
        position: &str,
        previous: Option<Action>,
        next: Option<Action>,
    ) {
        if previous.is_none() && next.is_none() {
            self.text(label, Style::Details);
            return;
        }
        let (prev_label, next_label) = match self.inner() {
            44.. => ("[ ‹ Trước ]", "[ Sau › ]"),
            18.. => ("[ ‹ ]", "[ › ]"),
            _ => ("‹", "›"),
        };
        let narrow = self.inner() < 18;
        let meter_width = self
            .inner()
            .saturating_sub(prev_label.width() + next_label.width());
        let position = truncate(
            position,
            meter_width.saturating_sub(if narrow { 0 } else { 4 }),
        );
        let meter = if narrow {
            position
        } else {
            format!("  {position}  ")
        };
        self.pair(
            Span::text(label, Style::Details),
            &[
                Span::button(prev_label, Style::Button, previous),
                Span::text(&meter, Style::Details),
                Span::button(next_label, Style::Button, next),
            ],
            Style::Details,
        );
    }
}

#[derive(Clone, Copy)]
pub(super) struct Page {
    pub(super) previous: Option<usize>,
    pub(super) next: Option<usize>,
}

fn starts(
    choices: &[(usize, &Choice)],
    capacity: usize,
    show_sections: bool,
    expanded: bool,
) -> Vec<usize> {
    let mut starts = vec![0];
    let mut used = 0;
    let mut section = "";
    for (index, (_, choice)) in choices.iter().enumerate() {
        let group = show_sections && !choice.section.is_empty();
        let height = 1 + usize::from(expanded && !choice.description.is_empty());
        let cost = height + usize::from(group && section != choice.section);
        if used > 0 && used + cost > capacity {
            starts.push(index);
            used = height + usize::from(group);
        } else {
            used += cost;
        }
        section = &choice.section;
    }
    starts
}

pub(super) fn menu(
    view: Viewport,
    screen: &Screen,
    prompt: &str,
    query: &str,
    choices: &[(usize, &Choice)],
    selected: usize,
) -> (Panel, Page) {
    let show_hints = view.rows >= 14 && view.cols >= 45;
    let show_filter = if query.is_empty() {
        view.rows >= 12 && view.cols >= 25
    } else {
        view.rows >= 8 && view.cols >= 12
    };
    let footer = 3 + usize::from(show_hints);
    let mut panel = Panel::new(
        view,
        Some(screen),
        94,
        3 + usize::from(show_filter) + footer,
    );
    let back = if matches!(screen, Screen::Home(..)) && prompt == "Trang chủ" {
        "[ Thoát · Esc ]"
    } else {
        "[ Quay lại · Esc ]"
    };
    panel.start(prompt, back);
    let context_rows = panel
        .available()
        .saturating_sub(footer + usize::from(show_filter) + 2);
    panel.anime_context(screen, context_rows.min(6));
    if show_filter {
        if query.is_empty() {
            panel.text("  /  Gõ để lọc danh sách", Style::Details);
        } else {
            panel.text(&format!("  /  {query}"), Style::Input);
        }
    }

    let capacity = panel.available().saturating_sub(footer).max(1);
    let show_sections = query.is_empty() && capacity >= 4 && panel.inner() >= 18;
    let expanded = view.rows >= 34 && capacity >= 12 && panel.inner() >= 52;
    let pages = starts(choices, capacity, show_sections, expanded);
    let page = pages
        .partition_point(|&start| start <= selected)
        .saturating_sub(1);
    let previous = page.checked_sub(1).map(|index| pages[index]);
    let next = pages.get(page + 1).copied();
    let start = pages[page];
    let end = next.unwrap_or(choices.len());

    let mut section = "";
    for (index, &(source, choice)) in choices.iter().enumerate().take(end).skip(start) {
        if show_sections && !choice.section.is_empty() && choice.section != section {
            panel.text(
                &format!("  ■ {}", clean(&choice.section).to_uppercase()),
                Style::Section,
            );
        }
        section = &choice.section;

        let active = index == selected;
        let (body, detail) = if active {
            (Style::Selected, Style::Selected)
        } else if index % 2 == 0 {
            (Style::Body, Style::Details)
        } else {
            (Style::Alternate, Style::AlternateDetails)
        };
        let title = format!(
            " {} {}  {}",
            if active { '►' } else { ' ' },
            if index < 9 {
                char::from(b'1' + index as u8)
            } else {
                '·'
            },
            clean(&choice.title)
        );
        let description = clean(&choice.description);
        if expanded || panel.inner() < 33 || description.is_empty() {
            panel.choice(&[Span::text(&title, body)], body, source);
            if expanded && !choice.description.is_empty() {
                panel.choice(
                    &[Span::text(&format!("      {description}"), detail)],
                    body,
                    source,
                );
            }
        } else {
            let description = format!("{}  ", truncate(&description, panel.inner() / 2 - 2));
            let row = panel.lines.len();
            panel.pair(
                Span::text(&title, body),
                &[Span::text(&description, detail)],
                body,
            );
            panel.bind_choice(row, source);
        }
    }
    if choices.is_empty() {
        panel.text("  Không tìm thấy mục phù hợp", Style::Body);
    }
    panel.rule('┣', '┫');
    let label = format!("  {} mục", choices.len());
    panel.navigation(
        &label,
        &format!("{}/{}", page + 1, pages.len()),
        previous.map(Action::Focus),
        next.map(Action::Focus),
    );
    if show_hints {
        let hints = if panel.inner() >= 67 {
            "  Nhấp / Enter chọn · Cuộn / ↑↓ di chuyển · 1–9 tới mục"
        } else {
            "  Nhấp / Enter chọn · Cuộn / ↑↓"
        };
        panel.text(hints, Style::Details);
    }
    panel.rule('┗', '┛');
    (panel, Page { previous, next })
}

pub(super) fn form(view: Viewport, screen: &Screen, prompt: &str, value: &str) -> Panel {
    let roomy = view.rows >= 13;
    let mut panel = Panel::new(view, Some(screen), 74, 6 + usize::from(roomy));
    panel.start(prompt, "[ Quay lại · Esc ]");
    let context_rows = panel.available().saturating_sub(4 + usize::from(roomy));
    panel.anime_context(screen, context_rows.min(1));
    if roomy {
        panel.text("", Style::Body);
    }
    let width = panel.inner().saturating_sub(7);
    let mut tail = String::new();
    for c in value.chars().rev().filter(|c| !c.is_control()) {
        if tail.width() + c.width().unwrap_or(0) > width {
            break;
        }
        tail.push(c);
    }
    let tail: String = tail.chars().rev().collect();
    panel.text(&format!("  › {tail}▏"), Style::Input);
    panel.rule('┣', '┫');
    let (hint, submit) = if panel.inner() >= 51 {
        ("  Backspace xóa · Ctrl+U xóa hết", "[ Xác nhận · Enter ]")
    } else if panel.inner() >= 21 {
        ("", "[ Xác nhận ]")
    } else {
        ("", "[ Enter ]")
    };
    panel.pair(
        Span::text(hint, Style::Details),
        &[Span::button(submit, Style::Selected, Some(Action::Submit))],
        Style::Details,
    );
    panel.rule('┗', '┛');
    panel
}

pub(super) fn document(
    view: Viewport,
    title: &str,
    text: &str,
    offset: &mut usize,
) -> (Panel, usize, usize) {
    let mut panel = Panel::new(view, None, 94, 0);
    panel.start(title, "[ Quay lại · Esc ]");
    let content_width = panel.inner().saturating_sub(4).max(1);
    let content: Vec<_> = text
        .lines()
        .flat_map(|line| wrap(line, content_width))
        .collect();
    let size = panel.available().saturating_sub(3).max(1);
    let last = content.len().saturating_sub(size);
    *offset = (*offset).min(last);
    for line in content.iter().skip(*offset).take(size) {
        panel.text(&format!("  {line}"), Style::Body);
    }
    panel.rule('┣', '┫');
    let hint = if last > 0 {
        "  Cuộn / ↑↓ · PgUp / PgDn"
    } else {
        "  Enter quay lại"
    };
    panel.navigation(
        hint,
        &format!("{}/{}", (*offset + 1).min(content.len()), content.len()),
        (*offset > 0).then(|| Action::ScrollTo(offset.saturating_sub(size))),
        (*offset < last).then(|| Action::ScrollTo((*offset + size).min(last))),
    );
    panel.rule('┗', '┛');
    (panel, size, last)
}

pub(super) fn loading(view: Viewport, screen: &Screen, message: &str) -> Panel {
    let mut panel = Panel::new(view, Some(screen), 74, 3);
    panel.rule('┏', '┓');
    panel.anime_context(screen, panel.available().saturating_sub(2).min(1));
    panel.text(&format!("  {}", clean(message)), Style::Header);
    panel.rule('┗', '┛');
    panel
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in clean(text).split_whitespace() {
        if !line.is_empty() {
            if line.width() + word.width() + 1 > width {
                lines.push(std::mem::take(&mut line));
            } else {
                line.push(' ');
            }
        }
        for c in word.chars() {
            let char_width = c.width().unwrap_or(0);
            if !line.is_empty() && line.width() + char_width > width {
                lines.push(std::mem::take(&mut line));
            }
            line.push(if char_width <= width { c } else { '…' });
        }
    }
    lines.push(line);
    lines
}
