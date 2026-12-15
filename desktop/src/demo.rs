//! Offline interaction preview. Included only in builds made with --features demo.
use crate::{
    library::{self, FollowOp, FollowState, LibraryPage},
    movie::{Info, Stream},
    protocol::*,
};
use nekostream::provider::ProviderClient;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
};

const NAMES: [&str; 24] = [
    "Hành trình mùa hạ",
    "Mùa tuyết cuối cùng",
    "Sắc trời đêm",
    "Vương quốc ánh trăng",
    "Ngày mai gặp lại",
    "Những người canh gác",
    "Sau cơn mưa",
    "Khu rừng bí ẩn",
    "Bầu trời không giới hạn",
    "Tháng tư bên bờ biển",
    "Gió nơi cao nguyên",
    "Chuyến tàu đêm",
    "Thành phố trong mây",
    "Hoa nở đầu mùa",
    "Chú mèo bên cửa sổ",
    "Một ngày ở Kyoto",
    "Bản nhạc mùa đông",
    "Hành tinh lạ",
    "Đại dương xanh",
    "Đom đóm",
    "Người lữ hành",
    "Quán nhỏ cuối phố",
    "Dưới gốc anh đào",
    "Ngày chúng ta nhìn thấy sao băng lướt qua bầu trời phương Bắc",
];
pub(crate) fn card(i: usize) -> Card {
    Card {
        id: i.to_string(),
        title: NAMES[i].into(),
        image: String::new(),
        meta: format!("Tập {} · Phiêu lưu", i + 1),
    }
}

fn item(index: usize, episode: &str) -> HistoryItem {
    let mut card = card(index);
    if !episode.is_empty() {
        card.meta = format!("Tập {episode}");
    }
    HistoryItem {
        card,
        episode_id: episode.into(),
    }
}

struct Account {
    follows: BTreeMap<usize, String>,
    history: Vec<HistoryItem>,
    title: usize,
    episode: String,
}

impl Account {
    fn new(provider: &str) -> Self {
        let statuses = library::statuses(provider);
        let follows = (0..12)
            .map(|i| {
                let status = if statuses.is_empty() {
                    "following"
                } else {
                    statuses[i % statuses.len()].0
                };
                (i, status.into())
            })
            .collect();
        Self {
            follows,
            history: (8..16).map(|i| item(i, "3")).collect(),
            title: 0,
            episode: "1".into(),
        }
    }

    fn follow(&mut self, provider: &str, id: usize, op: FollowOp) -> Reply {
        let (op, preview) = match op {
            FollowOp::Preview(op) => (*op, true),
            other => (other, false),
        };
        let current = self.follows.get(&id).cloned();
        let target = match op {
            FollowOp::Add => Some(
                match provider {
                    "anime47" => "watching",
                    "animetvn" => "plan_to_watch",
                    _ => "following",
                }
                .to_owned(),
            ),
            FollowOp::Status(status) => Some(status),
            FollowOp::Remove => None,
            _ => current.clone(),
        };
        let changed = current != target;
        if changed && !preview {
            if let Some(status) = target {
                self.follows.insert(id, status);
            } else {
                self.follows.remove(&id);
            }
        }
        Reply::Follow(FollowState {
            following: self.follows.contains_key(&id),
            memberships: self
                .follows
                .get(&id)
                .filter(|s| *s != "following")
                .cloned()
                .into_iter()
                .collect(),
            preview: preview.then_some(changed),
        })
    }

    fn list(&self, provider: &str, kind: &str, page: u32, all: bool) -> Reply {
        let mut items = match kind {
            "history" => self.history.clone(),
            "watching" if provider == "animehay" => self.history.clone(),
            "notifications" => (0..3)
                .map(|i| {
                    let mut entry = item(i, "6");
                    entry.card.meta = "Vừa cập nhật tập 6".into();
                    entry
                })
                .collect(),
            _ => self
                .follows
                .iter()
                .filter(|(_, status)| match kind {
                    "favorites" => provider == "animetvn" || *status == "favorite",
                    _ => *status == kind,
                })
                .map(|(&id, _)| item(id, ""))
                .collect(),
        };
        let mut next = None;
        if !all {
            const SIZE: usize = 6;
            let start = (page.saturating_sub(1) as usize).saturating_mul(SIZE);
            if items.len() > start.saturating_add(SIZE) {
                next = page.checked_add(1);
            }
            items = items.into_iter().skip(start).take(SIZE).collect();
        }
        Reply::Library(LibraryPage { items, next })
    }
}

struct Preview {
    accounts: HashMap<String, Account>,
    history: Vec<(String, HistoryItem)>,
}

impl Default for Preview {
    fn default() -> Self {
        let history = ProviderClient::SUPPORTED
            .into_iter()
            .flat_map(|provider| (18..23).map(move |i| (provider.to_owned(), item(i, "4"))))
            .collect();
        Self {
            accounts: HashMap::new(),
            history,
        }
    }
}

// One worker thread per app. The entire sample disappears with its window.
thread_local! { static PREVIEW: RefCell<Preview> = RefCell::new(Preview::default()); }

pub fn reply(provider: &str, action: Action) -> Reply {
    PREVIEW.with_borrow_mut(|preview| preview.dispatch(provider, action))
}

