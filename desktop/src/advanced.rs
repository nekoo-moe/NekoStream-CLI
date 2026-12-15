use crate::{app::App, model::Slot, utilities::Tool, worker::Origins};
use eframe::egui::*;
use nekostream::{
    provider::ProviderClient,
    storage::{Storage, default_data_dir},
};
use serde_json::{Value, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const PATHS: &str = "desktop-paths.json";
fn configured() -> Value {
    Storage::new(default_data_dir())
        .read_json(PATHS)
        .unwrap_or_default()
}
pub fn startup_store() -> Storage {
    if cfg!(feature = "demo") {
        return Storage::new(default_data_dir());
    }
    let config = configured();
    let path = |key: &str| {
        config[key]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if std::env::var_os("NEKOSTREAM_PLAYER_DIR").is_none()
        && std::env::var_os("NEKOSTREAM_PLAYER_PATH").is_none()
        && let Some(p) = path("player")
    {
        let _ = crate::PLAYER.set(p);
    }
    Storage::new(
        std::env::var_os("NEKOSTREAM_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| path("data"))
            .unwrap_or_else(default_data_dir),
    )
}
fn save_paths(store: &Storage, paths: &[String; 2]) -> Result<(), String> {
    let data = paths[0].trim();
    let player = paths[1].trim();
    if !data.is_empty() {
        let root = Path::new(data);
        if !root.is_absolute() || !root.is_dir() || tempfile::tempfile_in(root).is_err() {
            return Err("Chọn đường dẫn tuyệt đối đến thư mục dữ liệu có quyền ghi.".into());
        }
    }
    if !player.is_empty()
        && (!Path::new(player).is_absolute()
            || nekostream::playback::native_runtime(Some(Path::new(player))).is_err())
    {
        return Err("Không tìm thấy player CEF tương thích trong thư mục này.".into());
    }
    store
        .write_json(PATHS, &json!({"data":data,"player":player}))
        .map_err(|_| "Không lưu được cấu hình thư mục.".into())
}
#[derive(Default)]
pub struct Panel {
    pub origins: Origins,
    paths: Option<[String; 2]>,
    status: String,
    query: Query,
    saved: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    kind: &'static str,
    arg: String,
    server: String,
    page: u32,
    all: bool,
}
const KINDS: &[(&str, &str)] = &[
    ("search", "Tìm kiếm"),
    ("detail", "Chi tiết phim"),
    ("enrich", "Thông tin mở rộng"),
    ("episodes", "Tập phim"),
    ("servers", "Máy chủ"),
    ("resolve", "Nguồn phát"),
    ("latest", "Mới cập nhật"),
    ("trending", "Thịnh hành"),
    ("upcoming", "Sắp chiếu"),
    ("home", "Trang chủ"),
    ("genres", "Thể loại"),
    ("genre", "Theo thể loại"),
    ("schedule", "Lịch chiếu"),
    ("profile", "Hồ sơ"),
    ("auth", "Trạng thái đăng nhập"),
    ("account", "Danh sách tài khoản"),
    ("follow", "Trạng thái theo dõi"),
    ("history", "Lịch sử máy"),
    ("settings", "Cài đặt"),
    ("domains", "Tên miền"),
    ("refresh", "Làm mới tên miền"),
    ("runtime", "Trình phát"),
    ("doctor", "Chẩn đoán"),
    ("update", "Phiên bản CLI"),
];
impl Default for Query {
    fn default() -> Self {
        Self {
            kind: "search",
            arg: String::new(),
            server: "1".into(),
            page: 1,
            all: false,
        }
    }
}
fn select<'a>(servers: &'a Value, selector: &str) -> Option<&'a Value> {
    let list = servers.as_array()?;
    let key = selector.trim();
    if key.is_empty() {
        return None;
    }
    list.iter()
        .find(|v| {
            ["id", "name"]
                .iter()
                .any(|k| v[*k].as_str().is_some_and(|s| s.eq_ignore_ascii_case(key)))
        })
        .or_else(|| {
            if let Ok(index) = key.parse::<usize>() {
                list.get(index.checked_sub(1)?)
            } else {
                list.iter().find(|v| {
                    v["name"]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase().contains(&key.to_lowercase()))
                })
            }
        })
}
fn redact(data: &mut Value) {
    match data {
        Value::Object(o) => {
            o.retain(|k, _| {
                let key = k.to_ascii_lowercase();
                ![
                    "cookie",
                    "session",
                    "storage",
                    "authorization",
                    "password",
                    "token",
                    "secret",
                    "headers",
                    "bearer",
                    "apikey",
                    "api_key",
                    "signature",
                ]
                .iter()
                .any(|s| key.contains(s))
            });
            for v in o.values_mut() {
                redact(v);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(redact),
        Value::String(s) if s.contains("://") || s.starts_with("//") => {
            *s = reqwest::Url::parse(s)
                .ok()
                .filter(|u| matches!(u.scheme(), "http" | "https"))
                .map(|u| u.origin().ascii_serialization())
                .unwrap_or_else(|| "…".into());
        }
        _ => {}
    }
}
impl Query {
    #[cfg(test)]
    pub(crate) fn fixture(kind: &'static str, arg: &str) -> Self {
        Self {
            kind,
            arg: arg.into(),
            ..Self::default()
        }
    }
    pub async fn execute(&self, c: &ProviderClient, store: &Storage) -> Result<String, String> {
        let a = self.arg.trim();
        let page = self.page;
        let mut v = match self.kind {
            "search" => c.search(a).await?,
            "detail" => c.detail(a).await?,
            "enrich" => {
                nekostream::metadata::MetadataClient::new()
                    .enrich(c.detail(a).await?)
                    .await
            }
            "episodes" => c.episodes(a).await?,
            "servers" => c.servers(a).await?,
            "resolve" => {
                let servers = c.servers(a).await?;
                let server = select(&servers, &self.server).ok_or("unknown_server")?;
                let source = c.resolve(server).await?;
                nekostream::playback::validate_stream(&source)?;
                let mut info = source;
                if let Some(map) = info.as_object_mut() {
                    map.retain(|k, _| {
                        matches!(
                            k.as_str(),
                            "type"
                                | "quality"
                                | "qualities"
                                | "url"
                                | "subtitles"
                                | "server"
                                | "source"
                                | "duration"
                                | "mimeType"
                                | "playerType"
                        )
                    });
                }
                info
            }
            "latest" | "trending" | "upcoming" => c.catalog_listing(self.kind, page).await?,
            "home" => c.home_page(a, page).await?,
            "genres" => c.genres().await?,
            "genre" => c.genre(a, page).await?,
            "schedule" => c.schedule().await?,
            "profile" => c.account_profile().await?,
            "auth" => c.auth_status().await,
            "account" if self.all => c.list_all(a).await?,
            "account" => c.list(a, page).await?,
            "follow" => c.follow_state(a).await?,
            "history" => store.history(),
            "settings" => store.settings(),
            "domains" | "refresh" => c.discover(self.kind == "refresh").await,
            "runtime" => {
                nekostream::playback::install_runtime(
                    store.data_dir(),
                    crate::player_dir().as_deref(),
                )
                .await?
            }
            "doctor" => json!(crate::utilities::doctor(c, store).await.lines),
            "update" => nekostream::update::check(store, true).await,
            _ => return Err("query".into()),
        };
        // Episode URLs can be the actual ID on Anime47. Keep only same-origin paths without signatures.
        let mut episode_ids = Vec::new();
        if self.kind == "episodes"
            && let Some(items) = v.as_array()
            && let Ok(base) = reqwest::Url::parse(&c.base_url().await)
        {
            for (index, item) in items.iter().enumerate() {
                for key in ["id", "href"] {
                    if let Some(raw) = item[key].as_str()
                        && let Ok(url) = base.join(raw)
                        && url.origin() == base.origin()
                        && (raw.starts_with('/') || raw.contains("://"))
                    {
                        episode_ids.push((index, key, url.path().to_owned()));
                    }
                }
            }
        }
        redact(&mut v);
        for (index, key, path) in episode_ids {
            v[index][key] = json!(path);
        }
        serde_json::to_string_pretty(
            &json!({"schemaVersion":1,"status":"ok","provider":c.id(),"query":self.kind,"data":v}),
        )
        .map_err(|_| "json".into())
    }
}
fn export(dir: &Path, json: &str) -> std::io::Result<PathBuf> {
    let folder = dir.join("exports");
    std::fs::create_dir_all(&folder)?;
    let mut file = tempfile::Builder::new()
        .prefix("query-")
        .suffix(".json")
        .tempfile_in(folder)?;
    file.write_all(json.as_bytes())?;
    file.flush()?;
    Ok(file.keep()?.1)
}
impl App {
    pub(crate) fn advanced_ui(&mut self, ui: &mut Ui) {
        if cfg!(feature = "demo") {
            ui.label("Công cụ nâng cao chỉ dùng trong bản đầy đủ.");
            return;
        }
        if self.m.busy(Slot::Tool) {
            ui.spinner();
            ui.label("Đang truy vấn…");
            return;
        }
        ui.heading("Truy vấn JSON");
        ui.label(format!(
            "{} · Đã lọc dữ liệu phiên và rút gọn URL. Kết quả có thể chứa thông tin cá nhân.",
            crate::views::source_name(&self.m.provider)
        ));
        let panel = &mut self.advanced;
        let q = &mut panel.query;
        if q.kind == "account"
            && !crate::library::lists(&self.m.provider)
                .iter()
                .any(|(key, _)| *key == q.arg)
        {
            q.arg = crate::library::lists(&self.m.provider)[0].0.into();
        }
        let label = KINDS.iter().find(|s| s.0 == q.kind).unwrap().1;
        ComboBox::from_id_salt("query-kind")
            .width(240.)
            .selected_text(label)
            .show_ui(ui, |ui| {
                for &(key, name) in KINDS {
                    if ui.selectable_label(key == q.kind, name).clicked() {
                        *q = Query {
                            kind: key,
                            ..Default::default()
                        };
                        if key == "home" {
                            q.arg = "latest".into()
                        }
                        if key == "account" {
                            q.arg = crate::library::lists(&self.m.provider)[0].0.into()
                        }
                    }
                }
            });
        let hint = match q.kind {
            "servers" | "resolve" => "ID hoặc href tập phim",
            "detail" | "enrich" | "episodes" | "follow" => "ID phim",
            "search" => "Từ khóa",
            "genre" => "ID thể loại",
            _ => "",
        };
        if !hint.is_empty() {
            ui.add(TextEdit::singleline(&mut q.arg).hint_text(hint));
        }
        if q.kind == "resolve" {
            ui.horizontal(|ui| {
                ui.label("Máy chủ");
                ui.add(TextEdit::singleline(&mut q.server).hint_text("Tên, ID hoặc STT từ 1"));
            });
        }
        if q.kind == "account" || q.kind == "home" {
            let choices = if q.kind == "account" {
                crate::library::lists(&self.m.provider)
            } else {
                &[
                    ("latest", "Mới nhất"),
                    ("trending", "Thịnh hành"),
                    ("upcoming", "Sắp chiếu"),
                ]
            };
            ComboBox::from_id_salt("kind")
                .selected_text(&q.arg)
                .show_ui(ui, |ui| {
                    for &(key, name) in choices {
                        ui.selectable_value(&mut q.arg, key.into(), name);
                    }
                });
            if q.kind == "account" {
                ui.checkbox(&mut q.all, "Tất cả các trang");
            }
        }
        if matches!(
            q.kind,
            "account" | "latest" | "trending" | "upcoming" | "home" | "genre"
        ) && !q.all
        {
            ui.add(
                DragValue::new(&mut q.page)
                    .range(1..=u32::MAX)
                    .prefix("Trang "),
            );
        }
        if ui
            .add_enabled(
                (hint.is_empty() || !q.arg.trim().is_empty()) && !q.server.trim().is_empty(),
                Button::new("Chạy truy vấn"),
            )
            .clicked()
        {
            let tool = Tool::Query(q.clone());
            panel.saved.clear();
            self.tools.active = Some(tool.clone());
            self.run_tool(tool);
            return;
        }
        if self.tools.active.as_ref() == Some(&Tool::Query(q.clone())) {
            if let Some(e) = self.m.errors.get(&Slot::Tool) {
                ui.colored_label(crate::theme::ROSE, e);
            }
            if let Some(data) = self.m.report.as_ref().and_then(|r| r.json.as_deref()) {
                ui.horizontal(|ui| {
                    if ui.button("Sao chép JSON").clicked() {
                        ui.ctx().copy_text(data.into());
                    }
                    if ui.button("Xuất tệp JSON").clicked() {
                        panel.saved = export(self.store.data_dir(), data)
                            .map(|p| format!("Đã lưu {}", p.display()))
                            .unwrap_or_else(|_| "Không thể ghi tệp.".into());
                    }
                });
                ui.label(&panel.saved);
                let lines: Vec<_> = data.lines().collect();
                ScrollArea::both()
                    .id_salt("preview")
                    .max_height(240.)
                    .show_rows(
                        ui,
                        ui.text_style_height(&TextStyle::Monospace),
                        lines.len(),
                        |ui, range| {
                            for line in &lines[range] {
                                ui.add(Label::new(RichText::new(*line).monospace()).extend());
                            }
                        },
                    );
            }
        }
        ui.separator();
        ui.heading("Thư mục");
        ui.label(format!(
            "Dữ liệu hiện tại · {}",
            self.store.data_dir().display()
        ));
        ui.label("Áp dụng khi mở lại Desktop. Để trống để dùng mặc định. Biến môi trường được ưu tiên. Đổi thư mục không di chuyển tài khoản hoặc lịch sử.");
        let paths = panel.paths.get_or_insert_with(|| {
            let cfg = configured();
            ["data", "player"].map(|k| cfg[k].as_str().unwrap_or_default().into())
        });
        for (name, path) in ["Dữ liệu", "Player CEF"].into_iter().zip(paths.iter_mut()) {
            ui.label(name);
            ui.add(
                TextEdit::singleline(path)
                    .desired_width(f32::INFINITY)
                    .hint_text("Đường dẫn tuyệt đối"),
            );
        }
        if ui.button("Lưu thư mục").clicked() {
            panel.status = save_paths(&Storage::new(default_data_dir()), paths)
                .map(|_| "Đã lưu. Mở lại Desktop để áp dụng.".into())
                .unwrap_or_else(|e| e);
        }
        ui.label(&panel.status);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_export_and_selection() {
        let mut v = json!([{"name":"HDX","url":"https://host/watch?signature=private","headers":{"X":"private"},"sessionStorageState":{"a":"private"},"subtitles":[{"token":"private"}]},{"name":"DU"}]);
        assert_eq!(select(&v, "hdx"), v.get(0));
        assert_eq!(select(&v, "2"), v.get(1));
        assert!(select(&v, "0").is_none());
        redact(&mut v);
        assert!(!v.to_string().contains("private"));
        let dir = tempfile::tempdir().unwrap();
        let path = export(dir.path(), &v.to_string()).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), v.to_string());
        let store = Storage::new(dir.path().into());
        assert!(save_paths(&store, &["relative".into(), String::new()]).is_err());
        let data = dir.path().join("exports").to_string_lossy().to_string();
        save_paths(&store, &[data.clone(), String::new()]).unwrap();
        assert_eq!(store.read_json(PATHS).unwrap()["data"], data);
        save_paths(&store, &Default::default()).unwrap();
        assert_eq!(store.read_json(PATHS).unwrap()["data"], "");
    }
}
