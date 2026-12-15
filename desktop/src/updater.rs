use eframe::egui::*;
use nekostream::update::desktop::{DesktopRelease, install, latest};
use std::sync::mpsc::{Receiver, channel};

#[derive(Default)]
pub struct Updater {
    pending: Option<Receiver<Result<Option<DesktopRelease>, String>>>,
    release: Option<DesktopRelease>,
    pub installing: bool,
    confirm: bool,
    message: String,
}
impl Updater {
    pub fn available(&self) -> bool {
        self.release.is_some()
    }
    pub fn start(&mut self, ctx: &Context, requested: Option<DesktopRelease>) {
        if self.pending.is_some() || cfg!(feature = "demo") {
            return;
        }
        self.confirm = false;
        self.installing = requested.is_some();
        self.message = if self.installing {
            "Đang tải và xác minh gói Desktop cùng player CEF…"
        } else {
            "Đang kiểm tra GitHub… "
        }
        .into();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| "Không khởi tạo được bộ cập nhật.".to_string())
                .and_then(|rt| {
                    rt.block_on(async {
                        if let Some(r) = requested {
                            install(&r, env!("CARGO_PKG_VERSION")).await?;
                            Ok(None)
                        } else {
                            latest().await.map(Some)
                        }
                    })
                });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Không kết nối được bộ cập nhật.".into()),
        };
        self.pending = None;
        self.installing = false;
        self.release = None;
        match result {
            Ok(None) => ctx.send_viewport_cmd(ViewportCommand::Close),
            Ok(Some(r)) if r.newer_than(env!("CARGO_PKG_VERSION")) => {
                self.message = format!("Đã có {}", r.tag);
                self.release = Some(r);
            }
            Ok(Some(_)) => self.message = "Desktop đang ở phiên bản mới nhất.".into(),
            Err(e) => self.message = e,
        }
    }
    pub fn ui(&mut self, ui: &mut Ui) {
        let row = crate::views::settings::setting_row(
            ui,
            concat!("Desktop ", env!("CARGO_PKG_VERSION")),
            "Gói Desktop và player CEF từ GitHub.",
            156.,
        );
        if crate::theme::action_button(
            ui,
            crate::views::settings::control(row),
            "Tìm bản mới",
            false,
            self.pending.is_none() && !cfg!(feature = "demo"),
        ) {
            self.start(ui.ctx(), None);
        }
        if !self.message.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if self.pending.is_some() {
                    ui.spinner();
                }
                ui.label(&self.message);
            });
        }
        if self.pending.is_none()
            && let Some(r) = self.release.clone()
        {
            if self.confirm {
                ui.label("Tải, xác minh SHA-256 và khởi động lại Desktop? Bản cũ sẽ được giữ trong thư mục .desktop-backup- bên cạnh ứng dụng.");
                ui.horizontal(|ui| {
                    if ui.button("Hủy").clicked() {
                        self.confirm = false;
                    }
                    if ui.button("Cài và khởi động lại").clicked() {
                        self.start(ui.ctx(), Some(r));
                    }
                });
            } else if ui.button("Cập nhật Desktop").clicked() {
                self.confirm = true;
            }
        }
    }
}
