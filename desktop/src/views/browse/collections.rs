use super::*;
use crate::library;

fn button(ui: &mut Ui, width: f32, text: &str, active: bool) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
    action_button(ui, area, text, active, true)
}

impl App {
    pub(super) fn history_ui(&mut self, ui: &mut Ui, cols: usize) {
        let source = source_name(&self.m.provider);
        heading_row(ui, "\u{e1a0}", "Lịch sử");
        let label = if self.m.provider == "animetvn" {
            "Trình duyệt AnimeTVN".to_owned()
        } else {
            format!("Tài khoản {source}")
        };
        ui.horizontal(|ui| {
            if button(ui, 210., &label, !self.m.local_only) {
                self.navigate(Tab::History);
            }
            if button(ui, 132., "Trên máy", self.m.local_only) {
                self.local_history();
            }
        });
        ui.add_space(14.);
        if self.m.local_only {
            self.local_grid(ui, cols);
        } else {
            self.provider_grid(ui, cols);
        }
    }

    fn local_history(&mut self) {
        self.navigate(Tab::History);
        self.m.local_only = true;
        self.m.forget(Slot::Library);
        self.m.library = None;
    }

    fn local_grid(&mut self, ui: &mut Ui, cols: usize) {
        let source = source_name(&self.m.provider);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.,10.);
            ui.spacing_mut().interact_size.y = 36.;
            ui.horizontal(|ui| {
                if button(ui,145.,"Tất cả nguồn",!self.m.history_current) {
                    self.m.history_current = false;
                }
                if button(ui,145.,source,self.m.history_current) {
                    self.m.history_current = true;
                }
                if ui.button("Làm mới").clicked() {
                    self.send(Action::Bootstrap);
                }
                if !self.m.all_history.is_empty() && !self.m.confirm_clear && !self.m.busy(Slot::ClearHistory) {
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                        if ui.button("Xóa toàn bộ…").clicked() {
                            self.m.confirm_clear=true;
                        }
                    });
                }
            });
            if self.m.confirm_clear {
                let warning = "CLI và desktop dùng chung lịch sử này. Lịch sử trên tài khoản và trình duyệt vẫn được giữ lại.";
                Frame::new().fill(PANEL).inner_margin(16).corner_radius(12).show(ui,|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Xóa lịch sử của tất cả nguồn trên máy này?").font(bold(18.)));
                    ui.colored_label(MUTED,warning);
                    ui.horizontal(|ui| {
                        if button(ui,110.,"Hủy",false) {
                            self.m.confirm_clear=false;
                        }
                        if button(ui,180.,"Xóa lịch sử máy",true) {
                            self.m.confirm_clear=false;
                            self.send(Action::ClearHistory);
                        }
                    });
                });
            }
            if let Some(error)=self.m.errors.get(&Slot::ClearHistory) {
                ui.colored_label(ROSE,error);
            }
        });
        ui.add_space(16.);
        if self.m.busy(Slot::ClearHistory)
            || self.m.busy(Slot::Bootstrap) && self.m.all_history.is_empty()
        {
            self.catalog_loading(ui, cols);
            return;
        }
        let (cards, section): (Vec<_>, _) = if self.m.history_current {
            (
                self.m
                    .history
                    .iter()
                    .map(|item| item.card.clone())
                    .collect(),
                Section::Resume,
            )
        } else {
            (
                self.m
                    .all_history
                    .iter()
                    .map(|(provider, item)| {
                        let mut card = item.card.clone();
                        card.meta = [source_name(provider), &card.meta]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · ");
                        card
                    })
                    .collect(),
                Section::History,
            )
        };
        if cards.is_empty() {
            empty(
                ui,
                if self.m.history_current {
                    "Chưa xem phim nào từ nguồn này trên máy."
                } else {
                    "Các tập đã xem trên desktop và CLI sẽ xuất hiện ở đây."
                },
            );
        } else {
            self.grid(ui, Content::Cards(&cards), cols, section);
        }
    }

    pub(super) fn library_ui(&mut self, ui: &mut Ui, cols: usize) {
        let provider = source_name(&self.m.provider);
        let header = heading_row(ui, "\u{e2f0}", &format!("Thư viện · {provider}"));
        let area = Rect::from_center_size(header.right_center() - vec2(83., 0.), vec2(166., 36.));
        if action_button(ui, area, "Lịch sử trên máy", false, true) {
            self.local_history();
            return;
        }
        let lists = library::lists(&self.m.provider);
        let mut selected = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(8., 8.);
            ui.horizontal_wrapped(|ui| {
                for &(kind, label) in lists {
                    let width = ui
                        .painter()
                        .layout_no_wrap(label.into(), bold(15.), TEXT)
                        .size()
                        .x
                        + 30.;
                    if button(ui, width, label, self.m.list_kind == kind) {
                        selected = Some(kind);
                    }
                }
            });
        });
        if let Some(kind) = selected {
            self.select_list(kind);
            return;
        }
        ui.add_space(18.);
        self.provider_grid(ui, cols);
    }

    fn local_fallback(&mut self, ui: &mut Ui, cols: usize) {
        if self.m.list_page > 1
            || self.m.all_history.is_empty()
            || self.m.list_key() == "notifications"
        {
            return;
        }
        ui.add_space(18.);
        heading_row(ui, "\u{e1a0}", "Đã xem trên máy");
        let cards = self
            .m
            .all_history
            .iter()
            .map(|(provider, item)| {
                let mut card = item.card.clone();
                card.meta = format!("{}  ·  {}", source_name(provider), card.meta);
                card
            })
            .collect::<Vec<_>>();
        self.grid(ui, Content::Cards(&cards), cols, Section::History);
    }

    fn provider_grid(&mut self, ui: &mut Ui, cols: usize) {
        let provider = source_name(&self.m.provider);
        let guest = library::guest_list(&self.m.provider, self.m.list_key());
        if !guest && self.m.account.is_none() {
            if self.m.busy(Slot::Bootstrap) {
                self.catalog_loading(ui, cols);
                return;
            }
            let heading = if self.m.profile_expired {
                "Phiên đăng nhập đã hết hạn"
            } else {
                "Kết nối tài khoản"
            };
            let hint = format!(
                "Đăng nhập {provider} để xem danh sách này. Phiên được dùng chung với CLI trên máy này."
            );
            Frame::new()
                .fill(PANEL)
                .corner_radius(14)
                .inner_margin(22)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(heading).font(bold(21.)));
                    ui.add_space(6.);
                    ui.colored_label(MUTED, hint);
                    ui.add_space(16.);
                    if button(ui, 170., "Mở tài khoản", true) {
                        self.open_account();
                    }
                });
            self.local_fallback(ui, cols);
            return;
        }
        let busy = self.m.busy(Slot::Library) || self.m.busy(Slot::Bootstrap);
        let next = self.m.library.as_ref().and_then(|page| page.next);
        let mut load = false;
        ui.add_enabled_ui(!busy, |ui| {
            ui.spacing_mut().interact_size.y = 32.;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Làm mới").clicked() {
                    load = true;
                }
                if ui
                    .checkbox(&mut self.m.list_all, "Tất cả trang")
                    .on_hover_text("Dùng giới hạn tải của nguồn, tối đa 100 trang.")
                    .changed()
                {
                    self.m.list_page = 1;
                    load = true;
                }
                if !self.m.list_all {
                    if ui
                        .add_enabled(self.m.list_page > 1, Button::new("Trước"))
                        .clicked()
                    {
                        self.m.list_page -= 1;
                        load = true;
                    }
                    let mut target = self.m.list_page;
                    let page = ui.add(
                        DragValue::new(&mut target)
                            .prefix("Trang ")
                            .range(1..=u32::MAX - 1),
                    );
                    if page.changed() {
                        self.m.list_page = target;
                    }
                    if page.drag_stopped() || page.lost_focus() {
                        load = true;
                    }
                    if ui.add_enabled(next.is_some(), Button::new("Sau")).clicked()
                        && let Some(page) = next
                    {
                        self.m.list_page = page;
                        load = true;
                    }
                }
                if let Some(page) = &self.m.library {
                    ui.colored_label(MUTED, format!("{} mục", page.items.len()));
                }
            });
        });
        if load && let Some(action) = self.m.library_action() {
            self.send(action);
            self.scroll_reset = true;
            return;
        }
        ui.add_space(12.);
        if busy {
            self.catalog_loading(ui, cols);
            return;
        }
        if let Some(error) = self.m.errors.get(&Slot::Library) {
            ui.colored_label(ROSE, error);
            self.local_fallback(ui, cols);
            return;
        }
        let Some(page) = self.m.library.as_ref() else {
            return;
        };
        if page.items.is_empty() {
            empty(ui, "Danh sách này chưa có nội dung.");
            self.local_fallback(ui, cols);
            return;
        }
        if self.m.list_key() == "notifications" {
            let mut selected = None;
            for (i, item) in page.items.iter().enumerate() {
                let row = Frame::new()
                    .fill(PANEL)
                    .corner_radius(12)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&item.card.title).font(bold(17.)));
                        if !item.card.meta.is_empty() {
                            ui.add_space(5.);
                            ui.colored_label(MUTED, &item.card.meta);
                        }
                    });
                if !item.card.id.is_empty() {
                    let r = hit(ui, row.response.rect, ("notification", i), &item.card.title);
                    focus(ui, row.response.rect, &r);
                    if r.clicked() {
                        selected = Some((item.clone(), r.id));
                    }
                }
                ui.add_space(9.);
            }
            if let Some((item, focus)) = selected {
                self.open_title(
                    item.card,
                    Some(item.episode_id).filter(|id| !id.is_empty()),
                    focus,
                );
            }
        } else {
            let cards = page
                .items
                .iter()
                .map(|item| item.card.clone())
                .collect::<Vec<_>>();
            self.grid(ui, Content::Cards(&cards), cols, Section::Library);
        }
    }
}

