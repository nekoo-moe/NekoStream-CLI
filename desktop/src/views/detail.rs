use super::browse::{bone, loading};
use super::*;
use crate::protocol::{Action, Episode};

impl App {
    pub(super) fn title_ui(&mut self, ui: &mut Ui, area: Rect) {
        let card = self.m.title.as_ref().unwrap().card.clone();
        let busy = self.m.busy(Slot::Player);
        let footer_height = if busy
            || self.m.login_required
            || self.m.episode.is_some()
            || !self.m.servers.is_empty()
            || self.m.busy(Slot::Servers)
        {
            165.
        } else if self.m.notice.is_some() || !self.m.player_available {
            96.
        } else {
            64.
        };
        let body = Rect::from_min_max(
            area.min + vec2(24., 68.),
            area.max - vec2(24., footer_height + 12.),
        );
        let mut content = child(ui, body, "title-content");
        if busy {
            content.disable();
        }
        ScrollArea::vertical()
            .id_salt(("detail", &self.m.provider, &card.id))
            .show(&mut content, |ui| {
                ui.set_width(ui.available_width());
                let width = ui.available_width();
                ui.spacing_mut().item_spacing.y = 8.;
                self.movie_header(ui, &card, area.height());
                ui.add_space(6.);
                let detail = self.m.title.as_ref().unwrap();
                let info = self.m.info.as_ref().unwrap_or(&detail.metadata);
                if self.m.busy(Slot::Title) {
                    for factor in [0.95, 0.72, 0.35] {
                        let (line, _) =
                            ui.allocate_exact_size(vec2(width * factor, 13.), Sense::hover());
                        bone(ui, line, self.reduced);
                    }
                    ui.add_space(6.);
                    episode_grid(ui, &[], "", None, Some(self.reduced), false);
                    return;
                }
                if let Some(err) = self.m.errors.get(&Slot::Title) {
                    ui.label(err);
                    if ui.button("Thử lại").clicked() {
                        self.send(Action::Detail(card.id.clone()));
                    }
                    return;
                }
                let description = [
                    &detail.metadata.description,
                    &info.description,
                    &detail.description,
                ]
                .into_iter()
                .map(|s| s.trim())
                .find(|s| !s.is_empty());
                if let Some(description) = description {
                    let expanded = ui.make_persistent_id(("synopsis", &self.m.provider, &card.id));
                    let full = ui.data(|d| d.get_temp::<bool>(expanded).unwrap_or(false));
                    let mut job = text::LayoutJob::simple(
                        description.into(),
                        FontId::proportional(16.),
                        TEXT,
                        width,
                    );
                    if !full {
                        job.wrap.max_rows = if area.height() < 750. { 4 } else { 7 };
                    }
                    let galley = ui.painter().layout_job(job);
                    let clipped = galley.elided;
                    ui.label(galley);
                    if (full || clipped)
                        && ui.link(if full { "Thu gọn" } else { "Đọc tiếp" }).clicked()
                    {
                        ui.data_mut(|d| d.insert_temp(expanded, !full));
                    }
                } else {
                    ui.colored_label(MUTED, "Nguồn chưa có mô tả phim.");
                }
                ui.add_space(5.);
                self.follow_ui(ui);
                CollapsingHeader::new("Thông tin bổ sung")
                    .id_salt(("metadata", &self.m.provider, &card.id))
                    .show(ui, |ui| self.metadata_ui(ui));
                ui.separator();
                let detail = self.m.title.as_ref().unwrap();
                if detail.episodes_unavailable {
                    ui.colored_label(ROSE, "Chưa tải được danh sách tập.");
                    if ui.button("Tải lại danh sách tập").clicked() {
                        self.send(Action::Detail(card.id.clone()));
                    }
                    return;
                }
                if detail.episodes.is_empty() {
                    ui.label("Phim chưa có tập để xem.");
                    return;
                }
                ui.label(RichText::new("Chọn tập").font(bold(18.)));
                let filter = ui.add(
                    TextEdit::singleline(&mut self.m.filter)
                        .hint_text("Tên tập, =12 cho tập 12 hoặc #ID…")
                        .desired_width(width),
                );
                let confirm = filter.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let chosen = episode_grid(
                    ui,
                    &detail.episodes,
                    self.m.filter.trim(),
                    self.m.episode.as_deref(),
                    None,
                    confirm,
                );
                if let Some(id) = chosen {
                    let action = self.m.select_episode(id);
                    self.send(action);
                }
            });
        let footer = Rect::from_min_max(
            pos2(area.left() + 24., area.bottom() - footer_height),
            area.max - vec2(24., 8.),
        );
        let mut controls = child(ui, footer, "controls");
        let ui = &mut controls;
        ui.spacing_mut().item_spacing.y = 6.;
        ui.spacing_mut().interact_size.y = 34.;
        if busy {
            loading(
                ui,
                if self.m.playing {
                    "Kiểm tra video trong cửa sổ trình phát."
                } else {
                    "Đang chuẩn bị trình phát…"
                },
            );
            if primary(ui, "Dừng", true, self.show_patterns) {
                self.cancel();
                self.m.notice = Some("Đã dừng phát.".into());
            }
            if self.m.playing && self.m.servers.len() > 1 {
                ui.label("Nếu video không tải, bấm Dừng rồi chọn máy chủ khác.");
            }
            return;
        }
        if self.m.login_required {
            ui.label("Nguồn này cần đăng nhập để tiếp tục.");
            if primary(ui, "Mở tài khoản", true, self.show_patterns) {
                self.open_account();
            }
            return;
        }
        if self.m.busy(Slot::Servers) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            bone(ui, line, self.reduced);
        } else if let Some(err) = self.m.errors.get(&Slot::Servers).cloned() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ROSE, err);
                if ui.button("Thử lại").clicked()
                    && let Some(id) = self.m.episode.clone()
                {
                    self.send(Action::Servers(id));
                }
            });
        } else if !self.m.servers.is_empty() {
            self.stream_ui(ui);
        } else if self.m.episode.is_some()
            && !self
                .m
                .title
                .as_ref()
                .is_some_and(|d| d.episodes_unavailable)
            && !self.m.busy(Slot::Title)
            && !self.m.errors.contains_key(&Slot::Title)
        {
            ui.label("Tập này chưa có máy chủ.");
        }
        let enabled = self.m.selected_server.is_some() && self.m.player_available;
        let text = self
            .m
            .title
            .as_ref()
            .and_then(|d| {
                d.episodes
                    .iter()
                    .find(|ep| Some(&ep.id) == self.m.episode.as_ref())
            })
            .map(|ep| format!("Phát {}", ep.title))
            .unwrap_or_else(|| "Phát phim".into());
        if primary(ui, &text, enabled, self.show_patterns)
            && let Some(request) = self.m.play()
        {
            self.submit(request);
        }
        if !self.m.player_available {
            ui.colored_label(ROSE, "Cần gói NekoStream đầy đủ kèm trình phát CEF.");
        } else if let Some(msg) = self.m.errors.get(&Slot::Player).or(self.m.notice.as_ref()) {
            ui.colored_label(ROSE, msg);
        }
    }

    fn metadata_ui(&mut self, ui: &mut Ui) {
        if self.m.busy(Slot::Enrich) {
            let width = ui.available_width();
            for fraction in [0.86, 0.63] {
                let (rect, _) = ui.allocate_exact_size(vec2(width * fraction, 14.), Sense::hover());
                bone(ui, rect, self.reduced);
            }
        } else if self.m.info.is_none() {
            if let Some(err) = self.m.errors.get(&Slot::Enrich) {
                ui.colored_label(ROSE, err);
            }
            if ui
                .button("Tra cứu thêm trên AniList và Jikan")
                .on_hover_text("Gửi tên phim và tên thay thế để tìm thông tin bổ sung.")
                .clicked()
            {
                self.send(Action::Enrich);
            }
        }
        let detail = self.m.title.as_ref().unwrap();
        let info = self.m.info.as_ref().unwrap_or(&detail.metadata);
        if !info.rows.is_empty() {
            let width = ui.available_width();
            Grid::new(("movie-info", &detail.card.id))
                .num_columns(2)
                .max_col_width(width - 148.)
                .spacing(vec2(10., 6.))
                .show(ui, |ui| {
                    for (label, value) in &info.rows {
                        ui.add_sized(
                            [132., 18.],
                            Label::new(RichText::new(*label).color(MUTED)).halign(Align::Min),
                        );
                        ui.label(value);
                        ui.end_row();
                    }
                });
        }
        if self.m.info.is_some() {
            ui.colored_label(
                MUTED,
                if info.enriched {
                    "Đã bổ sung dữ liệu từ AniList hoặc Jikan."
                } else {
                    "Chưa có dữ liệu bổ sung. Đang dùng thông tin từ nguồn phim."
                },
            );
        }
    }

    fn stream_ui(&mut self, ui: &mut Ui) {
        // ComboBox::width is a minimum. Separate columns also constrain the
        // maximum width, so a long server name cannot displace quality controls.
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            let previous = self.m.selected_server;
            let label = previous
                .and_then(|i| self.m.servers.get(i))
                .cloned()
                .unwrap_or_default();
            ComboBox::from_id_salt("servers")
                .width(ui.available_width())
                .truncate()
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (i, label) in self.m.servers.iter().enumerate() {
                        ui.selectable_value(&mut self.m.selected_server, Some(i), label);
                    }
                })
                .response
                .on_hover_text("Máy chủ");
            if self.m.selected_server != previous {
                self.m.reset_stream();
                self.m.errors.remove(&Slot::Player);
                self.m.notice = None;
            }
            let ui = &mut columns[1];
            let width = ui.available_width();
            if self.m.busy(Slot::Resolve) {
                let (r, _) = ui.allocate_exact_size(vec2(width, 34.), Sense::hover());
                bone(ui, r, self.reduced);
                return;
            }
            if let Some(stream) = &self.m.stream
                && (!stream.qualities.is_empty() || stream.kind == "HLS")
            {
                let choice = match self.m.quality.as_deref() {
                    None => "Theo cài đặt",
                    Some("auto") => "Tự động",
                    Some(value) => value,
                };
                ComboBox::from_id_salt("quality")
                    .width(width)
                    .truncate()
                    .selected_text(choice)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.m.quality, None, "Theo cài đặt");
                        ui.selectable_value(&mut self.m.quality, Some("auto".into()), "Tự động");
                        if stream.qualities.is_empty() {
                            for label in ["1080p", "720p", "480p"] {
                                ui.selectable_value(&mut self.m.quality, Some(label.into()), label);
                            }
                            ui.colored_label(MUTED, "Tự động nếu không có mức đã chọn.");
                        } else {
                            for label in &stream.qualities {
                                ui.selectable_value(
                                    &mut self.m.quality,
                                    Some(label.clone()),
                                    label,
                                );
                            }
                        }
                    })
                    .response
                    .on_hover_text("Chất lượng cho lần phát này");
            } else if let Some(index) = self.m.selected_server {
                let (r, _) = ui.allocate_exact_size(vec2(width, 34.), Sense::hover());
                let label = if self.m.stream.is_some() || self.m.errors.contains_key(&Slot::Resolve)
                {
                    "Kiểm tra lại"
                } else {
                    "Xem chất lượng"
                };
                if action_button(ui, r, label, false, true) {
                    self.send(Action::Resolve(index));
                }
            }
        });
        let (text, tint) = if self.m.busy(Slot::Resolve) {
            ("Đang kiểm tra nguồn phát…".into(), MUTED)
        } else if let Some(err) = self.m.errors.get(&Slot::Resolve) {
            (err.clone(), ROSE)
        } else if let Some(stream) = &self.m.stream {
            let mut fields = vec![stream.kind.to_owned()];
            if !stream.quality.is_empty() {
                fields.push(stream.quality.clone());
            }
            if stream.subtitles > 0 {
                fields.push(format!("{} phụ đề", stream.subtitles));
            }
            if stream.qualities.is_empty() && stream.kind != "HLS" {
                fields.push("Chất lượng do nguồn chọn".to_owned());
            }
            (fields.join(" · "), MUTED)
        } else {
            (
                "Chọn máy chủ hoặc phát ngay với cài đặt hiện tại.".into(),
                MUTED,
            )
        };
        ui.add(Label::new(RichText::new(text).size(13.).color(tint)).truncate());
    }
}
impl App {
    fn movie_header(&mut self, ui: &mut Ui, card: &crate::protocol::Card, height: f32) {
        let detail = self.m.title.as_ref().unwrap();
        let info = self.m.info.as_ref().unwrap_or(&detail.metadata);
        let background = info.artwork.as_deref().unwrap_or(&card.image);
        let cover = self.posters.get(background);
        let poster_height = (height * 0.20).clamp(120., 186.);
        let poster_width = if card.image.is_empty() {
            0.
        } else {
            poster_height * 5. / 7.
        };
        let width = ui.available_width();
        let text_width = width - poster_width - 36.;
        let p = ui.painter().clone();
        let title = p.layout(card.title.clone(), bold(23.), TEXT, text_width);
        let genres = info
            .rows
            .iter()
            .find(|(key, _)| *key == "Thể loại")
            .map(|(_, value)| value.as_str())
            .unwrap_or_default();
        let facts = [card.meta.trim_start_matches('●').trim(), genres]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ");
        let mut job = text::LayoutJob::simple(facts.clone(), bold(14.), ROSE, text_width);
        job.wrap.max_rows = 2;
        let meta = p.layout_job(job);
        let text_height = title.size().y
            + if facts.is_empty() {
                0.
            } else {
                8. + meta.size().y
            };
        let (panel, response) = ui.allocate_exact_size(
            vec2(width, poster_height.max(text_height + 28.)),
            Sense::hover(),
        );
        p.rect_filled(panel, 12, BG);
        if let Some(tex) = cover {
            let mut image = p.clone();
            image.multiply_opacity(0.19);
            image.add(egui_image(
                tex.id(),
                panel,
                crate::posters::cover_uv(panel, tex.resolution(), 1.),
                12,
            ));
        }
        if poster_width > 0. {
            let poster = Rect::from_center_size(
                panel.left_center() + vec2(poster_width * 0.5, 0.),
                vec2(poster_width, poster_height),
            );
            self.art(ui, poster, card, 0.);
        }
        let start = panel.left_center() + vec2(poster_width + 18., -text_height * 0.5);
        let below = start + vec2(0., title.size().y + 8.);
        p.galley(start, title, TEXT);
        if !facts.is_empty() {
            if meta.elided {
                response.on_hover_text(facts);
            }
            p.galley(below, meta, ROSE);
        }
    }
}
fn primary(ui: &mut Ui, text: &str, enabled: bool, patterns: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
    action_button_with_pattern(ui, rect, text, true, enabled, patterns)
}

