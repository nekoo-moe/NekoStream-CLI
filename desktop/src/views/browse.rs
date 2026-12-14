mod collections;
use super::*;
use crate::{
    discovery::{build_feed, layout},
    posters::fit_art,
    protocol::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Section {
    Featured,
    Recommendations,
    Updates,
    Resume,
    Library,
    History,
    Catalog,
}

enum Content<'a> {
    Cards(&'a [Card]),
    Loading(usize),
}

// A section can move down the page as other requests complete. Its animation
// should restart only when the displayed content changes.
fn elapsed(ctx: &Context, stamp: Id, identity: Id) -> f32 {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(stamp, || (identity, now));
        if state.0 != identity {
            *state = (identity, now);
        }
        (now - state.1) as f32
    })
}
impl App {
    pub(crate) fn browse(&mut self, ui: &mut Ui, rect: Rect) {
        let mut body = child(ui, rect, "body");
        let cols = layout(ui.max_rect().width());
        let key = Id::unique((&self.m.provider, self.m.tab, &self.m.search, self.m.page));
        if !self.reduced {
            let age = elapsed(ui.ctx(), body.scope_id().with("page"), key);
            if age < 0.2 {
                body.multiply_opacity(ease_out(age / 0.2));
                ui.ctx().request_repaint();
            }
        }
        let mut scroll = ScrollArea::vertical()
            .id_salt(key)
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll_reset) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(&mut body, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ui.set_width(ui.available_width());
            ui.add_space(24.);
            if let Some(message) = self.m.errors.get(&Slot::Bootstrap) {
                ui.colored_label(ROSE, message);
                if ui.button("Thử lại").clicked() {
                    self.reload();
                }
            }
            if self.m.search.is_none() && self.m.tab == Tab::Explore {
                let feed = build_feed(
                    &self.m.trending.cards,
                    &self.m.latest.cards,
                    &self.m.history,
                    cols,
                    self.m.group,
                );
                let n = feed.groups;
                self.m.group = self.m.group.min(n.saturating_sub(1));
                let heading = if self.m.history.is_empty() {
                    "Nổi bật"
                } else {
                    "Đề xuất cho bạn"
                };
                if n > 0
                    || self.m.history.is_empty()
                    || self.m.busy(Slot::Hot)
                    || self.m.busy(Slot::New)
                {
                    let h = heading_row(ui, "\u{e6a2}", heading);
                    if n > 1 {
                        let at = h.right_center() - vec2(18., 0.);
                        if circle(ui, at - vec2(43., 0.), "\u{e138}", "Nhóm trước") {
                            self.m.group = (self.m.group + n - 1) % n;
                        }
                        if circle(ui, at, "\u{e13a}", "Nhóm sau") {
                            self.m.group = (self.m.group + 1) % n;
                        }
                        if n <= 8 {
                            let mut x = at.x - 99.;
                            for i in (0..n).rev() {
                                let active = i == self.m.group;
                                let weight = if self.reduced {
                                    if active { 1. } else { 0. }
                                } else {
                                    ui.ctx().animate_bool_with_time(
                                        ui.scope_id().with(("group", i)),
                                        active,
                                        0.16,
                                    )
                                };
                                let width = 6. + 14. * weight;
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        pos2(x - width, at.y - 3.),
                                        vec2(width, 6.),
                                    ),
                                    3,
                                    MUTED.gamma_multiply(0.5).lerp_to_gamma(PINK, weight),
                                );
                                x -= width + 8.;
                            }
                        } else {
                            ui.painter().text(
                                at - vec2(93., 0.),
                                Align2::RIGHT_CENTER,
                                format!("{} / {n}", self.m.group + 1),
                                bold(14.),
                                ROSE,
                            );
                        }
                    }
                    if n > 0 {
                        self.grid(
                            ui,
                            Content::Cards(&feed.featured),
                            cols.featured,
                            Section::Featured,
                        );
                        self.grid(
                            ui,
                            Content::Cards(&feed.regular),
                            cols.regular,
                            Section::Recommendations,
                        );
                    } else if self.m.busy(Slot::New) || self.m.busy(Slot::Hot) {
                        self.grid(ui, Content::Loading(1), cols.featured, Section::Featured);
                        self.grid(
                            ui,
                            Content::Loading(1),
                            cols.regular,
                            Section::Recommendations,
                        );
                    } else if !self.m.errors.contains_key(&Slot::New)
                        && !self.m.errors.contains_key(&Slot::Hot)
                    {
                        empty(ui, "Nguồn này chưa có phim.");
                    }
                }
                for (slot, ls, label) in [
                    (Slot::New, Listing::Latest, "Mới cập nhật"),
                    (Slot::Hot, Listing::Trending, "Nổi bật"),
                ] {
                    if let Some(err) = self.m.errors.get(&slot) {
                        let retry = ui
                            .horizontal(|ui| {
                                ui.colored_label(ROSE, format!("{label} · {err}"));
                                ui.button("Thử lại").clicked()
                            })
                            .inner;
                        if retry {
                            self.send(Action::Catalog(ls, 1));
                        }
                        ui.add_space(12.);
                    }
                }
                if !feed.resume.is_empty() {
                    let row = heading_row(ui, "\u{e1a0}", "Xem tiếp");
                    if circle(
                        ui,
                        row.right_center() - vec2(18., 0.),
                        "\u{e13a}",
                        "Mở lịch sử",
                    ) {
                        self.navigate(Tab::History);
                    }
                    self.grid(
                        ui,
                        Content::Cards(
                            &feed.resume.into_iter().map(|h| h.card).collect::<Vec<_>>(),
                        ),
                        cols.resume,
                        Section::Resume,
                    );
                }
                if self.m.busy(Slot::New) && feed.updates.is_empty() {
                    heading_row(ui, "\u{e19a}", "Mới cập nhật");
                    self.grid(ui, Content::Loading(1), cols.regular, Section::Updates);
                }
                if !feed.updates.is_empty() {
                    let row = heading_row(ui, "\u{e19a}", "Mới cập nhật");
                    if circle(
                        ui,
                        row.right_center() - vec2(18., 0.),
                        "\u{e13a}",
                        "Mở danh mục",
                    ) {
                        self.navigate(Tab::Latest);
                    }
                    self.grid(
                        ui,
                        Content::Cards(&feed.updates),
                        cols.regular,
                        Section::Updates,
                    );
                }
            } else if self.m.search.is_none() && self.m.tab == Tab::History {
                self.history_ui(ui, cols.regular);
            } else if self.m.search.is_none() && self.m.tab == Tab::Library {
                self.library_ui(ui, cols.regular);
            } else if self.m.search.is_none() && self.m.tab == Tab::Discover {
                self.discover_ui(ui, cols.regular);
            } else {
                let (ico, title) = if self.m.search.is_some() {
                    ("\u{e30c}", "Kết quả tìm kiếm")
                } else if self.m.tab == Tab::Trending {
                    (
                        "\u{e624}",
                        if self.m.provider == "animehay" {
                            "Điểm cao nhất"
                        } else {
                            "Thịnh hành"
                        },
                    )
                } else {
                    ("\u{e464}", "Danh mục")
                };
                let header = heading_row(ui, ico, title);
                let (slot, page) = self.m.current();
                let next = page.next;
                let cards = page.cards.clone();
                if self.m.search.is_none() {
                    let pos = header.right_center() - vec2(18., 0.);
                    ui.painter().text(
                        pos - vec2(77., 0.),
                        Align2::CENTER_CENTER,
                        format!("Trang {}", self.m.page),
                        bold(14.),
                        TEXT,
                    );
                    let prev = self.m.page > 1
                        && circle(ui, pos - vec2(154., 0.), "\u{e138}", "Trang trước");
                    if prev || (next.is_some() && circle(ui, pos, "\u{e13a}", "Trang sau")) {
                        self.m.page = if prev {
                            self.m.page - 1
                        } else {
                            next.unwrap_or(self.m.page)
                        };
                        self.m.results = Page::default();
                        if self.m.page > 1 {
                            self.send(Action::Catalog(self.m.listing(), self.m.page));
                        }
                        self.scroll_reset = true;
                        return;
                    }
                }
                if self.m.busy(slot) {
                    self.grid(ui, Content::Loading(3), cols.regular, Section::Catalog);
                } else if let Some(err) = self.m.errors.get(&slot) {
                    ui.colored_label(ROSE, err);
                    if ui.button("Thử lại").clicked() {
                        if self.m.search.is_some() {
                            self.search()
                        } else {
                            self.send(Action::Catalog(self.m.listing(), self.m.page))
                        }
                    }
                } else if cards.is_empty() {
                    empty(ui, "Không tìm thấy phim.");
                } else {
                    self.grid(ui, Content::Cards(&cards), cols.regular, Section::Catalog);
                }
            }
            ui.add_space(30.);
        });
    }
    pub(crate) fn catalog_grid(&mut self, ui: &mut Ui, cards: &[Card], columns: usize) {
        self.grid(ui, Content::Cards(cards), columns, Section::Catalog);
    }
    pub(crate) fn catalog_loading(&mut self, ui: &mut Ui, columns: usize) {
        self.grid(ui, Content::Loading(2), columns, Section::Catalog);
    }
    fn grid(&mut self, ui: &mut Ui, content: Content<'_>, columns: usize, section: Section) {
        let (cards, rows) = match content {
            Content::Cards(cards) => (Some(cards), cards.len().div_ceil(columns)),
            Content::Loading(rows) => (None, rows),
        };
        if rows == 0 {
            return;
        }
        let gap = if columns >= 6 { 16. } else { 15. };
        let width = (ui.available_width() - gap * (columns - 1) as f32 - 8.) / columns as f32;
        let image_height = width * 7. / 5.;
        let title_size = match section {
            Section::Resume => 14.,
            Section::Featured => 18.5,
            _ => 16.,
        };
        let title_font = bold(title_size);
        let title_height = ui.painter().fonts_mut(|f| f.row_height(&title_font)) * 2.;
        let row_height = image_height + title_height + 48.;
        let age = elapsed(
            ui.ctx(),
            ui.scope_id().with(section),
            Id::unique((
                &self.m.provider,
                self.m.tab,
                self.m.page,
                &self.m.search,
                cards.map(|items| &items[0].id),
            )),
        );
        for row in 0..rows {
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::hover());
            for i in 0..columns {
                let art = Rect::from_min_size(
                    area.min + vec2((gap + width) * i as f32 + 4., 4.),
                    vec2(width, image_height),
                );
                let Some(cards) = cards else {
                    if ui.is_rect_visible(art) {
                        bone(ui, art, self.reduced);
                        let at = art.left_bottom() + vec2(0., 12.);
                        bone(
                            ui,
                            Rect::from_min_size(
                                at,
                                vec2(width * (0.62 + 0.09 * (i % 3) as f32), 13.),
                            ),
                            self.reduced,
                        );
                        bone(
                            ui,
                            Rect::from_min_size(
                                at + vec2(0., title_height),
                                vec2(width * 0.33, 9.),
                            ),
                            self.reduced,
                        );
                    }
                    continue;
                };
                let Some(card) = cards.get(row * columns + i) else {
                    break;
                };
                let rect = Rect::from_min_max(
                    art.min,
                    art.max + vec2(0., row_height - image_height - 18.),
                );
                let index = row * columns + i;
                let r = hit(ui, rect, (section, index, &card.id), &card.title);
                if r.gained_focus() {
                    r.scroll_to_me(None);
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let t = hover(ui, &r, self.reduced);
                let enter = if self.reduced {
                    1.
                } else {
                    let delay = i as f32 * 0.022 + row.min(3) as f32 * 0.036;
                    ease_out(((age - delay) / 0.32).clamp(0., 1.))
                };
                if enter < 1. {
                    ui.ctx().request_repaint();
                }
                let opacity = ui.opacity();
                ui.set_opacity(opacity * enter);
                let lift = if self.reduced {
                    0.
                } else {
                    (1. - enter) * 14. - 3. * t
                };
                let art = art.translate(vec2(0., lift));
                self.art(ui, art, card, t);
                let p = ui.painter();
                let at = art.left_bottom() + vec2(0., 8.);
                short_text(
                    p,
                    at,
                    width,
                    &card.title,
                    title_font.clone(),
                    TEXT.lerp_to_gamma(ROSE, t),
                    2,
                );
                short_text(
                    p,
                    at + vec2(0., title_height + 2.),
                    width,
                    &card.meta,
                    FontId::proportional(13.5),
                    if section == Section::Resume {
                        ROSE
                    } else {
                        MUTED
                    },
                    1,
                );
                ui.set_opacity(opacity);
                focus(ui, art, &r);
                let id = r.id;
                if r.on_hover_text(&card.title).clicked() {
                    let resume = if section == Section::History {
                        let Some((provider, item)) = self.m.all_history.get(index).cloned() else {
                            continue;
                        };
                        if provider != self.m.provider {
                            self.change_provider(provider);
                        }
                        Some(item.episode_id).filter(|id| !id.is_empty())
                    } else if section == Section::Library {
                        self.m
                            .library
                            .as_ref()
                            .and_then(|p| p.items.get(index))
                            .and_then(|item| {
                                (!item.episode_id.is_empty()).then(|| item.episode_id.clone())
                            })
                    } else if section == Section::Resume {
                        self.m
                            .history
                            .iter()
                            .find(|h| h.card.id == card.id)
                            .map(|h| h.episode_id.clone())
                            .filter(|id| !id.is_empty())
                    } else {
                        None
                    };
                    self.open_title(card.clone(), resume, id);
                    return;
                }
            }
        }
        ui.add_space(9.);
    }

    pub(super) fn art(&mut self, ui: &Ui, area: Rect, card: &Card, t: f32) {
        let seed = card
            .id
            .bytes()
            .fold(17u32, |v, c| v.wrapping_mul(31).wrapping_add(c as u32));
        let tint = Color32::from_rgb(
            49 + (seed % 36) as u8,
            38 + ((seed / 37) % 24) as u8,
            69 + ((seed / 81) % 32) as u8,
        );
        let texture = self.posters.get(&card.image);
        let pending = texture.is_none() && self.posters.pending(&card.image);
        let reveal = if self.reduced || (!pending && texture.is_none()) {
            1.
        } else {
            ui.ctx().animate_bool_with_time(
                ui.scope_id().with(("poster", &card.id)),
                !pending,
                0.16,
            )
        };
        let p = ui.painter();
        p.rect_filled(area, 12, tint);
        if pending || reveal < 1. {
            bone(ui, area, self.reduced);
        }
        let center = area.center();
        if let Some(tex) = texture {
            let mut poster = p.clone();
            poster.multiply_opacity(reveal);
            let p = &poster;
            let zoom = if self.reduced { 1. } else { 1. + t * 0.045 };
            let (rect, uv) = fit_art(area, tex.resolution(), zoom);
            if rect != area {
                if let Some(bg) = self.posters.backdrop(&card.image) {
                    p.add(egui_image(
                        bg.id(),
                        area,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        12,
                    ));
                }
                if self.show_patterns {
                    facets(p, area.shrink(4.), seed, 1.8);
                }
            }
            p.add(egui_image(
                tex.id(),
                rect,
                uv,
                if rect == area { 12 } else { 2 },
            ));
        } else if !pending {
            if self.show_patterns {
                facets(p, area.shrink(4.), seed, 2.);
            }
            glyph(p, center, "\u{e792}", 36., Color32::from_white_alpha(135));
        }
        if t > 0.01 {
            p.rect_filled(area, 12, Color32::from_black_alpha((66. * t) as u8));
            p.rect_stroke(area, 12, Stroke::new(t * 2.75, PINK), StrokeKind::Outside);
            let c = center + vec2(0., 6. * (1. - t));
            p.circle_filled(c, 22. * t, PINK);
            if t > 0.5 {
                glyph(p, c, "\u{e3d0}", 22., INK.gamma_multiply(2. * t - 1.));
            }
        }
    }
}
fn heading_row(ui: &mut Ui, icon: &str, title: &str) -> Rect {
    let (h, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.), Sense::hover());
    let at = h.left_top() + vec2(17., 18.);
    glyph(ui.painter(), at, icon, 27., ROSE);
    ui.painter().text(
        at + vec2(23., 0.),
        Align2::LEFT_CENTER,
        title,
        bold(24.),
        TEXT,
    );
    h.shrink2(vec2(4., 0.)).translate(vec2(0., -7.))
}
pub(super) fn loading(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        // A spinner keeps the entire poster grid redrawing while waiting for
        // network I/O. The worker wakes the UI when a response arrives.
        let (area, _) = ui.allocate_exact_size(vec2(18., 18.), Sense::hover());
        ui.painter()
            .circle_stroke(area.center(), 7., Stroke::new(1.5, PINK));
        ui.painter().circle_filled(area.center(), 3., ROSE);
        ui.label(text);
    });
    ui.add_space(14.);
}
fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(22.);
    ui.label(RichText::new(text).color(MUTED).size(16.));
}

