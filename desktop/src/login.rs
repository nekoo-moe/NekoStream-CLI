//! Optional sign-in using the CLI's private password file. Only the worker
//! reads the file. Neither settings nor the UI retain the password.
use crate::{
    app::App,
    model::Slot,
    protocol::Action,
    theme::{MUTED, action_button},
};
use eframe::egui::{Sense, TextEdit, Ui, vec2};
use nekostream::provider::ProviderClient;
use std::{
    fmt,
    path::{Path, PathBuf},
};
use tokio::io::AsyncReadExt;

const MAX_BYTES: u64 = 16 * 1024;
const INVALID_FILE: &str = "invalid_login_file";

#[derive(Default)]
pub struct Form {
    identity: String,
    path: String,
}

pub struct Login {
    identity: String,
    path: PathBuf,
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Login(..)")
    }
}

impl Form {
    fn path(&self) -> &str {
        // Windows' Copy as path surrounds the path with quotes.
        let path = self.path.trim();
        path.strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(path)
    }

    fn ready(&self) -> bool {
        !self.identity.trim().is_empty() && !self.path().is_empty()
    }

    fn submit(&mut self) -> Login {
        let form = std::mem::take(self);
        Login {
            identity: form.identity.trim().to_owned(),
            path: form.path().into(),
        }
    }
}

impl App {
    pub(crate) fn login_form(&mut self, ui: &mut Ui, busy: bool) {
        let label = match self.m.provider.as_str() {
            "animehay" => "Email AnimeHay",
            "animetvn" => "Tên đăng nhập AnimeTVN",
            _ => return,
        };
        if cfg!(feature = "demo") || self.m.busy(Slot::Auth) || self.m.account.is_some() {
            return;
        }
        ui.collapsing("Đăng nhập bằng tệp mật khẩu", |ui| {
            ui.label(label);
            ui.add(TextEdit::singleline(&mut self.login.identity).desired_width(f32::INFINITY));
            ui.label("Đường dẫn đến tệp mật khẩu");
            ui.add(
                TextEdit::singleline(&mut self.login.path)
                    .hint_text("Dán đường dẫn tệp riêng tư của bạn…")
                    .desired_width(f32::INFINITY),
            );
            ui.colored_label(
                MUTED,
                "Dùng tệp UTF-8 chỉ chứa mật khẩu, tối đa 16 KiB. Ứng dụng chỉ lưu phiên đăng nhập.",
            );
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::hover());
            if action_button(ui, rect, "Đăng nhập với tệp", true, !busy && self.login.ready()) {
                let request = self.login.submit();
                self.send(Action::LoginFile(request));
            }
        });
    }
}

async fn read_password(path: &Path) -> Result<String, &'static str> {
    let metadata = tokio::fs::metadata(path).await.map_err(|_| INVALID_FILE)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(INVALID_FILE);
    }
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|_| INVALID_FILE)?;
    let mut password = String::new();
    // Bound the read even if the file grows after the size check.
    let size = file
        .take(MAX_BYTES + 1)
        .read_to_string(&mut password)
        .await
        .map_err(|_| INVALID_FILE)?;
    password.truncate(password.trim_end_matches(['\r', '\n']).len());
    if size as u64 > MAX_BYTES || password.is_empty() {
        return Err(INVALID_FILE);
    }
    Ok(password)
}

pub async fn authenticate(
    client: &ProviderClient,
    request: &Login,
) -> Result<serde_json::Value, String> {
    if !matches!(client.id(), "animehay" | "animetvn") || request.identity.is_empty() {
        return Err("invalid_login".into());
    }
    let password = read_password(&request.path).await?;
    client
        .login_credentials(&request.identity, &password)
        .await
        .map_err(|_| "invalid_login".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submitting_clears_fields_and_redacts_debug() {
        let mut form = Form {
            identity: " test@example.org ".into(),
            path: " \"private name.txt\" ".into(),
        };
        assert!(form.ready());
        let login = form.submit();
        assert_eq!(login.identity, "test@example.org");
        assert_eq!(login.path, Path::new("private name.txt"));
        assert_eq!(format!("{login:?}"), "Login(..)");
        assert!(form.identity.is_empty() && form.path.is_empty());
        assert!(!form.ready());
    }

    #[tokio::test]
    async fn file_rules_match_cli_and_fail_without_including_paths() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("fixture.txt");
        assert_eq!(read_password(temp.path()).await.unwrap_err(), INVALID_FILE);
        assert_eq!(read_password(&path).await.unwrap_err(), INVALID_FILE);
        for invalid in [vec![], b"\r\n".to_vec(), vec![0xff], vec![b'a'; 16_385]] {
            std::fs::write(&path, invalid).unwrap();
            assert_eq!(read_password(&path).await.unwrap_err(), INVALID_FILE);
        }
        std::fs::write(&path, " mẫu thử \r\n").unwrap();
        assert_eq!(read_password(&path).await.unwrap(), " mẫu thử ");
        std::fs::write(&path, vec![b'a'; 16_384]).unwrap();
        assert_eq!(read_password(&path).await.unwrap().len(), 16_384);
    }

    #[tokio::test]
    async fn rejects_unsupported_providers_before_reading_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let login = Login {
            identity: "fixture".into(),
            path: dir.path().join("absent"),
        };
        for provider in ProviderClient::SUPPORTED {
            let client = ProviderClient::new(
                provider,
                nekostream::storage::default_settings(),
                None,
                dir.path().to_owned(),
            )
            .unwrap();
            let expected = if matches!(provider, "animehay" | "animetvn") {
                INVALID_FILE
            } else {
                "invalid_login"
            };
            assert_eq!(authenticate(&client, &login).await.unwrap_err(), expected);
            client.shutdown().await;
        }
    }
}
