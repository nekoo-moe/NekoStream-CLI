use super::{Explorer, Mode, Results};
use crate::{app::App, model::Slot, protocol::Action, theme::*};
use eframe::egui::*;
use std::{sync::atomic::Ordering, time::Duration};

impl App {
    pub(crate) fn discover_ui(&mut self, ui: &mut Ui, columns: usize) {
        let busy = self.m.busy(Slot::Discover);
        let state = &mut self.m.explorer;
        let mut refresh = false;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(8., 10.);
            ui.spacing_mut().interact_size.y = 34.;
            ui.horizontal(|ui| {
                ui.heading(RichText::new("Duyệt phim").font(bold(25.)));
                if state.mode != Mode::Export {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        refresh = ui.add_enabled(!busy, Button::new("Làm mới")).clicked();
                    });
                }
            });
            ui.add_enabled_ui(!(busy && state.mode == Mode::Export), |ui| {
                let old = state.mode;
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (Mode::Genres, "Thể loại"),
                        (Mode::Schedule, "Lịch chiếu"),
                        (Mode::Catalog, "Danh mục"),
                        (Mode::Home, "Trang nguồn"),
                        (Mode::Export, "Xuất dữ liệu"),
                    ] {
                        if mode == Mode::Schedule && self.m.provider == "anime47" {
                            continue;
                        }
                        let (rect, _) = ui.allocate_exact_size(vec2(113., 36.), Sense::hover());
                        if action_button(ui, rect, label, state.mode == mode, true) {
                            state.mode = mode;
                        }
                    }
                });
                if old != state.mode {
                    state.genre = None;
                    state.goto(1);
                    refresh = true;
                }
                if self.m.provider == "anime47" {
                    ui.colored_label(
                        MUTED,
                        "Anime47 chỉ cung cấp lịch chiếu trong thông tin từng phim.",
                    );
                }
                match state.mode {
                    Mode::Catalog | Mode::Home => {
                        if sections(ui, &self.m.provider, &mut state.section) {
                            state.goto(1);
                            refresh = true;
                        }
                    }
                    Mode::Genres => {
                        if let Some((_, name)) = &state.genre {
                            let back = ui
                                .horizontal_wrapped(|ui| {
                                    let back = ui.button("Tất cả thể loại").clicked();
                                    ui.label(RichText::new(name).font(bold(18.)).color(ROSE));
                                    back
                                })
                                .inner;
                            if back {
                                state.genre = None;
                                state.goto(1);
                                refresh = true;
                            }
                        } else {
                            ui.horizontal(|ui| {
                                let input = ui.add(
                                    TextEdit::singleline(&mut state.genre_id)
                                        .desired_width(210.)
                                        .hint_text("Nhập mã thể loại…"),
                                );
                                let id = state.genre_id.trim();
                                let valid = super::valid_genre(id);
                                if ui.add_enabled(valid, Button::new("Mở thể loại")).clicked()
                                    || (valid
                                        && input.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter)))
                                {
                                    state.genre = Some((id.to_owned(), id.to_owned()));
                                    state.goto(1);
                                    refresh = true;
                                }
                            });
                        }
                    }
                    _ => {}
                }
            });
        });
        ui.add_space(14.);
        if refresh {
            self.refresh_discovery();
            return;
        }
        if state.mode == Mode::Export {
            self.export_ui(ui, busy);
            return;
        }
        if busy {
            self.catalog_loading(ui, columns);
            return;
        }
        if let Some(message) = self.m.errors.get(&Slot::Discover) {
            ui.colored_label(ROSE, message);
            ui.add_space(8.);
            let retry = ui
                .horizontal(|ui| {
                    if state.page > 1 && ui.button("Về trang trước").clicked() {
                        state.goto(state.page - 1);
                        return true;
                    }
                    ui.button("Thử lại").clicked()
                })
                .inner;
            if retry {
                self.refresh_discovery();
            }
            return;
        }
        let Some(data) = &self.m.discovered else {
            self.refresh_discovery();
            return;
        };
        let cards = match state.mode {
            Mode::Genres if state.genre.is_none() => {
                if data.genres.is_empty() {
                    ui.colored_label(MUTED, "Nguồn này chưa công bố thể loại.");
                } else if let Some(index) = genre_grid(ui, data, self.show_patterns) {
                    state.genre = Some(data.genres[index].clone());
                    state.goto(1);
                    self.refresh_discovery();
                }
                return;
            }
            Mode::Schedule => {
                if data.schedule.is_empty() {
                    ui.colored_label(MUTED, "Nguồn này chưa công bố lịch chiếu tuần.");
                    return;
                }
                state.day = state.day.min(data.schedule.len() - 1);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8., 8.);
                    ui.spacing_mut().interact_size.y = 32.;
                    for (index, (day, _)) in data.schedule.iter().enumerate() {
                        ui.selectable_value(&mut state.day, index, day);
                    }
                });
                ui.add_space(16.);
                &data.schedule[state.day].1
            }
            _ => {
                if pagination(ui, state, data) {
                    self.refresh_discovery();
                    return;
                }
                ui.add_space(12.);
                &data.cards
            }
        };
        if cards.is_empty() {
            let message = if state.mode == Mode::Schedule {
                "Chưa có phim lên lịch cho ngày này."
            } else {
                "Không có phim ở trang này."
            };
            ui.colored_label(MUTED, message);
        } else {
            self.catalog_grid(ui, &cards.clone(), columns);
        }
    }

    fn refresh_discovery(&mut self) {
        self.scroll_reset = true;
        self.m.discovered = None;
        self.send(Action::Discover(self.m.explorer.current()));
    }

    fn export_ui(&mut self, ui: &mut Ui, busy: bool) {
        ui.spacing_mut().item_spacing = vec2(10., 12.);
        ui.spacing_mut().interact_size.y = 32.;
        let cfg = &mut self.m.explorer.export;
        ui.label(RichText::new("Xuất danh mục").font(bold(20.)));
        ui.colored_label(
            MUTED,
            "Mỗi lần xuất tạo một tệp mới. Phim trùng mã trong cùng tệp chỉ được ghi một lần.",
        );
        let mut changed = false;
        ui.add_enabled_ui(!busy, |ui| {
            changed = sections(ui, &self.m.provider, &mut cfg.section);
            ui.horizontal_wrapped(|ui| {
                ui.label("Từ trang");
                ui.add(DragValue::new(&mut cfg.start).range(1..=u32::MAX - 1000));
                ui.label("Tối đa");
                ui.add(
                    DragValue::new(&mut cfg.max_pages)
                        .range(1..=1000)
                        .suffix(" trang"),
                );
                ui.label("Tải song song");
                ui.add(
                    DragValue::new(&mut cfg.concurrency)
                        .range(1..=4)
                        .speed(0.05),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Định dạng");
                ui.selectable_value(&mut cfg.jsonl, true, "JSONL");
                ui.selectable_value(&mut cfg.jsonl, false, "JSON");
            });
        });
        if changed {
            self.m.discovered = None;
        }
        if cfg!(feature = "demo") {
            ui.colored_label(MUTED, "Bản mẫu ngoại tuyến không ghi tệp.");
            return;
        }
        if busy {
            let pages = cfg.progress.load(Ordering::Relaxed);
            ui.add(
                ProgressBar::new(pages as f32 / cfg.max_pages as f32)
                    .desired_width(380.)
                    .fill(PINK)
                    .text(format!("Đã ghi {pages} / {} trang", cfg.max_pages)),
            );
            ui.ctx().request_repaint_after(Duration::from_millis(250));
            if ui
                .add_enabled(
                    !cfg.cancel.is_cancelled(),
                    Button::new("Dừng và giữ phần đã tải"),
                )
                .clicked()
            {
                cfg.cancel.cancel();
            }
            return;
        }
        ui.colored_label(
            MUTED,
            format!(
                "Lưu tại {}",
                self.store.data_dir().join("exports").display()
            ),
        );
        let (rect, _) = ui.allocate_exact_size(vec2(176., 40.), Sense::hover());
        if action_button_with_pattern(ui, rect, "Xuất danh mục", true, true, self.show_patterns)
        {
            self.m.discovered = None;
            let query = self.m.explorer.begin_export();
            self.send(Action::Discover(query));
            return;
        }
        if let Some(message) = self.m.errors.get(&Slot::Discover) {
            ui.colored_label(ROSE, message);
        } else if let Some(report) = self.m.discovered.as_ref().and_then(|r| r.report.as_ref()) {
            let status = if report.partial {
                "Đã dừng"
            } else {
                "Đã xuất"
            };
            ui.colored_label(
                ROSE,
                format!("{status} · {} trang · {} phim", report.pages, report.count),
            );
            ui.label(report.path.display().to_string());
            if report.partial && !cfg.cancel.is_cancelled() {
                ui.colored_label(
                    MUTED,
                    "Không tải được trang tiếp theo. Bạn có thể thử lại từ trang đó.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Sao chép đường dẫn").clicked() {
                    ui.ctx().copy_text(report.path.display().to_string());
                }
                if let Some(next) = report.next
                    && ui.button(format!("Đặt trang bắt đầu là {next}")).clicked()
                {
                    cfg.start = next;
                }
            });
        }
    }
}

