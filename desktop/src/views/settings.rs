use super::*;
use nekostream::{domains, storage::default_settings};
use serde_json::{Value, json};

const PAGES: [(&str, &str, Tab); 6] = [
    ("explore", "Khám phá", Tab::Explore),
    ("latest", "Danh mục", Tab::Latest),
    ("trending", "Thịnh hành", Tab::Trending),
    ("discover", "Duyệt phim", Tab::Discover),
    ("library", "Thư viện", Tab::Library),
    ("history", "Lịch sử", Tab::History),
];
const QUALITY: [(&str, &str); 4] = [
    ("1080p", "1080p"),
    ("720p", "720p"),
    ("480p", "480p"),
    ("auto", "Tự động"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Section {
    #[default]
    General,
    Providers,
    System,
    Advanced,
}

#[derive(Default)]
pub(crate) struct Preferences {
    section: Section,
    confirm_reset: bool,
    quality: Option<String>,
    temporary: String,
    // Only dirty fields have a draft. A CLI change to any other provider can
    // then be reflected as soon as the next settings patch returns.
    domains: [Option<String>; ProviderClient::SUPPORTED.len()],
}

fn restart_needed(before: &Value, after: &Value, provider: &str) -> bool {
    before["providerDomains"][provider] != after["providerDomains"][provider]
        || before["discordRpcEnabled"] != after["discordRpcEnabled"]
}

fn domain_override(raw: &str) -> Result<Option<String>, String> {
    if raw.trim().is_empty() {
        Ok(None)
    } else {
        domains::normalize(raw).map(Some)
    }
}

pub(crate) fn startup_provider(settings: &Value) -> &'static str {
    ProviderClient::SUPPORTED
        .into_iter()
        .find(|id| settings["defaultProvider"] == *id)
        .unwrap_or(ProviderClient::SUPPORTED[0])
}
pub(crate) fn startup_tab(settings: &Value) -> Tab {
    PAGES
        .into_iter()
        .find(|(id, _, _)| settings["desktopStartPage"] == *id)
        .unwrap_or(PAGES[0])
        .2
}
fn startup_quality(settings: &Value) -> &'static str {
    QUALITY
        .iter()
        .find(|(id, _)| settings["defaultQuality"] == *id)
        .unwrap_or(&QUALITY[0])
        .0
}

impl App {
    pub(super) fn refresh_preferences(&mut self, ctx: &Context) {
        self.prefs = Preferences::default();
        self.tools.dismiss_confirmation();
        self.saved = None;
        if !cfg!(feature = "demo") && !self.m.busy(Slot::Tool) {
            self.apply_preferences(ctx, self.store.settings());
        }
    }

    fn apply_preferences(&mut self, ctx: &Context, settings: Value) {
        let restart = restart_needed(&self.settings, &settings, &self.m.provider);
        self.settings = settings;
        self.reduced = self.settings["desktopReducedMotion"] == true;
        self.show_patterns = self.settings["desktopPatterns"] != false;
        set_motion(ctx, self.reduced);
        if restart && !cfg!(feature = "demo") {
            self.restart_provider();
        }
        ctx.request_repaint();
    }

    fn commit_preferences(&mut self, ctx: &Context, result: Result<Value, String>) -> bool {
        match result {
            Ok(updated) => {
                self.apply_preferences(ctx, updated);
                self.saved = Some("Đã lưu");
                true
            }
            Err(_) => {
                self.saved = Some("Không lưu được. Kiểm tra quyền ghi dữ liệu.");
                false
            }
        }
    }

    fn save_preference(&mut self, ctx: &Context, key: &str, value: Value) {
        let updated = if cfg!(feature = "demo") {
            let mut settings = self.settings.clone();
            settings[key] = value;
            Ok(settings)
        } else {
            self.store.save_settings(&json!({(key):value}))
        };
        self.commit_preferences(ctx, updated);
    }