#[test]
fn collections_fit_minimum_window_for_every_provider() {
    let temp = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut app = App::init(&ctx, nekostream::storage::Storage::new(temp.path().into()));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
    let item = HistoryItem {
        card: Card {
            id: "same".into(),
            title: "Tập đặc biệt".into(),
            ..Default::default()
        },
        episode_id: "ova".into(),
    };
    for provider in ProviderClient::SUPPORTED {
        app.m.switch(provider.to_owned());
        app.m.all_history = vec![(provider.to_owned(), item.clone())];
        app.m.history = vec![item.clone()];
        for mode in 0..6 {
            app.m.tab = if mode < 3 { Tab::History } else { Tab::Library };
            app.m.local_only = mode < 3;
            app.m.confirm_clear = mode == 2;
            app.m.history_current = mode == 1;
            app.m.account = (mode > 3).then(|| "Mai".into());
            if mode == 5 {
                app.m.list_kind = "notifications";
            }
            app.m.library = Some(library::LibraryPage {
                items: vec![item.clone()],
                next: Some(2),
            });
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| {
                    let body = app.shell(ui, screen);
                    let mut ui = child(ui, body, "collections");
                    if mode < 3 {
                        app.history_ui(&mut ui, 3);
                    } else {
                        app.library_ui(&mut ui, 3);
                    }
                    assert!(
                        ui.min_rect().right() <= body.right() + 1.,
                        "{provider} {mode} {:?} {body:?}",
                        ui.min_rect()
                    );
                },
            );
            output.textures_delta.clear();
        }
    }
}
