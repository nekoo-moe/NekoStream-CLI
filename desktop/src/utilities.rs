//! Settings tools share the CLI's provider, runtime, maintenance and updater.
//! The UI only sees a display report and an optional, explicit next action.
use crate::{
    app::App,
    model::Slot,
    protocol::Action,
    theme::{MUTED, ROSE, TEXT, action_button, bold},
    views::{
        settings::{control, setting_row},
        source_name,
    },
};
use eframe::egui::{Label, RichText, Sense, Ui, vec2};
use nekostream::{
    browser, cleanup::storage, domains, playback, provider::ProviderClient, storage::Storage,
    update,
};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tool {
    Query(crate::advanced::Query),
    Domains,
    Doctor,
    Storage,
    Clean,
    CheckCli,
    InstallCli(String),
}

#[derive(Debug, Default)]
pub struct Report {
    pub json: Option<String>,
    pub player_available: Option<bool>,
    pub(crate) lines: Vec<String>,
    next: Option<Tool>,
}

impl Report {
    fn message(text: impl Into<String>) -> Self {
        Self {
            lines: vec![text.into()],
            ..Self::default()
        }
    }
}

fn mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / 1048576.)
}

fn domain_report(data: &Value) -> Report {
    let Some(origin) = data["baseUrl"]
        .as_str()
        .and_then(|url| domains::normalize(url).ok())
    else {
        return Report::message("Không tìm được tên miền hợp lệ. Hãy kiểm tra lại kết nối.");
    };
    let status = if data["source"] == "manual" {
        "Đang dùng địa chỉ tùy chỉnh"
    } else if data["verified"] == true {
        "Đã xác minh"
    } else {
        "Chưa xác minh được"
    };
    Report::message(format!("{status} · {origin}"))
}

pub(crate) async fn doctor(client: &ProviderClient, store: &Storage) -> Report {
    // `runtime install` verifies the matching bundled CEF. The native CLI
    // deliberately never downloads or installs a standalone player.
    let runtime = playback::install_runtime(store.data_dir(), crate::player_dir().as_deref()).await;
    let mut lines = vec![format!(
        "{} · CEF {} · bindings {}",
        source_name(client.id()),
        playback::CEF_VERSION,
        playback::CEF_BINDING_VERSION,
    )];
    if let Ok(info) = &runtime {
        for (label, key) in [("Trình phát", "path"), ("CEF", "cefDir")] {
            if let Some(path) = info[key].as_str() {
                lines.push(format!("{label} · {path}"));
            }
        }
    } else {
        lines.push(format!(
            "Cần gói NekoStream {} có trình phát CEF cùng phiên bản. Cài lại gói đầy đủ hoặc đặt NEKOSTREAM_PLAYER_DIR tới thư mục player.",
            nekostream::VERSION,
        ));
    }
    lines.push(match browser::executable() {
        Some(path) => format!("Chromium · {}", path.display()),
        None => {
            "Chưa tìm thấy Chromium. Kiểm tra NEKOSTREAM_CHROMIUM để đăng nhập qua trình duyệt."
                .into()
        }
    });
    lines.push(format!("Dữ liệu · {}", store.data_dir().display()));
    Report {
        lines,
        json: None,
        player_available: Some(runtime.is_ok()),
        next: None,
    }
}

fn usage_report(path: &Path, usage: storage::StorageReport) -> Report {
    let mut report = Report::message(format!(
        "Đã dùng {} · Có thể dọn {}",
        mib(usage.total_bytes),
        mib(usage.reclaimable_bytes),
    ));
    report.lines.push(path.display().to_string());
    if usage.blocked {
        report
            .lines
            .push("Chưa thể kiểm tra dữ liệu đang dùng. Đóng trình phát rồi thử lại.".into());
    } else if usage.candidates.is_empty() {
        report.lines.push("Không có dữ liệu tạm cần dọn.".into());
    } else {
        for item in usage.candidates {
            report.lines.push(format!(
                "• {}",
                item.strip_prefix(path).unwrap_or(&item).display()
            ));
        }
        report.next = Some(Tool::Clean);
    }
    report
}

fn cli_report(release: update::CliRelease) -> Report {
    let mut report = Report::message(match release.installed {
        Some(version) => format!("CLI đã cài {version} · Bản phát hành {}", release.latest),
        None => format!(
            "Chưa xác định được bản CLI đã cài · Bản phát hành {}",
            release.latest
        ),
    });
    if release.available {
        if let Some(size) = release.download_size {
            report.lines.push(format!("Dung lượng tải · {}", mib(size)));
        }
        report.lines.push(format!(
            "Thư mục cài đặt · {}",
            release.destination.display()
        ));
        report.next = Some(Tool::InstallCli(release.latest));
    } else {
        report.lines.push("CLI đã được cập nhật.".into());
    }
    report
}