    fn save_domain(&mut self, ctx: &Context, index: usize, origin: Option<&str>) {
        let provider = ProviderClient::SUPPORTED[index];
        let updated = if cfg!(feature = "demo") {
            let mut settings = self.settings.clone();
            if let Some(value) = origin {
                settings["providerDomains"][provider] = json!(value);
            } else if let Some(map) = settings["providerDomains"].as_object_mut() {
                map.remove(provider);
            }
            Ok(settings)
        } else {
            self.store.save_provider_domain(provider, origin)
        };
        if self.commit_preferences(ctx, updated) {
            self.prefs.domains[index] = None;
        }
    }

    fn reset_preferences(&mut self, ctx: &Context) {
        let settings = default_settings();
        let updated = if cfg!(feature = "demo") {
            Ok(settings)
        } else {
            self.store
                .write_json("settings.json", &settings)
                .map(|()| settings)
        };
        self.prefs.confirm_reset = false;
        if self.commit_preferences(ctx, updated) {
            self.prefs = Preferences::default();
            self.saved = Some("Đã khôi phục mặc định");
        }
    }

    pub(super) fn settings_ui(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 6.;
        if self.updater.installing {
            ui.spinner();
            ui.label("Đang tải và xác minh Desktop. Ứng dụng sẽ tự mở lại sau khi cài xong.");
            return;
        }
        if self.prefs.confirm_reset {
            section(ui, "Khôi phục cài đặt mặc định?");
            ui.label("Cài đặt chung với CLI, tên miền của cả bốn nguồn và giao diện desktop sẽ trở về mặc định. Tài khoản và lịch sử xem được giữ nguyên.");
            ui.add_space(8.);
            let [back, reset] = ui.columns(2, |columns| {
                [
                    wide_button(&mut columns[0], "Hủy", false),
                    wide_button(&mut columns[1], "Khôi phục", true),
                ]
            });
            if back {
                self.prefs.confirm_reset = false;
            }
            if reset {
                self.reset_preferences(ui.ctx());
            }
            return;
        }
        ui.columns(4, |columns| {
            for (col, (page, label)) in columns.iter_mut().zip([
                (Section::General, "Chung"),
                (Section::Providers, "Nguồn phim"),
                (Section::System, "Hệ thống"),
                (Section::Advanced, "Nâng cao"),
            ]) {
                if wide_button(col, label, self.prefs.section == page) && self.prefs.section != page
                {
                    self.tools.dismiss_confirmation();
                    self.prefs.section = page;
                    self.saved = None;
                }
            }
        });
        // Keep navigation and save feedback visible at the minimum window size.
        ScrollArea::vertical()
            .id_salt(("preferences", self.prefs.section))
            .max_height((ui.ctx().content_rect().height() - 242.).clamp(120., 680.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.);
                if self.m.busy(Slot::Tool) && self.prefs.section == Section::General {
                    ui.disable();
                }
                match self.prefs.section {
                    Section::General => self.general_settings(ui),
                    Section::Providers => self.provider_settings(ui),
                    Section::System => self.system_settings(ui),
                    Section::Advanced => self.advanced_ui(ui),
                }
                ui.add_space(6.);
            });
        let busy = self.m.busy(Slot::Tool);
        let note = if busy {
            "Đang chạy công cụ hệ thống…"
        } else if cfg!(feature = "demo") {
            "Chỉ áp dụng trong bản mẫu"
        } else if let Some(status) = self.saved {
            status
        } else {
            match self.prefs.section {
                Section::General => "Tự động lưu",
                Section::Providers => "Lưu riêng từng nguồn",
                Section::Advanced => "Chỉ áp dụng cho Desktop",
                Section::System => "Dùng chung dữ liệu với CLI",
            }
        };
        let (footer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        ui.painter().text(
            footer.left_center(),
            Align2::LEFT_CENTER,
            note,
            bold(13.),
            if note.starts_with("Không") {
                ROSE
            } else {
                MUTED
            },
        );
        if action_button(ui, control(footer), "Đặt lại cài đặt", false, !busy) {
            self.tools.dismiss_confirmation();
            self.prefs.confirm_reset = true;
        }
    }