fn sections(ui: &mut Ui, provider: &str, selected: &mut &'static str) -> bool {
    let previous = *selected;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(selected, "latest", "Mới cập nhật");
        if provider == "animehay" {
            ui.selectable_value(selected, "trending", "Điểm cao nhất");
            ui.colored_label(MUTED, "AnimeHay chưa cung cấp mục Sắp chiếu.");
        } else {
            ui.selectable_value(selected, "trending", "Thịnh hành");
            ui.selectable_value(selected, "upcoming", "Sắp chiếu");
        }
    });
    *selected != previous
}

fn genre_grid(ui: &mut Ui, results: &Results, patterns: bool) -> Option<usize> {
    let gap = 10.;
    let cols = ((ui.available_width() + gap) / 182.).floor().max(1.) as usize;
    let width = (ui.available_width() + gap) / cols as f32 - gap;
    for (idx, genres) in results.genres.chunks(cols).enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.), Sense::hover());
        for (col, (id, label)) in genres.iter().enumerate() {
            let rect = Rect::from_min_size(
                row.min + vec2((width + gap) * col as f32, 0.),
                vec2(width, 50.),
            );
            let mut cell = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
            if action_button_with_pattern(&mut cell, rect, label, false, true, patterns) {
                return Some(idx * cols + col);
            }
        }
    }
    None
}

fn pagination(ui: &mut Ui, state: &mut Explorer, data: &Results) -> bool {
    let mut target = state.page;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 32.;
        ui.spacing_mut().item_spacing = vec2(10., 8.);
        if ui
            .add_enabled(state.page > 1, Button::new("Trang trước"))
            .clicked()
        {
            target -= 1;
        }
        let mut summary = format!("Trang {}", state.page);
        if let Some(total) = data.total_pages {
            summary.push_str(&format!(" / {total}"));
        }
        if let Some(n) = data.total_items {
            summary.push_str(&format!(" · {n} phim"));
        }
        ui.label(RichText::new(summary).font(bold(15.)));
        if ui
            .add_enabled(data.next.is_some(), Button::new("Trang sau"))
            .clicked()
            && let Some(next) = data.next
        {
            target = next;
        }
        let last = data.total_pages.unwrap_or(u32::MAX - 1).max(1);
        ui.add(DragValue::new(&mut state.jump).range(1..=last));
        if ui
            .add_enabled(state.jump != state.page, Button::new("Đến trang"))
            .clicked()
        {
            target = state.jump;
        }
    });
    if target == state.page {
        return false;
    }
    state.goto(target);
    true
}
