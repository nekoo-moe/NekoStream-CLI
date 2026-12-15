use super::*;
use crate::{
    library::{self, FollowOp},
    protocol::Action,
};

impl App {
    pub(super) fn follow_ui(&mut self, ui: &mut Ui) {
        if self.m.account.is_none() {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            if action_button(ui, area, "Đăng nhập để theo dõi", false, true) {
                self.open_account();
            }
            return;
        }
        if self.m.busy(Slot::Follow) {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            browse::bone(ui, area, self.reduced);
            return;
        }
        let id = self.m.title.as_ref().unwrap().card.id.clone();
        if let Some(err) = self.m.errors.get(&Slot::Follow) {
            ui.colored_label(ROSE, err);
        }
        let Some(state) = self.m.follow.as_ref() else {
            if ui.button("Kiểm tra theo dõi").clicked() {
                self.send(Action::Follow(id, FollowOp::Check));
            }
            return;
        };
        let statuses = library::statuses(&self.m.provider);
        let mut op = None;
        let mut confirmed = false;
        let following = state.following;
        let current = state.memberships.first().map(String::as_str);
        let mixed = state.memberships.len() > 1;
        if mixed {
            let names = statuses
                .iter()
                .filter(|s| state.memberships.iter().any(|k| k == s.0))
                .map(|s| s.1)
                .collect::<Vec<_>>()
                .join(" · ");
            ui.colored_label(ROSE, names);
            ui.label("Chọn một danh sách sẽ thay thế các trạng thái hiện tại. Bỏ theo dõi sẽ xóa khỏi tất cả danh sách.");
        }
        let selected = current
            .and_then(|k| statuses.iter().find(|s| s.0 == k))
            .map(|s| s.1)
            .unwrap_or(if following {
                "Đang theo dõi"
            } else {
                "Chọn danh sách"
            });
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 36.;
            let width = if statuses.is_empty() {
                ui.available_width() - 56.
            } else {
                132.
            };
            let (area, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
            if action_button(
                ui,
                area,
                if following {
                    "Bỏ theo dõi"
                } else {
                    "Theo dõi"
                },
                false,
                true,
            ) {
                op = Some(if following {
                    FollowOp::Remove
                } else {
                    FollowOp::Add
                });
            }
            if !statuses.is_empty() {
                ComboBox::from_id_salt("membership")
                    .width(ui.available_width() - 56.)
                    .truncate()
                    .selected_text(if mixed {
                        "Chuyển danh sách"
                    } else {
                        selected
                    })
                    .show_ui(ui, |ui| {
                        for &(key, label) in statuses {
                            if ui
                                .selectable_label(state.memberships.iter().any(|k| k == key), label)
                                .clicked()
                                && (mixed || current != Some(key))
                            {
                                op = Some(FollowOp::Status(key.into()));
                            }
                        }
                    });
            }
            ui.menu_button("•••", |ui| {
                if ui.button("Kiểm tra lại trạng thái").clicked() {
                    op = Some(FollowOp::Check);
                    ui.close();
                }
                ui.separator();
                if ui
                    .button(if following {
                        "Xem trước bỏ theo dõi"
                    } else {
                        "Xem trước theo dõi"
                    })
                    .clicked()
                {
                    op = Some(FollowOp::Preview(Box::new(if following {
                        FollowOp::Remove
                    } else {
                        FollowOp::Add
                    })));
                    ui.close();
                }
                for &(key, label) in statuses {
                    if ui.button(format!("Xem trước · {label}")).clicked() {
                        op = Some(FollowOp::Preview(Box::new(FollowOp::Status(key.into()))));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Kiểm tra và xem trước");
        });
        if let Some(target) = &self.m.preview
            && let Some(change) = state.preview
        {
            if change {
                let label = match target {
                    FollowOp::Remove => "Bỏ theo dõi",
                    FollowOp::Status(key) => statuses
                        .iter()
                        .find(|s| s.0 == key)
                        .map_or("Theo dõi", |s| s.1),
                    _ => "Theo dõi",
                };
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(MUTED, format!("Xem trước · {label}"));
                    if ui.button("Áp dụng").clicked() {
                        confirmed = true;
                        op = Some(target.clone());
                    }
                });
            } else {
                ui.colored_label(MUTED, "Xem trước · Trạng thái đã khớp.");
            }
        }
        if let Some(op) = op {
            let op = if mixed && matches!(op, FollowOp::Remove | FollowOp::Status(_)) && !confirmed
            {
                FollowOp::Preview(Box::new(op))
            } else {
                op
            };
            self.send(Action::Follow(id, op));
        }
    }
}
