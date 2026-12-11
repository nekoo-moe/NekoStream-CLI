//! Updater presentation. Percentages describe archive bytes, never installation.
use super::view::Style;
use super::*;
use std::time::{Duration, Instant};
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateStage {
    #[default]
    Checking,
    Checksum,
    Downloading,
    Verifying,
    Extracting,
    Validating,
    Installing,
    Ready,
    Current,
    Failed,
}
impl UpdateStage {
    fn title(self) -> &'static str {
        match self {
            Self::Checking => "Kiểm tra bản phát hành",
            Self::Checksum => "Lấy mã kiểm tra SHA-256",
            Self::Downloading => "Đang tải gói cập nhật",
            Self::Verifying => "Xác minh SHA-256",
            Self::Extracting => "Giải nén gói cập nhật",
            Self::Validating => "Kiểm tra CLI và player CEF",
            Self::Installing => "Cài đặt và chuyển phiên bản",
            Self::Ready => "Cài đặt hoàn tất",
            Self::Current => "Đang dùng phiên bản mới nhất",
            Self::Failed => "Cập nhật chưa hoàn tất",
        }
    }

    fn compact_title(self) -> &'static str {
        match self {
            Self::Checking => "Kiểm tra",
            Self::Checksum => "Lấy SHA-256",
            Self::Downloading => "Đang tải",
            Self::Verifying => "Xác minh",
            Self::Extracting => "Giải nén",
            Self::Validating => "Kiểm tra gói",
            Self::Installing => "Cài đặt",
            Self::Ready => "Hoàn tất",
            Self::Current => "Mới nhất",
            Self::Failed => "Thất bại",
        }
    }
}

#[derive(Clone, Debug)]
pub struct UpdateProgress {
    pub stage: UpdateStage,
    /// Stage frames are acknowledged before the updater starts the next step.
    pub revision: u64,
    pub release: Value,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub transfer_started: Instant,
    pub detail: String,
}
impl Default for UpdateProgress {
    fn default() -> Self {
        Self {
            stage: UpdateStage::Checking,
            revision: 0,
            release: Value::Null,
            downloaded: 0,
            total: None,
            transfer_started: Instant::now(),
            detail: String::new(),
        }
    }
}
impl UpdateProgress {
    pub fn stage(&mut self, stage: UpdateStage, detail: impl Into<String>) {
        self.stage = stage;
        self.revision += 1;
        self.detail = detail.into();
    }
    pub fn transfer(&mut self, total: Option<u64>, detail: &str) {
        self.stage(UpdateStage::Downloading, detail);
        self.downloaded = 0;
        self.total = total.filter(|n| *n > 0);
        self.transfer_started = Instant::now();
    }
}