pub async fn run(client: &ProviderClient, store: &Storage, tool: &Tool) -> Result<Report, String> {
    if cfg!(feature = "demo") {
        return Ok(Report::message(
            "Công cụ hệ thống chỉ hoạt động trong bản đầy đủ.",
        ));
    }
    Ok(match tool {
        Tool::Query(q) => Report {
            json: Some(q.execute(client, store).await?),
            ..Default::default()
        },
        Tool::Domains => domain_report(&client.discover(true).await),
        Tool::Doctor => doctor(client, store).await,
        Tool::Storage | Tool::Clean => {
            let path = store.data_dir().to_owned();
            let clean = *tool == Tool::Clean;
            tokio::task::spawn_blocking(move || {
                if clean {
                    // Rebuild the allowlist under the player's maintenance lock.
                    return match storage::clean(&path) {
                        Ok(bytes) => Report::message(format!("Đã giải phóng {}.", mib(bytes))),
                        Err(_) => Report::message(
                            "Không dọn được hết dữ liệu tạm. Đóng trình phát rồi quét lại.",
                        ),
                    };
                }
                usage_report(&path, storage::inspect(&path))
            })
            .await
            .map_err(|_| "storage_unavailable")?
        }
        Tool::CheckCli => match update::check_cli().await {
            Ok(release) => cli_report(release),
            Err(_) => Report::message(
                "Không kiểm tra được bản CLI. Kiểm tra kết nối và bản phát hành cho hệ điều hành này.",
            ),
        },
        Tool::InstallCli(tag) => match update::update_cli(store, tag, client.id()).await {
            Ok(true) => Report::message(format!(
                "Đã cài và kiểm tra CLI {tag}. Phiên bản desktop giữ nguyên."
            )),
            Ok(false) => Report::message("CLI đã được cập nhật."),
            Err(_) => Report::message(
                "Không hoàn tất cập nhật CLI. Kiểm tra lại phiên bản, kết nối và quyền ghi thư mục cài đặt.",
            ),
        },
    })
}

#[derive(Default)]
pub struct Tools {
    pub(crate) active: Option<Tool>,
    confirming: bool,
    loading: &'static str,
}

impl Tools {
    pub(crate) fn dismiss_confirmation(&mut self) {
        self.confirming = false;
    }
}

impl App {
    pub(crate) fn domains_ui(&mut self, ui: &mut Ui) {
        let source = source_name(&self.m.provider);
        self.tool_row(
            ui,
            Tool::Domains,
            &format!("Tên miền · {source}"),
            "Kiểm tra lại địa chỉ của nguồn đang dùng.",
            "Làm mới",
        );
    }

    pub(crate) fn utilities_ui(&mut self, ui: &mut Ui) {
        let status = if cfg!(feature = "demo") {
            "Công cụ hệ thống tắt trong bản mẫu."
        } else if self.m.busy(Slot::Bootstrap) {
            "Đang kiểm tra trình phát…"
        } else if self.m.player_available {
            "Trình phát CEF đã sẵn sàng."
        } else {
            "Chưa tìm thấy trình phát CEF tương thích."
        };
        self.tool_row(ui, Tool::Doctor, "Chẩn đoán hệ thống", status, "Kiểm tra");
        self.tool_row(
            ui,
            Tool::Storage,
            "Dung lượng và dữ liệu cũ",
            "Xem bộ nhớ đệm và hồ sơ trình duyệt tạm.",
            "Quét dữ liệu",
        );
        self.tool_row(
            ui,
            Tool::CheckCli,
            "Cập nhật CLI",
            "Chỉ áp dụng cho CLI và trình phát đi kèm.",
            "Tìm bản mới",
        );
    }

    fn tool_row(&mut self, ui: &mut Ui, tool: Tool, name: &str, hint: &str, button: &str) {
        let enabled = !cfg!(feature = "demo") && !self.m.busy(Slot::Tool);
        let rect = setting_row(ui, name, hint, 156.);
        if action_button(ui, control(rect), button, false, enabled) {
            self.tools.active = Some(tool.clone());
            self.run_tool(tool);
            return;
        }
        if self.tools.active.as_ref() != Some(&tool) {
            return;
        }
        if self.m.busy(Slot::Tool) {
            ui.colored_label(ROSE, self.tools.loading);
            return;
        }
        if let Some(error) = self.m.errors.get(&Slot::Tool) {
            ui.colored_label(ROSE, error);
            return;
        }
        let Some(report) = self.m.report.as_ref() else {
            return;
        };
        for (i, line) in report.lines.iter().enumerate() {
            let color = if i == 0 { TEXT } else { MUTED };
            ui.add(Label::new(RichText::new(line).size(14.).color(color)).wrap());
        }
        if let Some(next) = report.next.clone() {
            self.confirm_tool(ui, next);
        }
    }