    fn general_settings(&mut self, ui: &mut Ui) {
        section(ui, "Khởi động");
        let providers = ProviderClient::SUPPORTED.map(|id| (id, source_name(id)));
        let source = startup_provider(&self.settings);
        if let Some(id) = choice(
            ui,
            "Nguồn mặc định",
            "Dùng chung với CLI khi mở lại ứng dụng.",
            &providers,
            source,
        ) {
            self.save_preference(ui.ctx(), "defaultProvider", json!(id));
        }
        let pages = PAGES.map(|(id, name, tab)| {
            (
                id,
                if tab == Tab::Trending && source == "animehay" {
                    "Điểm cao"
                } else {
                    name
                },
            )
        });
        if let Some(id) = choice(
            ui,
            "Trang mở đầu",
            "Trang hiển thị khi khởi động desktop.",
            &pages,
            self.settings["desktopStartPage"]
                .as_str()
                .unwrap_or("explore"),
        ) {
            self.save_preference(ui.ctx(), "desktopStartPage", json!(id));
        }
        section(ui, "Giao diện");
        self.toggle(
            ui,
            "desktopReducedMotion",
            "Giảm chuyển động",
            "Tắt hiệu ứng trượt, phóng ảnh và nhịp sáng khi tải.",
            self.reduced,
        );
        self.toggle(
            ui,
            "desktopPatterns",
            "Họa tiết tam giác",
            "Hiện họa tiết trên nền, thẻ phim và nút phát.",
            self.show_patterns,
        );
        section(ui, "Phát phim");
        let current = self.settings["defaultQuality"]
            .as_str()
            .unwrap_or("1080p")
            .to_owned();
        let mut options = QUALITY.to_vec();
        if !QUALITY.iter().any(|s| s.0 == current) {
            options.push(("custom", current.as_str()));
        }
        if let Some(id) = choice(
            ui,
            "Chất lượng ưu tiên",
            "Trình phát nhúng có thể tự chọn độ phân giải.",
            &options,
            if options.len() > QUALITY.len() {
                "custom"
            } else {
                startup_quality(&self.settings)
            },
        ) {
            self.save_preference(ui.ctx(), "defaultQuality", json!(id));
            self.prefs.quality = None;
        }
        ui.horizontal(|ui| {
            ui.label("Tùy chỉnh");
            let draft = self.prefs.quality.get_or_insert(current.clone());
            ui.add(
                TextEdit::singleline(draft)
                    .hint_text("Ví dụ 1440p")
                    .char_limit(64)
                    .desired_width(130.),
            );
            let value = draft.trim().to_owned();
            if ui
                .add_enabled(
                    !value.is_empty() && value != current,
                    Button::new("Lưu chất lượng"),
                )
                .clicked()
            {
                self.save_preference(ui.ctx(), "defaultQuality", json!(value));
            }
        });
        self.toggle(
            ui,
            "autoPlayNext",
            "Tự phát tập tiếp theo",
            "Mở tập kế tiếp khi trình phát đóng. Chọn Dừng để kết thúc.",
            self.settings["autoPlayNext"] == true,
        );
        self.toggle(
            ui,
            "discordRpcEnabled",
            "Hiển thị hoạt động trên Discord",
            "Chia sẻ tên phim, tập và nguồn đang xem với Discord.",
            self.settings["discordRpcEnabled"].as_bool().unwrap_or(true),
        );
        self.toggle(
            ui,
            "debugMode",
            "Chẩn đoán trình phát",
            "Bật thông tin gỡ lỗi CEF cho cả desktop và CLI.",
            self.settings["debugMode"] == true,
        );
    }