fn bytes(size: u64) -> String {
    let size = size as f64;
    if size >= 1024. * 1024. * 1024. {
        format!("{:.2} GiB", size / (1024. * 1024. * 1024.))
    } else if size >= 1024. * 1024. {
        format!("{:.1} MiB", size / (1024. * 1024.))
    } else if size >= 1024. {
        format!("{:.1} KiB", size / 1024.)
    } else {
        format!("{size:.0} B")
    }
}
fn duration(seconds: u64) -> String {
    if seconds >= 3600 {
        format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60)
    } else {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    }
}
// Remote release text is untrusted terminal input. Strip the whole ANSI/OSC
// sequence before wrapping, not just ESC while leaving its payload visible.
fn unescaped(text: &str) -> std::borrow::Cow<'_, str> {
    static ESCAPES: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|.)")
            .expect("constant terminal escape pattern")
    });
    ESCAPES.replace_all(text, "")
}
fn safe(text: &str) -> String {
    clean(&unescaped(text))
        .chars()
        .filter(|c| !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .collect()
}
fn version_text(release: &Value) -> String {
    let current = release["currentVersion"]
        .as_str()
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    release["latestVersion"].as_str().map_or_else(
        || format!("v{}", current.trim_start_matches('v')),
        |latest| format!("v{} → {}", current.trim_start_matches('v'), safe(latest)),
    )
}
fn message_pages(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut pages = Vec::new();
    let mut page = String::new();
    for word in text.split_whitespace() {
        if !page.is_empty() && page.width() + word.width() + 1 > width {
            pages.push(std::mem::take(&mut page));
        }
        if !page.is_empty() {
            page.push(' ');
        }
        for ch in word.chars() {
            if page.width() + ch.width().unwrap_or(0) > width && !page.is_empty() {
                pages.push(std::mem::take(&mut page));
            }
            // A double-width glyph cannot fit in a one-column terminal slot.
            if ch.width().unwrap_or(0) <= width {
                page.push(ch);
            }
        }
    }
    if !page.is_empty() {
        pages.push(page);
    }
    pages
}
fn rotating_message(state: &UpdateProgress, width: usize, tick: usize) -> String {
    let mut messages = vec![version_text(&state.release)];
    if let Some(name) = state.release["releaseName"].as_str() {
        messages.push(safe(name));
    }
    if let Some(notes) = state.release["notes"].as_str() {
        messages.extend(unescaped(notes).lines().map(|line| {
            safe(line)
                .trim_start_matches(['#', '*', '-', ' '])
                .to_owned()
        }));
    }
    if let Some(target) = state.release["target"].as_str() {
        messages.push(safe(target));
    }
    if let Some(date) = state.release["publishedAt"]
        .as_str()
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
    {
        messages.push(format!(
            "Phát hành {} UTC",
            date.with_timezone(&chrono::Utc).format("%d/%m/%Y %H:%M")
        ));
    }
    if state.stage == UpdateStage::Downloading {
        messages.push(safe(&state.detail));
    }
    let messages: Vec<_> = messages
        .iter()
        .flat_map(|message| message_pages(message, width))
        .collect();
    messages
        .get((tick / 24) % messages.len().max(1))
        .cloned()
        .unwrap_or_default()
}
fn download_bar(downloaded: u64, total: Option<u64>, width: usize, tick: usize) -> String {
    let filled = total
        .filter(|total| *total > 0)
        .map(|total| u128::from(downloaded.min(total)) * width as u128 * 8 / u128::from(total));
    (0..width)
        .map(|index| match filled {
            Some(filled) => match filled.saturating_sub(index as u128 * 8).min(8) {
                0 => '░',
                n => ['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'][n as usize - 1],
            },
            None if (index + width - tick % width) % width < 3.min(width) => '█',
            None => '░',
        })
        .collect()
}
fn progress_lines(
    state: &UpdateProgress,
    cols: usize,
    tick: usize,
    elapsed: Duration,
    theme: Theme,
) -> [String; 3] {
    let width = cols.saturating_sub(4).clamp(1, 78);
    let spinner = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'][tick % 10];
    let symbol = match state.stage {
        UpdateStage::Ready | UpdateStage::Current => '✓',
        UpdateStage::Failed => '!',
        _ => spinner,
    };
    let title = if width >= 60 {
        state.stage.title()
    } else {
        state.stage.compact_title()
    };
    let prefix = format!("{symbol} {title} · ");
    let status = if prefix.width() + 8 <= width {
        format!(
            "{prefix}{}",
            rotating_message(state, width - prefix.width(), tick)
        )
    } else {
        format!("{symbol} {title}")
    };
    let mut lines = [status, String::new(), String::new()];
    if state.stage == UpdateStage::Downloading {
        let total = state.total.filter(|total| *total > 0);
        let percent = total.map(|n| u128::from(state.downloaded.min(n)) * 100 / u128::from(n));
        let bar_width = width.saturating_sub(8).max(1);
        let bar = download_bar(state.downloaded, total, bar_width, tick);
        lines[1] = format!(
            "[{bar}] {}",
            percent.map_or_else(|| " …".into(), |p| format!("{p:3}%"))
        );
        let seconds = state.transfer_started.elapsed().as_secs_f64();
        let rate =
            (seconds >= 0.25 && state.downloaded > 0).then(|| state.downloaded as f64 / seconds);
        let size = |n| {
            if width < 55 {
                bytes(n).replace(' ', "")
            } else {
                bytes(n)
            }
        };
        let amount = format!(
            "{} / {}",
            size(state.downloaded),
            total.map_or_else(|| "?".into(), size)
        );
        let speed = rate.map_or_else(
            || "—/s".into(),
            |rate| format!("{}/s", size(rate.round() as u64)),
        );
        let eta = total
            .zip(rate)
            .map(|(n, r)| (n.saturating_sub(state.downloaded) as f64 / r).ceil() as u64);
        let remaining = eta.map_or_else(
            || "—".into(),
            |seconds| {
                if width < 55 {
                    format!("{seconds}s")
                } else {
                    duration(seconds)
                }
            },
        );
        let metrics = format!("{amount} · {speed} · còn {remaining}");
        // Tiny terminals alternate metrics instead of wrapping into extra rows.
        lines[2] = if metrics.width() > width {
            match (tick / 24) % 3 {
                0 => amount,
                1 => format!("{speed} · còn {remaining}"),
                _ => format!("Đã qua {}", duration(elapsed.as_secs())),
            }
        } else {
            metrics
        };
    } else {
        lines[1] = safe(&state.detail);
        lines[2] = format!("Đã qua {}", duration(elapsed.as_secs()));
    }
    let pad = " ".repeat(cols.saturating_sub(width) / 2);
    let status = match state.stage {
        UpdateStage::Ready | UpdateStage::Current => Style::Success,
        UpdateStage::Failed => Style::Error,
        _ => Style::Accent,
    };
    std::array::from_fn(|index| {
        format!(
            "{pad}{}",
            theme.style(
                &truncate(&safe(&lines[index]), width),
                if index < 2 { status } else { Style::Quiet }
            )
        )
    })
}
struct UpdateOutputGuard;
impl Drop for UpdateOutputGuard {
    fn drop(&mut self) {
        // End synchronized output on write errors or task cancellation too.
        // The inline display leaves the cursor below its block; hiding it would
        // leave it hidden if a direct update is interrupted by SIGINT.
        let _ = execute!(io::stderr(), EndSynchronizedUpdate);
    }
}
/// One initial header, then replace only the three owned rows on stderr.
/// No new lines accumulate and no complete-screen redraw runs on each tick.
pub async fn render_update_progress(
    mut state: watch::Receiver<UpdateProgress>,
    rendered: watch::Sender<u64>,
) -> io::Result<()> {
    let _output = UpdateOutputGuard;
    let theme = Theme::detect(io::stderr().is_terminal());
    let started = Instant::now();
    let mut ticker = tokio::time::interval(Duration::from_millis(100));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_revision = None;
    let mut previous_size = None;
    let mut anchor = 0;
    loop {
        let finished = tokio::select! {
            _ = ticker.tick() => false,
            changed = state.changed() => {
                if changed.is_ok() && Some(state.borrow().revision) == last_revision {
                    continue;
                }
                changed.is_err()
            },
        };
        let snapshot = state.borrow_and_update().clone();
        let size @ (cols, rows) = dimensions();
        let tick = started.elapsed().as_millis() as usize / 100;
        let lines = progress_lines(&snapshot, cols, tick, started.elapsed(), theme);
        let mut out = io::stderr().lock();
        execute!(out, BeginSynchronizedUpdate)?;
        if previous_size != Some(size) {
            let top =
                Viewport::new(size, theme).header(&current_screen(), rows.saturating_sub(4), 78);
            anchor = top.len();
            execute!(out, MoveTo(0, 0), Clear(ClearType::All))?;
            write!(out, "{}\r\n", top.join("\r\n"))?;
            previous_size = Some(size);
        }
        for (index, line) in lines.iter().enumerate() {
            execute!(
                out,
                MoveTo(0, (anchor + index) as u16),
                Clear(ClearType::CurrentLine)
            )?;
            write!(out, "{line}")?;
        }
        execute!(out, MoveTo(0, (anchor + 3) as u16), EndSynchronizedUpdate)?;
        out.flush()?;
        last_revision = Some(snapshot.revision);
        rendered.send_replace(snapshot.revision);
        if finished {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filled_blocks_measure_bytes_even_before_one_whole_block_has_downloaded() {
        assert_eq!(download_bar(0, Some(16), 8, 0), "░░░░░░░░");
        assert_eq!(download_bar(1, Some(16), 8, 0), "▌░░░░░░░");
        assert_eq!(download_bar(3, Some(16), 8, 0), "█▌░░░░░░");
        assert_eq!(download_bar(16, Some(16), 8, 0), "████████");
        assert_eq!(download_bar(u64::MAX, Some(16), 8, 0), "████████");
        assert_eq!(download_bar(u64::MAX, Some(u64::MAX), 8, 0), "████████");
        assert_eq!(download_bar(50, None, 8, 0), download_bar(0, None, 8, 0));
        assert_ne!(download_bar(0, None, 8, 0), download_bar(0, None, 8, 1));
        assert_eq!(download_bar(0, Some(0), 8, 0), download_bar(0, None, 8, 0));
    }

    #[test]
    fn narrow_status_rotates_all_note_pages_instead_of_truncating_the_same_prefix() {
        let state = UpdateProgress {
            stage: UpdateStage::Downloading,
            release: serde_json::json!({
                "latestVersion": "v9999.1.0",
                "releaseName": "Bản mới",
                "notes": "# Ghi chú\n- Cải thiện giao diện updater và thông tin tải xuống\n- 日本語 hỗ trợ terminal hẹp\n\u{1b}]0;unsafe\nsecret\u{7}Ghi chú cuối",
            }),
            ..UpdateProgress::default()
        };
        let statuses: Vec<_> = (0..24)
            .map(|page| {
                progress_lines(&state, 40, page * 24, Duration::ZERO, Theme::plain())[0].clone()
            })
            .collect();
        let text = statuses.join("\n");
        let messages = statuses
            .iter()
            .filter_map(|line| line.split_once(" · ").map(|(_, message)| message))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains("→ v9999.1.0"));
        assert!(messages.contains("thông tin tải xuống"));
        assert!(text.contains("日本語"));
        assert!(text.contains("Ghi chú cuối"));
        assert!(!text.contains("unsafe") && !text.contains("secret"));
        assert!(statuses.iter().all(|line| line.width() < 40));
        assert!(
            message_pages("https://example.invalid/a/long/path", 8)
                .iter()
                .all(|page| page.width() <= 8)
        );
    }

    #[test]
    fn release_dates_are_converted_to_utc_before_being_labeled_utc() {
        let state = UpdateProgress {
            release: serde_json::json!({"publishedAt":"2026-11-30T17:00:00+07:00"}),
            ..UpdateProgress::default()
        };
        assert_eq!(
            rotating_message(&state, 78, 24),
            "Phát hành 30/11/2026 10:00 UTC"
        );
    }

    #[test]
    fn compact_progress_is_three_rows_and_rotates_metadata_without_changing_real_percent() {
        let mut state = UpdateProgress {
            release: serde_json::json!({"latestVersion":"v9999.1.0","releaseName":"Bản mới","notes":"Nội dung cập nhật"}),
            ..UpdateProgress::default()
        };
        state.transfer(Some(1000), "HTTPS");
        state.downloaded = 500;
        state.transfer_started = Instant::now() - Duration::from_secs(2);
        for tick in [0, 24, 48] {
            let lines = progress_lines(&state, 80, tick, Duration::from_secs(3), Theme::plain());
            assert_eq!(lines.len(), 3);
            assert!(lines[1].contains("50%"));
            assert!(lines[1].contains('█') && lines[1].contains('░'));
            assert!(lines[2].contains("/s · còn"));
        }
        assert!(
            progress_lines(&state, 80, 24, Duration::ZERO, Theme::plain())[0].contains("Bản mới")
        );
        assert!(
            progress_lines(&state, 80, 48, Duration::ZERO, Theme::plain())[0]
                .contains("Nội dung cập nhật")
        );
        state.total = None;
        let lines = progress_lines(&state, 80, 0, Duration::ZERO, Theme::plain());
        assert!(lines[2].contains(" / ?"));
        assert!(!lines.join("").contains('%'));
        state.stage(UpdateStage::Verifying, "SHA-256");
        assert!(
            !progress_lines(&state, 80, 0, Duration::ZERO, Theme::plain())
                .join("")
                .contains('%')
        );
    }
    #[test]
    fn every_stage_is_at_most_three_rows_and_sanitizes_remote_text_at_any_width() {
        let mut state = UpdateProgress {
            release: serde_json::json!({"latestVersion":"v9999.1.0","notes":"\u{1b}]0;unsafe\u{7}日本語\u{1b}[2J".repeat(80),"releaseName":"Long title ".repeat(50)}),
            detail: "Kiểm tra ".repeat(40),
            ..UpdateProgress::default()
        };
        for stage in [
            UpdateStage::Checking,
            UpdateStage::Checksum,
            UpdateStage::Downloading,
            UpdateStage::Verifying,
            UpdateStage::Extracting,
            UpdateStage::Validating,
            UpdateStage::Installing,
            UpdateStage::Ready,
            UpdateStage::Current,
            UpdateStage::Failed,
        ] {
            state.stage = stage;
            for cols in [8, 20, 40, 80, 160] {
                for tick in [0, 24, 48] {
                    let lines = progress_lines(&state, cols, tick, Duration::ZERO, Theme::plain());
                    assert_eq!(lines.len(), 3);
                    assert!(lines.iter().all(|line| line.width() <= cols));
                    assert!(!lines.join("").contains('\x1b'));
                }
            }
        }
        assert_eq!(safe("A\x1b[2JB\x1b]0;secret\x07C"), "ABC");
    }
}
