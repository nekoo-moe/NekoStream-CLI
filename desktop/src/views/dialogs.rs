use super::{
    browse::{bone, loading},
    *,
};
use crate::{
    discovery::{DetailMode, layout},
    protocol::Action,
};

impl App {
    pub(crate) fn overlay_ui(&mut self, ui: &mut Ui, screen: Rect) {
        let (label, icon, width): (&str, &str, f32) = if self.exit_confirm {
            ("Thoát NekoStream?", "\u{e3d0}", 402.)
        } else if self.settings_open {
            ("Cài đặt", "\u{e270}", 564.)
        } else if self.account_open {
            ("Tài khoản", "\u{e4c2}", 478.)
        } else {
            (source_name(&self.m.provider), "\u{e3d0}", 0.)
        };
        let drawer = self.m.title.is_some()
            && !self.account_open
            && !self.exit_confirm
            && !self.settings_open;
        let id = Id::unique(("overlay", label));
        let now = ui.input(|i| i.time);
        let (prev, start) = self.overlay_time.get_or_insert((id, now));
        if *prev != id {
            *prev = id;
            *start = now;
        }
        let duration = motion_ms(if drawer { 260 } else { 210 }, self.reduced) as f32 / 1000.;
        let t = if duration == 0. {
            1.
        } else {
            ease_out((((now - *start) as f32) / duration).clamp(0., 1.))
        };
        if t < 1. {
            ui.ctx().request_repaint();
        }
        let shade = Color32::from_black_alpha((142. * t) as u8);
        if drawer {
            let width = if layout(screen.width()).detail == DetailMode::Drawer {
                (screen.width() * 0.38).clamp(490., 620.)
            } else {
                screen.width() - 64.
            };
            let rect = Rect::from_min_size(
                screen.right_top() - vec2(width - 76. * (1. - t), 0.),
                vec2(width, screen.height()),
            );
            ui.painter().rect_filled(screen, 0, shade);
            let outside = Rect::from_min_max(screen.min, rect.left_bottom());
            if ui
                .interact(outside, id.with("backdrop"), Sense::click())
                .clicked()
                && !Popup::is_any_open(ui.ctx())
            {
                self.dismiss(ui.ctx());
                return;
            }
            let mut layer = child(ui, rect, "title-panel");
            layer.multiply_opacity(t);
            layer.painter().rect_filled(rect, 0, PANEL);
            layer.spacing_mut().item_spacing = vec2(8., 10.);
            if header(&mut layer, label, icon, self.show_patterns) {
                self.dismiss(ui.ctx());
                return;
            }
            self.title_ui(&mut layer, rect);
            return;
        }
        let area = Modal::default_area(id)
            .default_size(vec2(width, screen.height() - 44.))
            .anchor(Align2::CENTER_CENTER, vec2(0., (1. - t) * 20.))
            .fade_in(!self.reduced);
        let frame = Frame::new()
            .corner_radius(18)
            .fill(PANEL)
            .stroke(Stroke::new(1., Color32::from_white_alpha(18)));
        let response = Modal::new(id)
            .area(area)
            .backdrop_color(shade)
            .frame(frame)
            .show(ui.ctx(), |ui| {
                ui.set_width(width.min(screen.width() - 40.));
                // Area remembers the previous content height. Allow it to grow
                // again on resize or when the profile arrives after opening.
                ui.set_max_height(screen.height() - 44.);
                ui.spacing_mut().item_spacing = vec2(10., 0.);
                let close = header(ui, label, icon, self.show_patterns);
                let margin = Margin {
                    left: 24,
                    right: 24,
                    top: 4,
                    bottom: 24,
                };
                Frame::new().inner_margin(margin).show(ui, |ui| {
                    if self.settings_open {
                        self.settings_ui(ui);
                        return;
                    }
                    ScrollArea::vertical()
                        .max_height((screen.height() - 144.).max(120.))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 10.;
                            if self.exit_confirm {
                                self.exit_ui(ui);
                            } else {
                                self.account_ui(ui);
                            }
                        });
                });
                close
            });
        if response.inner || (!response.any_popup_open && response.backdrop_response.clicked()) {
            self.dismiss(ui.ctx());
        }
    }

    fn exit_ui(&mut self, ui: &mut Ui) {
        ui.label("Trình phát cũng sẽ đóng. Tập đang phát sẽ không được thêm vào lịch sử.");
        ui.add_space(6.);
        let [back, exit] = pair(ui, 0.5);
        if action_button(ui, back, "Quay lại", false, true) {
            self.exit_confirm = false;
        }
        if action_button(ui, exit, "Thoát ứng dụng", true, true) {
            self.cancel();
            self.exit_confirm = false;
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }
    fn account_ui(&mut self, ui: &mut Ui) {
        let auth = self.m.busy(Slot::Auth);

        if self.m.title.is_none() {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            let w = (row.width() - 18.) / 4.;
            let mut selected = None;
            for (i, source) in ProviderClient::SUPPORTED.into_iter().enumerate() {
                let rect = Rect::from_min_size(
                    row.min + vec2((w + 6.) * i as f32, 0.),
                    vec2(w, row.height()),
                );
                let active = self.m.provider == source;
                let r = ui.interact(
                    rect,
                    ui.scope_id().with(source),
                    if auth { Sense::hover() } else { Sense::click() },
                );
                r.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, !auth, active, source_name(source))
                });
                let amount = ui
                    .ctx()
                    .animate_bool_with_easing(r.id.with("active"), active, smooth);
                let p = ui.painter();
                p.rect_filled(
                    rect,
                    9,
                    if r.hovered() { SLOT } else { TOP }
                        .lerp_to_gamma(Color32::from_rgb(103, 54, 85), amount),
                );
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    source_name(source),
                    bold(13.5),
                    TEXT.lerp_to_gamma(ROSE, amount),
                );
                focus(ui, rect, &r);
                if !auth && r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !active {
                    selected = Some(source);
                }
            }
            if let Some(source) = selected {
                self.change_provider(source.into());
            }
        }
        let busy = self.m.busy(Slot::Bootstrap) || self.m.busy(Slot::Profile);
        let signed_in = self.m.account.is_some();
        let expired = self.m.profile_expired;
        let (user, _) = ui.allocate_exact_size(vec2(ui.available_width(), 86.), Sense::hover());
        self.avatar(ui.painter(), user.left_center() + vec2(34., 0.), 32.);
        let name = self.m.account.as_deref().unwrap_or(if expired {
            "Phiên đã hết hạn"
        } else if busy {
            "Đang tải…"
        } else {
            "Chưa đăng nhập"
        });
        let status = if busy {
            "Đang cập nhật"
        } else if expired {
            "Cần đăng nhập lại"
        } else if self.m.errors.contains_key(&Slot::Profile) && signed_in {
            "Dữ liệu đã lưu"
        } else if self.m.profile.is_some() {
            "Đã xác minh"
        } else if signed_in {
            "Đã lưu trên máy"
        } else {
            "Khách"
        };
        let offset = user.left_center() + vec2(84., -27.);
        short_text(
            ui.painter(),
            offset,
            user.width() - 88.,
            name,
            bold(22.),
            TEXT,
            1,
        );
        ui.painter().text(
            offset + vec2(0., 39.),
            Align2::LEFT_CENTER,
            format!("{}   ·   {status}", source_name(&self.m.provider)),
            bold(14.),
            ROSE,
        );
        if busy && self.m.profile.is_none() {
            for ratio in [0.95, 0.75, 0.84] {
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width() * ratio, 14.), Sense::hover());
                bone(ui, r, self.reduced);
            }
        } else if let Some(profile) = &self.m.profile
            && !profile.rows.is_empty()
        {
            Frame::new()
                .inner_margin(14)
                .fill(TOP)
                .corner_radius(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    Grid::new("profile-fields")
                        .num_columns(2)
                        .spacing(vec2(20., 10.))
                        .max_col_width(ui.available_width() - 148.)
                        .show(ui, |ui| {
                            for (label, value) in &profile.rows {
                                ui.add_sized(
                                    [120., 20.],
                                    Label::new(RichText::new(label).size(14.).color(MUTED))
                                        .halign(Align::Min),
                                );
                                ui.label(RichText::new(value).font(bold(14.)));
                                ui.end_row();
                            }
                        });
                });
        }
        for slot in [Slot::Bootstrap, Slot::Profile, Slot::Auth] {
            if let Some(e) = self.m.errors.get(&slot) {
                ui.colored_label(ROSE, e);
            }
        }
        if cfg!(feature = "demo") {
            ui.colored_label(MUTED, "Bản mẫu ngoại tuyến không kết nối tài khoản thật.");
        } else if auth {
            loading(
                ui,
                if signed_in {
                    "Đang đăng xuất…"
                } else if expired {
                    "Đang cập nhật phiên đăng nhập…"
                } else {
                    "Hoàn tất đăng nhập trong trình duyệt…"
                },
            );
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::hover());
            if action_button(ui, r, "Hủy", false, true) {
                self.dismiss(ui.ctx());
            }
        } else if self.logout_confirm && (signed_in || expired) {
            let (verb, confirm_text) = if expired {
                ("Xóa phiên đã hết hạn của", "Xác nhận xóa phiên")
            } else {
                ("Đăng xuất khỏi", "Xác nhận đăng xuất")
            };
            ui.label(format!(
                "{verb} {} trên cả desktop và CLI trên máy này?",
                source_name(&self.m.provider)
            ));
            let [back, confirm] = pair(ui, 0.38);
            if action_button(ui, back, "Quay lại", false, true) {
                self.logout_confirm = false;
            }
            if action_button(ui, confirm, confirm_text, true, true) {
                self.logout_confirm = false;
                self.send(Action::Logout);
            }
        } else if expired {
            let (login, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
            if action_button(ui, login, "Đăng nhập lại bằng trình duyệt", true, !busy) {
                self.send(Action::Login);
            }
            let [retry, clear] = pair(ui, 0.5);
            if action_button(ui, retry, "Thử lại", false, !busy) {
                self.send(Action::Profile);
            }
            if action_button(ui, clear, "Xóa phiên đã lưu", false, !busy) {
                self.logout_confirm = true;
            }
        } else {
            ui.colored_label(
                MUTED,
                "Desktop và CLI dùng chung phiên đăng nhập của từng nguồn trên máy này.",
            );
            let [refresh, action] = pair(ui, if signed_in { 0.5 } else { 0.31 });
            if action_button(ui, refresh, "Làm mới", signed_in, !busy) {
                self.send(if signed_in {
                    Action::Profile
                } else {
                    Action::Bootstrap
                });
            }
            if signed_in {
                if action_button(ui, action, "Đăng xuất", false, !busy) {
                    self.logout_confirm = true;
                }
            } else if action_button(ui, action, "Đăng nhập bằng trình duyệt", true, !busy)
            {
                self.send(Action::Login);
            }
        }
        if !cfg!(feature = "demo")
            && !auth
            && !signed_in
            && !self.logout_confirm
            && matches!(self.m.provider.as_str(), "animehay" | "animetvn")
        {
            self.login_form(ui, busy);
        }
    }
}