impl Preview {
    fn dispatch(&mut self, provider: &str, action: Action) -> Reply {
        let account = self
            .accounts
            .entry(provider.to_owned())
            .or_insert_with(|| Account::new(provider));
        match action {
            Action::Profile => Reply::Profile(Profile {
                name: "Neko mẫu".into(),
                rows: vec![("Tài khoản".into(), "Mô phỏng ngoại tuyến".into())],
                ..Default::default()
            }),
            Action::Bootstrap | Action::Restart => Reply::Ready {
                account: Some("Neko mẫu".into()),
                expired: false,
                history: self
                    .history
                    .iter()
                    .filter(|(p, _)| p == provider)
                    .map(|(_, h)| h.clone())
                    .collect(),
                all_history: self.history.clone(),
                player_available: true,
            },
            Action::ClearHistory => {
                self.history.clear();
                Reply::HistoryCleared
            }
            Action::Library { kind, page, all } => account.list(provider, &kind, page, all),
            Action::Follow(id, op) => {
                account.follow(provider, id.parse::<usize>().unwrap_or(0).min(23), op)
            }
            Action::Discover(query) => Reply::Discovered(crate::explorer::demo(query)),
            Action::Catalog(listing, _) => Reply::Page {
                cards: match listing {
                    Listing::Latest => (0..24).rev().map(card).collect(),
                    Listing::Trending => (0..18).map(card).collect(),
                },
                next: None,
            },
            Action::Search(q) => Reply::Page {
                cards: (0..24)
                    .map(card)
                    .filter(|c| c.title.to_lowercase().contains(&q.to_lowercase()))
                    .collect(),
                next: None,
            },
            Action::Detail(id) => {
                account.title = id.parse::<usize>().unwrap_or(0).min(23);
                account.episode = "1".into();
                Reply::Detail(Detail {
                    episodes_unavailable: false,
                    card: card(account.title),
                    metadata: Info::default(),
                    description: "Dữ liệu minh hoạ ngoại tuyến để thử giao diện.".into(),
                    episodes: (1..=200)
                        .map(|i| Episode {
                            number: Some(i),
                            id: i.to_string(),
                            title: format!("Tập {i}"),
                        })
                        .collect(),
                })
            }
            Action::Enrich => Reply::Enriched(Info {
                rows: vec![
                    ("Thể loại", "Phiêu lưu".into()),
                    ("Thời lượng", "24 phút".into()),
                ],
                enriched: true,
                ..Default::default()
            }),
            Action::Resolve(_) => Reply::Resolved(Stream {
                kind: "Trình phát mẫu",
                qualities: vec!["720p".into(), "1080p".into()],
                ..Default::default()
            }),
            Action::Servers(episode) => {
                account.episode = episode;
                Reply::Servers(vec!["HDX".into(), "DU".into()])
            }
            Action::Play(..) => {
                let entry = item(account.title, &account.episode);
                account.history.retain(|h| h.card.id != entry.card.id);
                account.history.insert(0, entry.clone());
                self.history
                    .retain(|(p, h)| p != provider || h.card.id != entry.card.id);
                self.history.insert(0, (provider.into(), entry));
                Reply::Finished {
                    warning: Some("Bản mẫu ngoại tuyến · Đã mô phỏng lượt phát.".into()),
                }
            }
            Action::Login | Action::LoginFile(_) | Action::Logout | Action::Tool(_) => {
                Reply::Error {
                    message: "Tác vụ này không khả dụng trong bản mẫu ngoại tuyến.".into(),
                    login_required: false,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(kind: &str) -> Action {
        Action::Library {
            kind: kind.into(),
            page: 1,
            all: true,
        }
    }

    #[test]
    fn follow_changes_only_the_selected_demo_account() {
        let mut demo = Preview::default();
        let follow = |op| Action::Follow("16".into(), op);
        let check = demo.dispatch(
            "animetvn",
            follow(FollowOp::Preview(Box::new(FollowOp::Add))),
        );
        assert!(matches!(
            check,
            Reply::Follow(FollowState {
                preview: Some(true),
                following: false,
                ..
            })
        ));
        let added = demo.dispatch("animetvn", follow(FollowOp::Add));
        assert!(matches!(added, Reply::Follow(state) if state.memberships==["plan_to_watch"]));
        demo.dispatch("animetvn", follow(FollowOp::Status("completed".into())));
        let completed = demo.dispatch("animetvn", list("completed"));
        assert!(
            matches!(completed,Reply::Library(page) if page.items.iter().any(|i| i.card.id=="16"))
        );
        assert!(
            matches!(demo.dispatch("anime47",follow(FollowOp::Check)),Reply::Follow(state) if !state.following)
        );
        assert!(
            matches!(demo.dispatch("animetvn",follow(FollowOp::Remove)),Reply::Follow(state) if !state.following)
        );
    }

    #[test]
    fn clearing_local_history_preserves_account_history() {
        let mut demo = Preview::default();
        let provider = "animehay";
        demo.dispatch(provider, Action::Detail("5".into()));
        demo.dispatch(provider, Action::Servers("13".into()));
        demo.dispatch(provider, Action::Play(0, None));
        assert_eq!(demo.history[0].1.episode_id, "13");
        demo.dispatch(provider, Action::ClearHistory);
        assert!(demo.history.is_empty());
        let Reply::Library(page) = demo.dispatch(provider, list("history")) else {
            panic!()
        };
        assert_eq!(page.items[0].card.id, "5");
        assert_eq!(page.items[0].episode_id, "13");
    }
}
