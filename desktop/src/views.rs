mod browse;
mod detail;
mod dialogs;
mod follows;
pub(crate) mod settings;
use crate::{app::App, model::*, theme::*};
use eframe::egui::*;
use nekostream::provider::ProviderClient;
pub(crate) use settings::{Preferences, startup_provider, startup_tab};

pub(crate) fn source_name(id: &str) -> &'static str {
    match id {
        "animevietsub" => "AnimeVietsub",
        "anime47" => "Anime47",
        "animehay" => "AnimeHay",
        "animetvn" => "AnimeTVN",
        _ => "Nguồn khác",
    }
}
fn child(ui: &mut Ui, area: Rect, key: impl std::hash::Hash + std::fmt::Debug) -> Ui {
    let mut inner = ui.new_child(
        UiBuilder::new()
            .id_salt(key)
            .max_rect(area)
            .layout(Layout::top_down(Align::Min)),
    );
    inner.set_clip_rect(area.intersect(ui.clip_rect()));
    inner
}
impl App {
    pub(crate) fn shell(&mut self, ui: &mut Ui, rect: Rect) -> Rect {
        let (rail, h, pad) = if rect.width() >= 1360. {
            (96., 76., 46.)
        } else if rect.width() >= 1100. {
            (84., 76., 34.)
        } else {
            (72., 64., 20.)
        };
        let small = rect.width() < 1100.;
        let y = rect.top() + h / 2.;
        let x = rect.left() + rail / 2.;
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), h));
        let side = Rect::from_min_max(
            rect.min + vec2(0., h),
            pos2(rect.left() + rail, rect.bottom()),
        );
        let p = ui.painter().clone();
        p.rect_filled(header, 0, TOP);
        if self.show_patterns {
            facets(&p, header, 278, 0.4);
        }
        p.rect_filled(side, 0, NAV);
        let mark = Rect::from_center_size(pos2(x, y), Vec2::splat(if small { 39. } else { 46. }));
        p.add(egui_image(
            self.logo.id(),
            mark,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            0,
        ));
        let brand = wordmark(&p, pos2(mark.right() + 12., y), if small { 3. } else { 4. });
        if hit(
            ui,
            Rect::from_min_max(rect.min, pos2(brand.right() + 6., header.bottom())),
            "brand",
            "Khám phá",
        )
        .clicked()
        {
            self.navigate(Tab::Explore);
        }
        let search =
            Rect::from_center_size(header.center(), vec2((rect.width() * 0.325).min(570.), 42.));
        let input = search.shrink2(vec2(44., 10.));
        p.rect_filled(search, 22, Color32::from_rgb(22, 19, 29));
        glyph(
            &p,
            search.left_center() + vec2(22., 0.),
            "\u{e30c}",
            21.,
            ROSE,
        );
        let r = ui.place(
            input,
            TextEdit::singleline(&mut self.m.query)
                .id_salt("search")
                .font(FontId::proportional(15.))
                .frame(Frame::NONE)
                .desired_width(input.width())
                .hint_text("Tên phim hoặc #ID…"),
        );
        if !self.overlay() && ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::K)) {
            r.request_focus();
        }
        if r.has_focus() {
            p.rect_stroke(search, 22, Stroke::new(1.5, ROSE), StrokeKind::Inside);
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(id) = direct_title_id(&self.m.query) {
                let card = crate::protocol::Card {
                    id: id.into(),
                    title: id.into(),
                    ..Default::default()
                };
                self.end_search();
                self.open_title(card, None, r.id);
            } else {
                self.search();
            }
        }
        if self.m.query.is_empty() {
            if self.m.search.is_some() {
                self.end_search();
            }
            if !small && !r.has_focus() {
                p.text(
                    search.right_center() - vec2(12., 0.),
                    Align2::RIGHT_CENTER,
                    "Ctrl K",
                    bold(12.),
                    MUTED,
                );
            }
        } else if circle(
            ui,
            search.right_center() - vec2(22., 0.),
            "\u{e4f6}",
            "Xóa tìm kiếm",
        ) {
            self.end_search();
        }
        let right = rect.right() - pad;
        let user = Rect::from_min_size(
            pos2(right - if small { 39. } else { 132. }, y - 21.),
            vec2(if small { 39. } else { 132. }, 42.),
        );
        let r = hit(ui, user, "account", "Tài khoản");
        let portrait = user.left_center() + vec2(19., 0.);
        let a = hover(ui, &r, self.reduced);
        p.rect_filled(
            user.expand2(vec2(4., 2.)),
            22,
            Color32::from_white_alpha((16. * a) as u8),
        );
        self.avatar(&p, portrait, 18.);
        if !small {
            let account = self
                .m
                .account
                .as_deref()
                .unwrap_or(if self.m.profile_expired {
                    "Hết phiên"
                } else {
                    "Khách"
                });
            short_text(
                &p,
                user.left_center() + vec2(46., -10.),
                85.,
                account,
                bold(15.),
                TEXT,
                1,
            );
        }
        focus(ui, user, &r);
        if r.on_hover_text("Tài khoản").clicked() {
            self.open_account();
        }
        let chooser = Rect::from_min_size(
            pos2(user.left() - if small { 129. } else { 158. }, y - 18.),
            vec2(if small { 122. } else { 140. }, 36.),
        );
        let mut area = child(ui, chooser, "source");
        let mut selected = self.m.provider.clone();
        area.spacing_mut().interact_size.y = 36.;
        area.visuals_mut().widgets.inactive.weak_bg_fill = TOP;
        ComboBox::from_id_salt("provider")
            .width(chooser.width() - 2.)
            .selected_text(RichText::new(source_name(&selected)).font(bold(if small {
                13.
            } else {
                15.
            })))
            .show_ui(&mut area, |ui| {
                for s in ProviderClient::SUPPORTED {
                    ui.selectable_value(&mut selected, s.into(), source_name(s));
                }
            });
        if selected != self.m.provider {
            self.change_provider(selected)
        }
        let step = ((side.height() - 102.) / 6.).min(81.);
        for (i, (tab, icon, label)) in [
            (Tab::Explore, "\u{e1c8}", "Khám phá"),
            (Tab::Latest, "\u{e464}", "Danh mục"),
            (
                Tab::Trending,
                "\u{e624}",
                if self.m.provider == "animehay" {
                    "Điểm cao"
                } else {
                    "Thịnh hành"
                },
            ),
            (Tab::Discover, "\u{e6a2}", "Duyệt phim"),
            (Tab::Library, "\u{e2f0}", "Thư viện"),
            (Tab::History, "\u{e1a0}", "Lịch sử"),
        ]
        .into_iter()
        .enumerate()
        {
            let item = Rect::from_min_size(
                side.min + vec2(0., 12. + i as f32 * step),
                vec2(rail, step - 5.),
            );
            let r = hit(ui, item, tab, label);
            let active = self.m.tab == tab && self.m.search.is_none();
            let color = if active || r.hovered() { ROSE } else { MUTED };
            let weight = if self.reduced {
                if active { 1. } else { 0. }
            } else {
                ui.ctx().animate_bool_with_time_and_easing(
                    r.id.with("active"),
                    active,
                    0.22,
                    smooth,
                )
            };
            if weight > 0.01 || r.hovered() {
                p.rect_filled(
                    item,
                    0,
                    Color32::from_rgba_unmultiplied(
                        255,
                        102,
                        170,
                        (26. * weight).max(if r.hovered() { 12. } else { 0. }) as u8,
                    ),
                );
                if self.show_patterns {
                    facets(&p, item, 12, 1.);
                }
            }
            if weight > 0.01 {
                p.rect_filled(
                    Rect::from_center_size(
                        item.left_center() + vec2(2.5, 0.),
                        vec2(5., (item.height() - 14.) * weight),
                    ),
                    3,
                    PINK,
                );
            }
            glyph(&p, item.center() - vec2(0., 11.), icon, 26., color);
            p.text(
                item.center() + vec2(0., 16.),
                Align2::CENTER_CENTER,
                label,
                bold(if small { 11. } else { 12. }),
                color,
            );
            focus(ui, item.shrink(5.), &r);
            if r.clicked() {
                self.navigate(tab);
            }
        }
        let options = Rect::from_center_size(pos2(x, side.bottom() - 51.), vec2(rail, 68.));
        let r = hit(ui, options, "settings", "Cài đặt");
        let tint = if r.hovered() { ROSE } else { MUTED };
        glyph(&p, options.center() - vec2(0., 11.), "\u{e270}", 25., tint);
        p.text(
            options.center() + vec2(0., 16.),
            Align2::CENTER_CENTER,
            "Cài đặt",
            bold(12.),
            tint,
        );
        focus(ui, options.shrink(5.), &r);
        if r.clicked() {
            self.settings_open = true;
            self.refresh_preferences(ui.ctx());
        }
        let body = Rect::from_min_max(side.right_top(), rect.max);
        let banner = Rect::from_min_size(body.min, vec2(body.width(), 290.));
        gradient(&p, banner, Color32::from_rgb(66, 39, 67), BG);
        if self.show_patterns {
            facets(&p, banner, 42, 1.3);
        }
        body.shrink2(vec2(pad, 0.))
    }
}
// Accept a provider identifier, never an arbitrary URL or a path.
fn direct_title_id(text: &str) -> Option<&str> {
    let id = text.trim().strip_prefix('#')?;
    (!id.is_empty()
        && id.len() <= 512
        && id.chars().any(char::is_alphanumeric)
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
    .then_some(id)
}

#[test]
fn title_ids_do_not_intercept_normal_search_or_allow_paths() {
    assert_eq!(direct_title_id(" #anime-m47 "), Some("anime-m47"));
    assert_eq!(direct_title_id("#103"), Some("103"));
    for input in [
        "#",
        "title",
        "#one piece",
        "#../movie",
        "#https://example.org",
        "#m47?q=1",
    ] {
        assert_eq!(direct_title_id(input), None);
    }
}
fn egui_image(id: TextureId, rect: Rect, uv: Rect, corners: u8) -> Shape {
    epaint::RectShape::filled(rect, corners, Color32::WHITE)
        .with_texture(id, uv)
        .into()
}
fn short_text(
    p: &Painter,
    start: Pos2,
    width: f32,
    label: &str,
    font: FontId,
    color: Color32,
    lines: usize,
) {
    let mut job = text::LayoutJob::simple(label.into(), font, color, width);
    job.wrap.max_rows = lines;
    job.wrap.break_anywhere = lines == 1;
    let galley = p.layout_job(job);
    p.galley(start, galley, color);
}

// Render the CLI's half-block art directly on a pixel grid, independent of
// installed terminal fonts and their line spacing.
fn wordmark(p: &Painter, anchor: Pos2, unit: f32) -> Rect {
    let rows = nekostream::terminal::LOGO;
    let size = vec2(rows[0].chars().count() as f32 * unit, 5. * unit);
    let origin = pos2(anchor.x.round(), (anchor.y - size.y / 2.).round());
    let mut mesh = Mesh::default();
    let accent = Color32::from_rgb(95, 145, 176);
    let secondary = Color32::from_rgb(83, 131, 142);
    for (y, line) in rows.iter().enumerate() {
        for (x, ch) in line.chars().enumerate() {
            let (offset, height) = match ch {
                '█' => (0., 2.),
                '▀' => (0., 1.),
                '▄' => (1., 1.),
                _ => continue,
            };
            let r = Rect::from_min_size(
                origin + vec2(x as f32 * unit, (2. * y as f32 + offset) * unit),
                vec2(unit, unit * height),
            );
            mesh.add_colored_rect(r, if y == 2 { secondary } else { accent });
        }
    }
    p.add(mesh);
    Rect::from_min_size(origin, size)
}
impl App {
    fn avatar(&mut self, p: &Painter, center: Pos2, radius: f32) {
        if let Some(profile) = &self.m.profile
            && !profile.avatar.is_empty()
            && let Some(tex) = self.posters.get(&profile.avatar)
        {
            let [w, h] = tex.resolution();
            let min = w.min(h) as f32;
            let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(min / w as f32, min / h as f32));
            p.add(egui_image(
                tex.id(),
                Rect::from_center_size(center, Vec2::splat(radius * 2.)),
                uv,
                radius as u8,
            ));
        } else {
            p.circle_filled(center, radius, SLOT);
            if let Some(name) = self.m.account.as_deref().and_then(|s| s.chars().next()) {
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    name.to_uppercase().to_string(),
                    bold(radius),
                    ROSE,
                );
            } else {
                glyph(p, center, "\u{e4c2}", radius * 1.15, ROSE);
            }
        }
    }
}
