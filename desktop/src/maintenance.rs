use eframe::egui::{Context, Ui};
use nekostream::{
    cleanup,
    storage::{Storage, now_ms},
};
use std::{
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

const DAY: u64 = 86_400_000;
const REPORT: &str = "desktop-maintenance.json";

#[derive(Default)]
pub struct Maintenance {
    pending: Option<Receiver<(String, Duration)>>,
    next: Option<Instant>,
    status: String,
}

fn remaining(last: u64, now: u64) -> Duration {
    if last == 0 || last > now {
        return Duration::ZERO;
    }
    Duration::from_millis(DAY.saturating_sub(now - last))
}

fn run(store: &Storage) -> (String, Duration) {
    let last = store.read_json(REPORT).unwrap_or_default();
    let wait = remaining(last["time"].as_u64().unwrap_or_default(), now_ms());
    if !wait.is_zero() {
        return (last["status"].as_str().unwrap_or_default().to_owned(), wait);
    }
    let (report, backups) =
        cleanup::desktop::maintain(store.data_dir(), crate::player_dir().as_deref());
    if report.blocked || report.failures > 0 {
        return (
            "Chưa dọn xong. Sẽ thử lại sau 30 phút khi trình phát rảnh.".into(),
            Duration::from_secs(1800),
        );
    }
    let status = format!(
        "Lần dọn gần nhất · {:.1} MB dữ liệu tạm · {} bản sao lưu cũ",
        report.bytes_removed as f64 / 1e6,
        backups
    );
    let _ = store.write_json(
        REPORT,
        &serde_json::json!({"time":now_ms(),"status":status}),
    );
    (status, Duration::from_millis(DAY))
}
impl Maintenance {
    pub fn tick(&mut self, ctx: &Context, store: &Storage, enabled: bool, idle: bool) {
        if cfg!(feature = "demo") {
            return;
        }
        if let Some(rx) = &self.pending {
            let (message, delay) = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Disconnected) => (
                    "Không thể kiểm tra bộ nhớ.".to_owned(),
                    Duration::from_secs(1800),
                ),
                Err(mpsc::TryRecvError::Empty) => return,
            };
            self.status = message;
            self.next = Some(Instant::now() + delay);
            self.pending = None;
        }
        if !enabled || !idle {
            return;
        }
        if let Some(next) = self.next
            && next > Instant::now()
        {
            ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        let store = store.clone();
        std::thread::spawn(move || {
            let _ = tx.send(run(&store));
            ctx.request_repaint();
        });
    }
    pub fn ui(&self, ui: &mut Ui) {
        if self.pending.is_some() {
            ui.label("Đang kiểm tra dữ liệu tạm…");
        } else if !self.status.is_empty() {
            ui.label(&self.status);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_schedule_survives_restart_and_clock_changes() {
        assert!(remaining(0, 1).is_zero());
        assert!(remaining(100, 99).is_zero());
        assert_eq!(remaining(100, 200), Duration::from_millis(DAY - 100));
        assert!(remaining(100, DAY + 100).is_zero());
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::new(dir.path().into());
        store
            .write_json(
                REPORT,
                &serde_json::json!({"time":now_ms(),"status":"cached"}),
            )
            .unwrap();
        assert_eq!(run(&store).0, "cached");
    }
}