    fn confirm_tool(&mut self, ui: &mut Ui, next: Tool) {
        let (label, question) = match &next {
            Tool::Clean => (
                "Dọn dữ liệu tạm".to_owned(),
                "Dọn bộ nhớ đệm và hồ sơ tạm? Lịch sử, đăng nhập, dữ liệu trang web và cài đặt được giữ lại.",
            ),
            Tool::InstallCli(tag) => (
                format!("Cài CLI {tag}"),
                "Tải và cài gói CLI có trình phát CEF, sau đó chuyển lệnh nekostream sang bản mới? Desktop giữ nguyên phiên bản.",
            ),
            _ => return,
        };
        if !self.tools.confirming {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
            self.tools.confirming = action_button(ui, rect, &label, false, true);
            return;
        }
        ui.label(RichText::new(question).font(bold(14.)).color(ROSE));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        let (mut cancel, mut yes) = rect.split_left_right_at_fraction(0.4);
        cancel.max.x -= 4.;
        yes.min.x += 4.;
        if action_button(ui, cancel, "Hủy", false, true) {
            self.tools.confirming = false;
        }
        if action_button(ui, yes, "Xác nhận", true, true) {
            self.run_tool(next);
        }
    }

    pub(crate) fn run_tool(&mut self, tool: Tool) {
        self.tools.confirming = false;
        self.tools.loading = match tool {
            Tool::CheckCli => "Đang kiểm tra bản phát hành CLI…",
            Tool::InstallCli(_) => "Đang tải, xác minh và cài đặt CLI…",
            Tool::Storage => "Đang tính dung lượng…",
            Tool::Clean => "Đang dọn dữ liệu tạm…",
            _ => "Đang kiểm tra…",
        };
        self.m.report = None;
        self.send(Action::Tool(tool));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn domain_report_only_exposes_the_origin_and_honors_manual_mode() {
        let report = domain_report(
            &json!({"source":"manual", "baseUrl":"https://example.org/a?x=private", "probes":["private"]}),
        );
        assert_eq!(
            report.lines,
            ["Đang dùng địa chỉ tùy chỉnh · https://example.org"]
        );
        let report =
            domain_report(&json!({"verified":true, "baseUrl":"https://user:private@example.org/"}));
        assert!(!report.lines[0].contains("private"));
    }

    #[tokio::test]
    async fn refresh_respects_a_manually_selected_origin_without_writing_data() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let store = Storage::new(path.clone());
        let client = ProviderClient::new(
            "animevietsub",
            json!({"providerDomains":{"animevietsub":"https://manual.example.org"}}),
            None,
            path.clone(),
        )
        .unwrap();
        let report = run(&client, &store, &Tool::Domains).await.unwrap();
        if cfg!(feature = "demo") {
            assert!(report.lines[0].contains("bản đầy đủ"));
        } else {
            assert_eq!(
                report.lines,
                ["Đang dùng địa chỉ tùy chỉnh · https://manual.example.org"]
            );
        }
        assert!(report.next.is_none());
        client.shutdown().await;
        assert!(path.read_dir().unwrap().next().is_none());
    }

    #[test]
    fn only_a_successful_preview_with_candidates_offers_cleanup() {
        let root = Path::new("fixture");
        for (blocked, present, offered) in [
            (true, true, false),
            (false, false, false),
            (false, true, true),
        ] {
            let report = usage_report(
                root,
                storage::StorageReport {
                    total_bytes: 1048576,
                    reclaimable_bytes: 1024,
                    candidates: present.then(|| root.join("cache")).into_iter().collect(),
                    blocked,
                },
            );
            assert_eq!(report.next, offered.then_some(Tool::Clean));
            assert!(report.lines[0].contains("1.0 MiB"));
        }
    }

    #[test]
    fn install_requires_a_checked_version_and_targets_cli_only() {
        for available in [true, false] {
            let report = cli_report(update::CliRelease {
                installed: Some("v1.0.0".into()),
                latest: "v2.0.0".into(),
                destination: "fixture".into(),
                download_size: Some(1048576),
                available,
            });
            assert!(report.lines[0].contains("CLI"));
            assert_eq!(
                report.next,
                available.then(|| Tool::InstallCli("v2.0.0".into()))
            );
        }
    }
}