fn matching_episodes<'a>(episodes: &'a [Episode], query: &str) -> Vec<&'a Episode> {
    if let Some(n) = query.trim().strip_prefix('=') {
        return episodes
            .iter()
            .filter(|ep| ep.number.is_some() && ep.number == n.trim().parse().ok())
            .collect();
    }
    if let Some(id) = query.strip_prefix('#') {
        // Anime47 uses the full watch URL as its ID. Accept either that exact
        // ID or the final numeric ID from its `ep-number-id` path segment.
        return episodes
            .iter()
            .filter(|ep| ep.id == id || short_id(&ep.id) == id)
            .collect();
    }
    let lower = query.to_lowercase();
    episodes
        .iter()
        .filter(|ep| query.is_empty() || ep.id == query || ep.title.to_lowercase().contains(&lower))
        .collect()
}

fn short_id(id: &str) -> &str {
    let path = id
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    let last = path.rsplit('/').next().unwrap_or_default();
    if last.starts_with("ep-")
        && let Some((_, number)) = last.rsplit_once('-')
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        return number;
    }
    last
}

fn episode_grid(
    ui: &mut Ui,
    episodes: &[crate::protocol::Episode],
    query: &str,
    selected: Option<&str>,
    skeleton: Option<bool>,
    confirm: bool,
) -> Option<String> {
    let gap = 8.;
    let width = ui.available_width();
    let cols = ((width + gap) / 80.).floor().max(1.) as usize;
    let cell = (width - (cols - 1) as f32 * gap) / cols as f32;
    let items = matching_episodes(episodes, query);
    let rows = if skeleton.is_some() {
        3
    } else {
        items.len().div_ceil(cols)
    };
    if rows == 0 {
        ui.colored_label(MUTED, "Không có tập phù hợp.");
    }
    let mut chosen =
        (confirm && !query.is_empty() && items.len() == 1).then(|| items[0].id.clone());
    for row in 0..rows {
        let (line, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
        for col in 0..cols {
            let rect = Rect::from_min_size(
                line.min + vec2(col as f32 * (cell + gap), 0.),
                vec2(cell, line.height()),
            );
            if let Some(reduced) = skeleton {
                bone(ui, rect, reduced);
                continue;
            }
            let Some(&ep) = items.get(row * cols + col) else {
                break;
            };
            let active = selected == Some(ep.id.as_str());
            let r = hit(ui, rect, ("episode", &ep.id), &ep.title);
            if r.gained_focus() {
                r.scroll_to_me(None);
            }
            let t = ui
                .ctx()
                .animate_bool_with_easing(r.id.with("select"), active, smooth);
            let bg = if r.hovered() {
                Color32::from_rgb(107, 66, 102)
            } else {
                SLOT
            };
            ui.painter().rect_filled(rect, 8, bg.lerp_to_gamma(ROSE, t));
            let fg = if t > 0.5 { INK } else { TEXT };
            let mut job = text::LayoutJob::simple(ep.title.clone(), bold(14.), fg, cell - 10.);
            job.wrap.max_rows = 1;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);
            focus(ui, rect, &r);
            if r.on_hover_text(format!("{} · #{}", ep.title, short_id(&ep.id)))
                .clicked()
            {
                chosen = Some(ep.id.clone());
            }
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{movie::Stream, protocol::Detail};
    use nekostream::storage::Storage;

    #[test]
    fn server_and_quality_controls_fit_above_play_in_the_narrow_drawer() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut app = App::init(&ctx, Storage::new(temp.path().into()));
        app.m.title = Some(Detail::default());
        app.m.servers = vec!["Máy chủ có tên rất dài ".repeat(15)];
        app.m.selected_server = Some(0);
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(392., 157.));
        for kind in [None, Some("HLS"), Some("Trình phát nhúng")] {
            app.m.stream = kind.map(|kind| Stream {
                kind,
                quality: "1080p".into(),
                subtitles: 12,
                ..Default::default()
            });
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                let mut ui = child(ui, bounds, "control-check");
                ui.spacing_mut().item_spacing = vec2(8., 6.);
                ui.spacing_mut().interact_size.y = 34.;
                app.stream_ui(&mut ui);
                primary(&mut ui, "Phát tập 1", true, false);
                ui.colored_label(ROSE, "Không thể phát. Thử lại hoặc chọn máy chủ khác.");
                assert!(
                    bounds.expand(1.).contains_rect(ui.min_rect()),
                    "{:?}",
                    ui.min_rect()
                );
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn exact_id_distinguishes_fractional_episodes_and_specials() {
        let episodes = [
            Episode {
                number: Some(1),
                id: "1".into(),
                title: "Tập 1".into(),
            },
            Episode {
                number: None,
                id: "ova".into(),
                title: "Tập 1.5".into(),
            },
            Episode {
                number: None,
                id: "https://a.test/xem/phim/ep-1.5-120".into(),
                title: "Tập 1.5".into(),
            },
        ];
        assert_eq!(matching_episodes(&episodes, "=1").len(), 1);
        assert!(matching_episodes(&episodes, "=1.5").is_empty());
        assert_eq!(matching_episodes(&episodes, "TẬP 1.5").len(), 2);
        assert_eq!(matching_episodes(&episodes, "#ova")[0].title, "Tập 1.5");
        assert_eq!(matching_episodes(&episodes, "#1").len(), 1);
        assert_eq!(matching_episodes(&episodes, "#120")[0].id, episodes[2].id);
        assert!(matching_episodes(&episodes, "#12").is_empty());
    }
}