fn pair(ui: &mut Ui, ratio: f32) -> [Rect; 2] {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
    let x = row.left() + (row.width() - 10.) * ratio;
    [
        Rect::from_min_max(row.min, pos2(x, row.bottom())),
        Rect::from_min_max(pos2(x + 10., row.top()), row.max),
    ]
}

fn header(ui: &mut Ui, label: &str, icon: &str, patterns: bool) -> bool {
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.), Sense::hover());
    let p = ui.painter();
    if patterns {
        facets(p, head.shrink2(vec2(12., 1.)), 0.85);
    }
    glyph(p, head.left_center() + vec2(36., 0.), icon, 25., ROSE);
    p.text(
        head.left_center() + vec2(58., 0.),
        Align2::LEFT_CENTER,
        label,
        bold(23.),
        TEXT,
    );
    circle(ui, head.right_center() - vec2(40., 0.), "\u{e4f6}", "Đóng")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Profile;
    use nekostream::storage::Storage;

    fn modal_rect(ctx: &Context, app: &mut App, label: &str, size: Vec2, start: f64) -> Rect {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for i in 0..5 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    time: Some(start + i as f64 * 0.1),
                    ..Default::default()
                },
                |ui| app.overlay_ui(ui, screen),
            );
            output.textures_delta.clear();
        }
        let rect = ctx
            .memory(|mem| mem.area_rect(Id::unique(("overlay", label))))
            .unwrap();
        assert!(screen.contains_rect(rect), "{rect:?} outside {screen:?}");
        assert!(
            rect.center().distance(screen.center()) < 2.,
            "{rect:?} in {screen:?}"
        );
        rect
    }

    #[test]
    fn shade_closes_idle_title_and_never_requests_exit_during_playback() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut app = App::init(&ctx, Storage::new(temp.path().into()));
        app.reduced = true;
        for width in [800., 1440.] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 780.));
            app.m.title = Some(crate::protocol::Detail {
                description: "Nội dung phim hiển thị ngay".into(),
                ..Default::default()
            });
            let click = |app: &mut App, pos| {
                for pressed in [None, Some(true), Some(false)] {
                    let mut events = vec![Event::PointerMoved(pos)];
                    if let Some(pressed) = pressed {
                        events.push(Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(screen),
                            events,
                            ..Default::default()
                        },
                        |ui| app.overlay_ui(ui, screen),
                    );
                    if pressed.is_none() {
                        assert!(output.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text()=="Nội dung phim hiển thị ngay")));
                    }
                    output.textures_delta.clear();
                }
            };
            click(&mut app, pos2(width - 120., 50.));
            assert!(app.m.title.is_some());
            app.m.request(Action::Play(0, None));
            click(&mut app, pos2(22., 300.));
            assert!(!app.exit_confirm && app.m.title.is_some() && app.m.busy(Slot::Player));
            app.exit_confirm = false;
            app.m.forget(Slot::Player);
            click(&mut app, pos2(22., 300.));
            assert!(app.m.title.is_none());
        }
    }

    #[test]
    fn settings_grow_after_resizing_a_small_window() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut app = App::init(&ctx, Storage::new(temp.path().into()));
        app.settings_open = true;
        let small = modal_rect(&ctx, &mut app, "Cài đặt", vec2(800., 600.), 0.);
        let large = modal_rect(&ctx, &mut app, "Cài đặt", vec2(1440., 900.), 1.);
        assert!(
            large.height() > small.height() + 75.,
            "{small:?} -> {large:?}"
        );
    }

    #[test]
    fn profile_can_expand_after_loading_without_widening_the_dialog() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut app = App::init(&ctx, Storage::new(temp.path().into()));
        app.account_open = true;
        let size = vec2(800., 600.);
        let guest = modal_rect(&ctx, &mut app, "Tài khoản", size, 0.);
        app.m.account = Some("Mai".repeat(26));
        app.m.profile = Some(Profile {
            rows: vec![("Tên đăng nhập".into(), "a".repeat(80)); 6],
            ..Default::default()
        });
        let profile = modal_rect(&ctx, &mut app, "Tài khoản", size, 1.);
        assert!(profile.height() > guest.height());
        assert!(
            (profile.width() - guest.width()).abs() <= 1.,
            "{guest:?} -> {profile:?}"
        );
    }
}