pub(super) fn bone(ui: &Ui, r: Rect, reduced: bool) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let p = ui.painter();
    let rounding = if r.height() > 40. { 12 } else { 5 };
    p.rect_filled(r, rounding, Color32::from_rgb(53, 46, 65));
    if reduced {
        return;
    }
    let time = ui.input(|i| i.time) as f32;
    let phase = (time * 0.64 - r.left() * 0.00034 - r.top() * 0.00021).rem_euclid(1.);
    let pulse = (phase * std::f32::consts::TAU).cos() * 0.5 + 0.5;
    p.rect_filled(
        r,
        rounding,
        Color32::from_rgba_unmultiplied(232, 194, 232, (pulse * 25.) as u8),
    );
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_recommendations_does_not_restart_updates() {
        let ctx = Context::default();
        let recommendations = Id::unique(Section::Recommendations);
        let updates = Id::unique(Section::Updates);
        let first = Id::unique("first");
        let second = Id::unique("second");
        let frame = |time: f64, group| {
            let mut ages = (0., 0.);
            let input = RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ages = (
                    elapsed(ui.ctx(), recommendations, group),
                    elapsed(ui.ctx(), updates, second),
                );
            });
            output.textures_delta.clear();
            ages
        };
        assert_eq!(frame(0., first), (0., 0.));
        assert_eq!(frame(1., first), (1., 1.));
        assert_eq!(frame(2., second), (0., 2.));
    }
}