    fn provider_settings(&mut self, ui: &mut Ui) {
        self.domains_ui(ui);
        section(ui, "Tên miền cho phiên này");
        ui.label("Ưu tiên hơn cấu hình đã lưu đến khi đóng Desktop. Chỉ nhập tên miền tin cậy vì phiên đăng nhập sẽ được gửi tới nguồn này.");
        if let Some(origin) = self.advanced.origins.get(&self.m.provider) {
            ui.colored_label(ROSE, format!("Đang dùng {origin}"));
            if ui
                .add_enabled(
                    !self.m.busy(Slot::Tool),
                    Button::new("Dùng lại cấu hình đã lưu"),
                )
                .clicked()
            {
                self.override_origin(ui.ctx(), None);
            }
        }
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.prefs.temporary).hint_text("https://…"));
            let url = domain_override(&self.prefs.temporary).ok().flatten();
            if ui
                .add_enabled(
                    url.is_some() && !self.m.busy(Slot::Tool) && !cfg!(feature = "demo"),
                    Button::new("Áp dụng tạm"),
                )
                .clicked()
            {
                self.override_origin(ui.ctx(), url);
                self.prefs.temporary.clear();
            }
        });
        section(ui, "Tên miền tùy chỉnh");
        ui.colored_label(MUTED, "Chỉ dùng địa chỉ HTTPS bạn tin cậy. CLI và desktop sẽ kết nối tài khoản tới địa chỉ này. Để trống rồi nhấn Lưu để tìm tên miền tự động.");
        for (i, provider) in ProviderClient::SUPPORTED.into_iter().enumerate() {
            ui.push_id(provider, |ui| {
                let current = self.settings["providerDomains"][provider]
                    .as_str()
                    .unwrap_or_default();
                let mut draft = self.prefs.domains[i]
                    .as_deref()
                    .unwrap_or(current)
                    .to_owned();
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 50.), Sense::hover());
                ui.painter().rect_filled(row, 10, TOP);
                ui.painter().text(
                    row.left_center() + vec2(12., 0.),
                    Align2::LEFT_CENTER,
                    source_name(provider),
                    bold(14.),
                    TEXT,
                );
                let save =
                    Rect::from_center_size(row.right_center() - vec2(43., 0.), vec2(70., 34.));
                let edit =
                    Rect::from_min_max(row.min + vec2(120., 9.), save.left_bottom() - vec2(8., 1.));
                let input = ui.place(
                    edit,
                    TextEdit::singleline(&mut draft)
                        .id_salt("origin")
                        .desired_width(edit.width())
                        .font(FontId::proportional(14.))
                        .hint_text("Tự động"),
                );
                if input.changed() {
                    self.prefs.domains[i] = (draft != current).then(|| draft.clone());
                    self.saved = None;
                }
                let origin = domain_override(&draft);
                let valid =
                    !self.m.busy(Slot::Tool) && origin.is_ok() && self.prefs.domains[i].is_some();
                let clicked = action_button(ui, save, "Lưu", valid, valid);
                let enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                match origin {
                    Ok(origin) if valid && (clicked || enter) => {
                        self.save_domain(ui.ctx(), i, origin.as_deref());
                    }
                    Err(_) => {
                        ui.colored_label(
                            ROSE,
                            "Tên miền không hợp lệ. Dùng HTTPS và bỏ thông tin đăng nhập.",
                        );
                    }
                    _ => {}
                }
            });
        }
    }

    pub(crate) fn open_update_settings(&mut self, ctx: &Context) {
        self.refresh_preferences(ctx);
        self.settings_open = true;
        self.prefs.section = Section::System;
    }

    fn system_settings(&mut self, ui: &mut Ui) {
        ui.add_enabled_ui(!self.m.busy(Slot::Tool), |ui| {
            self.updater.ui(ui);
            self.toggle(
                ui,
                "desktopAutoCheck",
                "Tự kiểm tra cập nhật",
                "Khi mở và mỗi 6 giờ. Hỏi trước khi cài đặt.",
                self.settings["desktopAutoCheck"] != false,
            );
            self.toggle(
                ui,
                "desktopAutoClean",
                "Tự dọn dữ liệu tạm",
                "Mỗi ngày · dọn cache khi dữ liệu vượt 120 MB.",
                self.settings["desktopAutoClean"] != false,
            );
            self.maintenance.ui(ui);
        });
        self.utilities_ui(ui);
        section(ui, "Phím tắt");
        ui.horizontal_wrapped(|ui| {
            for (key, action) in [
                ("Ctrl + K", "Tìm kiếm"),
                ("Enter", "Gửi"),
                ("Esc", "Quay lại"),
            ] {
                ui.label(RichText::new(key).font(bold(13.)).color(ROSE));
                ui.colored_label(MUTED, action);
                ui.add_space(8.);
            }
        });
        ui.colored_label(
            MUTED,
            format!(
                "NekoStream {}   ·   {}   ·   {}",
                nekostream::VERSION,
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        );
    }
    fn toggle(&mut self, ui: &mut Ui, key: &str, name: &str, hint: &str, current: bool) {
        let row = setting_row(ui, name, hint, 60.);
        let mut r = ui
            .interact(row, ui.scope_id().with(key), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if r.clicked() {
            self.save_preference(ui.ctx(), key, json!(!current));
            r.mark_changed();
        }
        r.widget_info(|| WidgetInfo::selected(Role::Switch, r.enabled(), current, name));
        let t = ui
            .ctx()
            .animate_bool_with_easing(r.id.with("on"), current, smooth);
        let track = Rect::from_center_size(row.right_center() - vec2(36., 0.), vec2(44., 24.));
        let p = ui.painter();
        p.rect_filled(
            track,
            12,
            Color32::from_rgb(89, 78, 105).lerp_to_gamma(PINK, t),
        );
        p.circle_filled(
            track.left_center() + vec2(12. + t * 20., 0.),
            if r.hovered() { 9. } else { 8. },
            TEXT.lerp_to_gamma(INK, t),
        );
        focus(ui, row.shrink(3.), &r);
    }
}

fn wide_button(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
    action_button(ui, rect, label, primary, true)
}

fn section(ui: &mut Ui, label: &str) {
    ui.add_space(5.);
    ui.label(RichText::new(label).font(bold(17.)).color(ROSE));
}
pub(crate) fn setting_row(ui: &mut Ui, name: &str, hint: &str, reserved: f32) -> Rect {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 57.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(row, 10, TOP);
    p.text(
        row.left_center() + vec2(14., -10.),
        Align2::LEFT_CENTER,
        name,
        bold(15.),
        TEXT,
    );
    short_text(
        p,
        row.left_center() + vec2(14., 2.),
        row.width() - reserved - 28.,
        hint,
        FontId::proportional(13.),
        MUTED,
        1,
    );
    row
}
pub(crate) fn control(row: Rect) -> Rect {
    Rect::from_center_size(row.right_center() - vec2(87., 0.), vec2(146., 34.))
}
fn choice(
    ui: &mut Ui,
    name: &str,
    hint: &str,
    options: &[(&'static str, &str)],
    value: &str,
) -> Option<&'static str> {
    let row = setting_row(ui, name, hint, 156.);
    let mut area = child(ui, control(row), name);
    area.spacing_mut().interact_size.y = 34.;
    area.spacing_mut().button_padding.x = 12.;
    let selected = options
        .iter()
        .find(|(k, _)| *k == value)
        .unwrap_or(&options[0]);
    let mut change = None;
    ComboBox::from_id_salt(name)
        .width(area.available_width())
        .selected_text(RichText::new(selected.1).font(bold(14.)))
        .show_ui(&mut area, |ui| {
            for &(id, text) in options {
                if ui.selectable_label(id == selected.0, text).clicked() && id != value {
                    change = Some(id);
                }
            }
        });
    change
}

#[cfg(test)]
mod tests {
    use super::*;
    use nekostream::storage::Storage;

    #[test]
    fn startup_uses_supported_values_and_falls_back_for_unknown_settings() {
        for provider in ProviderClient::SUPPORTED {
            assert_eq!(
                startup_provider(&json!({"defaultProvider": provider})),
                provider
            );
        }
        for (id, _, tab) in PAGES {
            assert_eq!(startup_tab(&json!({"desktopStartPage": id})), tab);
        }
        for settings in [
            json!({}),
            json!({
                "defaultProvider": "unknown",
                "desktopStartPage": 42,
                "defaultQuality": "invalid"
            }),
        ] {
            assert_eq!(startup_provider(&settings), "animevietsub");
            assert_eq!(startup_tab(&settings), Tab::Explore);
            assert_eq!(startup_quality(&settings), "1080p");
        }
        for (id, _) in QUALITY {
            assert_eq!(startup_quality(&json!({"defaultQuality": id})), id);
        }
    }

    #[cfg(not(feature = "demo"))]
    #[test]
    fn preferences_survive_restart_without_overwriting_concurrent_cli_edits() {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().into());
        let ctx = Context::default();
        store
            .save_settings(&json!({"discordRpcEnabled": false}))
            .unwrap();
        let mut app = App::init(&ctx, store.clone());
        app.save_preference(&ctx, "defaultProvider", json!("animehay"));
        app.save_preference(&ctx, "desktopStartPage", json!("history"));
        store
            .save_settings(&json!({"defaultQuality": "720p", "autoPlayNext": true}))
            .unwrap();
        app.save_preference(&ctx, "desktopReducedMotion", json!(true));
        app.save_preference(&ctx, "desktopPatterns", json!(false));
        assert!(app.reduced && !app.show_patterns);
        assert_eq!(app.saved, Some("Đã lưu"));
        drop(app);

        let app = App::init(&Context::default(), store);
        assert_eq!(app.m.provider, "animehay");
        assert_eq!(app.m.tab, Tab::History);
        assert!(app.reduced && !app.show_patterns);
        assert_eq!(app.settings["defaultQuality"], "720p");
        assert_eq!(app.settings["autoPlayNext"], true);
        assert!(!app.settings["discordRpcEnabled"].as_bool().unwrap());
    }

    #[test]
    fn domain_validation_uses_cli_rules_and_blank_restores_discovery() {
        assert_eq!(domain_override("   ").unwrap(), None);
        assert_eq!(
            domain_override(" anime47.best/path?k=v ")
                .unwrap()
                .as_deref(),
            Some("https://anime47.best")
        );
        assert!(domain_override("http://anime47.best").is_err());
        assert!(domain_override("https://user:pass@anime47.best").is_err());
    }

    #[test]
    fn only_current_domain_and_presence_require_restarting_the_worker() {
        let original = default_settings();
        let mut changed = original.clone();
        changed["autoPlayNext"] = json!(true);
        changed["defaultProvider"] = json!("anime47");
        changed["providerDomains"]["anime47"] = json!("https://anime47.best");
        assert!(!restart_needed(&original, &changed, "animehay"));
        assert!(restart_needed(&original, &changed, "anime47"));
        changed["discordRpcEnabled"] = json!(false);
        assert!(restart_needed(&original, &changed, "animehay"));
    }

    #[cfg(not(feature = "demo"))]
    #[test]
    fn domain_changes_preserve_other_sources_and_reset_only_replaces_settings() {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().into());
        let ctx = Context::default();
        let mut app = App::init(&ctx, store.clone());
        let history = json!([{"provider":"anime47","animeId":"12"}]);
        let session = json!({"provider":"anime47","authConfirmed":true,"username":"Example"});
        store.write_json("history.json", &history).unwrap();
        store.save_auth_session("anime47", session.clone()).unwrap();
        store
            .save_provider_domain("animehay", Some("animehay17.site"))
            .unwrap();
        app.save_domain(&ctx, 1, Some("https://anime47.best"));
        let domains = &store.settings()["providerDomains"];
        assert_eq!(domains["anime47"], "https://anime47.best");
        assert_eq!(domains["animehay"], "https://animehay17.site");
        app.save_domain(&ctx, 1, None);
        assert!(store.settings()["providerDomains"].get("anime47").is_none());
        app.save_preference(&ctx, "autoPlayNext", json!(true));
        app.save_preference(&ctx, "desktopPatterns", json!(false));
        assert!(store.settings()["autoPlayNext"] == true && !app.show_patterns);
        app.reset_preferences(&ctx);
        assert_eq!(store.settings(), default_settings());
        assert!(app.show_patterns);
        assert_eq!(store.history(), history);
        assert_eq!(store.auth_session("anime47"), Some(session));
    }

    #[cfg(not(feature = "demo"))]
    #[test]
    fn failed_domain_write_keeps_the_draft_and_last_applied_settings() {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().into());
        let ctx = Context::default();
        let mut app = App::init(&ctx, store.clone());
        let broken = json!({"providerDomains": 42});
        store.write_json("settings.json", &broken).unwrap();
        app.prefs.domains[1] = Some("anime47.best".into());
        app.save_domain(&ctx, 1, Some("https://anime47.best"));
        assert_eq!(app.prefs.domains[1].as_deref(), Some("anime47.best"));
        assert!(
            app.saved
                .is_some_and(|message| message.starts_with("Không"))
        );
        assert_eq!(app.settings, default_settings());
        assert_eq!(store.read_json("settings.json"), Some(broken));
    }

    #[test]
    fn settings_tabs_and_reset_confirmation_fit_minimum_window() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut app = App::init(&ctx, Storage::new(temp.path().into()));
        app.settings_open = true;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
        for (step, (section, reset)) in [
            (Section::General, false),
            (Section::Providers, false),
            (Section::System, false),
            (Section::Advanced, false),
            (Section::System, true),
        ]
        .into_iter()
        .enumerate()
        {
            app.prefs.section = section;
            app.prefs.confirm_reset = reset;
            for i in 0..5 {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(screen),
                        time: Some(step as f64 + i as f64 * 0.1),
                        ..Default::default()
                    },
                    |ui| app.overlay_ui(ui, screen),
                );
                output.textures_delta.clear();
            }
            let modal = ctx
                .memory(|m| m.area_rect(Id::unique(("overlay", "Cài đặt"))))
                .unwrap();
            assert!(screen.contains_rect(modal), "{section:?} {modal:?}");
            assert!(modal.width() < 570., "{section:?} {modal:?}");
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn demo_uses_memory_only() {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().into());
        let ctx = Context::default();
        let mut app = App::init(&ctx, store);
        app.save_preference(&ctx, "desktopPatterns", json!(false));
        app.save_preference(&ctx, "desktopReducedMotion", json!(true));
        assert!(app.reduced && !app.show_patterns);
        app.save_preference(&ctx, "autoPlayNext", json!(true));
        app.save_preference(&ctx, "discordRpcEnabled", json!(false));
        app.save_domain(&ctx, 1, Some("https://anime47.best"));
        assert_eq!(
            app.settings["providerDomains"]["anime47"],
            "https://anime47.best"
        );
        assert_eq!(app.settings["autoPlayNext"], true);
        assert_eq!(app.settings["discordRpcEnabled"], false);
        app.reset_preferences(&ctx);
        assert_eq!(app.settings, default_settings());
        drop(app);
        assert!(temp.path().read_dir().unwrap().next().is_none());
    }
}
