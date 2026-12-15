use eframe::egui::*;
use nekostream::update::desktop::{DesktopRelease, install, latest};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Updater {
    pending: Option<Receiver<Result<Option<DesktopRelease>, String>>>,
    release: Option<DesktopRelease>,
    pub installing: bool,
    confirm: bool,
    message: String,
    next: Option<Instant>,
    dismissed: Option<String>,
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
        self.next = Some(Instant::now() + Duration::from_secs(6 * 3600));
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
    pub fn poll(&mut self, ctx: &Context, auto: bool) {
        if auto && !cfg!(feature = "demo") && self.pending.is_none() {
            if let Some(next) = self.next
                && next > Instant::now()
            {
                ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
            } else {
                self.start(ctx, None);
            }
        }
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Không kết nối được bộ cập nhật.".into()),
        };
        self.pending = None;
        self.installing = false;
        match result {
            Ok(None) => ctx.send_viewport_cmd(ViewportCommand::Close),
            Ok(Some(r)) if r.newer_than(env!("CARGO_PKG_VERSION")) => {
                self.message = format!("Đã có {}", r.tag);
                self.release = Some(r);
            }
            Ok(Some(_)) => {
                self.release = None;
                self.message = "Desktop đang ở phiên bản mới nhất.".into();
            }
            Err(e) => {
                self.next = Some(Instant::now() + Duration::from_secs(1800));
                self.message = e;
            }
        }
        ctx.request_repaint();
    }
    pub fn notification(&mut self, ctx: &Context) -> bool {
        let Some(release) = self.release.as_ref() else {
            return false;
        };
        if self.dismissed.as_ref() == Some(&release.tag) || self.installing {
            return false;
        }
        let mut review = false;
        let mut dismiss = false;
        Area::new(Id::unique("desktop-update-notice"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-24., -24.))
            .movable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(crate::theme::PANEL)
                    .corner_radius(16)
                    .inner_margin(16.)
                    .stroke(Stroke::new(1., crate::theme::ROSE))
                    .show(ui, |ui| {
                        ui.set_width(304.);
                        ui.colored_label(
                            crate::theme::ROSE,
                            RichText::new("Có bản cập nhật mới").strong().size(17.),
                        );
                        ui.label(format!(
                            "NekoStream Desktop {}",
                            release.tag.trim_start_matches("desktop-v")
                        ));
                        ui.add_space(6.);
                        ui.horizontal(|ui| {
                            review = ui
                                .add_sized([148., 34.], Button::new("Xem cập nhật"))
                                .clicked();
                            dismiss = ui.add_sized([110., 34.], Button::new("Để sau")).clicked();
                        });
                    });
            });
        if review || dismiss {
            self.dismissed = Some(release.tag.clone());
        }
        review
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
