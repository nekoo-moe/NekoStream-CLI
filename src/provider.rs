//! Provider dispatch stays in Rust; sessions/browser pools are isolated.
use crate::{
    anime47::Anime47Client, animehay::AnimeHayClient, animetvn::AnimeTvnClient, avs::AvsClient,
};
use serde_json::Value;
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;
pub enum ProviderClient {
    AnimeVietsub(Box<AvsClient>),
    Anime47(Box<Anime47Client>),
    AnimeHay(Box<AnimeHayClient>),
    AnimeTvn(Box<AnimeTvnClient>),
}
macro_rules! forward {($self:ident,$method:ident $(,$arg:expr)*)=>{match $self{Self::AnimeVietsub(c)=>c.$method($($arg),*).await,Self::Anime47(c)=>c.$method($($arg),*).await,Self::AnimeHay(c)=>c.$method($($arg),*).await,Self::AnimeTvn(c)=>c.$method($($arg),*).await}}}
impl ProviderClient {
    pub const SUPPORTED: [&'static str; 4] = ["animevietsub", "anime47", "animehay", "animetvn"];
    pub fn new(
        provider: &str,
        settings: Value,
        session: Option<Value>,
        data_dir: PathBuf,
    ) -> Result<Self, String> {
        match provider {
            "animevietsub" => Ok(Self::AnimeVietsub(Box::new(AvsClient::new(
                settings, session, data_dir,
            )?))),
            "anime47" => Ok(Self::Anime47(Box::new(Anime47Client::new(
                settings, session, data_dir,
            )?))),
            "animehay" => Ok(Self::AnimeHay(Box::new(AnimeHayClient::new(
                settings, session, data_dir,
            )?))),
            "animetvn" => Ok(Self::AnimeTvn(Box::new(AnimeTvnClient::new(
                settings, session, data_dir,
            )?))),
            _ => Err(format!(
                "provider_deferred: {provider} chưa được hỗ trợ; chọn animevietsub, anime47, animehay hoặc animetvn"
            )),
        }
    }
    pub fn id(&self) -> &'static str {
        match self {
            Self::AnimeVietsub(_) => "animevietsub",
            Self::Anime47(_) => "anime47",
            Self::AnimeHay(_) => "animehay",
            Self::AnimeTvn(_) => "animetvn",
        }
    }
    pub fn cancel(&self) -> CancellationToken {
        match self {
            Self::AnimeVietsub(c) => c.cancel.clone(),
            Self::Anime47(c) => c.cancel.clone(),
            Self::AnimeHay(c) => c.cancel.clone(),
            Self::AnimeTvn(c) => c.cancel.clone(),
        }
    }
    pub async fn base_url(&self) -> String {
        forward!(self, base_url)
    }
    pub async fn shutdown(&self) {
        forward!(self, shutdown)
    }
    pub async fn set_session(&self, s: Option<Value>) {
        forward!(self, set_session, s)
    }
    pub async fn discover(&self, force: bool) -> Value {
        forward!(self, discover, force)
    }
    pub async fn home(&self, kind: &str) -> Result<Value, String> {
        forward!(self, home, kind)
    }
    pub async fn home_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        forward!(self, home_page, kind, page)
    }
    pub async fn catalog_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        match self {
            Self::AnimeVietsub(c) => c.home_page(kind, page).await,
            Self::Anime47(c) => c.catalog_page(kind, page).await,
            Self::AnimeHay(c) => c.catalog_page(kind, page).await,
            Self::AnimeTvn(c) => c.catalog_page(kind, page).await,
        }
    }
    pub async fn catalog_listing(&self, kind: &str, page: u32) -> Result<Value, String> {
        match self {
            Self::Anime47(c) => c.catalog_listing(kind, page).await,
            Self::AnimeHay(c) => c.catalog_listing(kind, page).await,
            Self::AnimeTvn(c) => c.catalog_listing(kind, page).await,
            Self::AnimeVietsub(c) => {
                let items = c.home_page(kind, page).await?;
                let has_next = items.as_array().is_some_and(|a| !a.is_empty());
                Ok(serde_json::json!({"items":items,"pagination":{
                    "currentPage":page,"totalPages":null,"totalItems":null,
                    "hasNextPage":has_next,"nextPage":has_next.then_some(page+1)
                }}))
            }
        }
    }
    pub async fn search(&self, q: &str) -> Result<Value, String> {
        forward!(self, search, q)
    }
    pub async fn detail(&self, id: &str) -> Result<Value, String> {
        forward!(self, detail, id)
    }
    pub async fn episodes(&self, id: &str) -> Result<Value, String> {
        forward!(self, episodes, id)
    }
    pub async fn servers(&self, id: &str) -> Result<Value, String> {
        forward!(self, servers, id)
    }
    pub async fn resolve(&self, s: &Value) -> Result<Value, String> {
        forward!(self, resolve, s)
    }
    pub async fn schedule(&self) -> Result<Value, String> {
        forward!(self, schedule)
    }
    pub async fn genres(&self) -> Result<Value, String> {
        forward!(self, genres)
    }
    pub async fn genre(&self, id: &str, page: u32) -> Result<Value, String> {
        forward!(self, genre, id, page)
    }
    /// Read a signed-in profile without exposing provider sessions to the UI.
    pub async fn account_profile(&self) -> Result<Value, String> {
        // Neither raw provider errors nor private nested objects belong in
        // the desktop response. Distinguish expiry from a failed refresh.
        let user = forward!(self, desktop_profile).map_err(|error| {
            if error.starts_with("auth_required:") || error == "HTTP 401" {
                "auth_required:"
            } else {
                "profile_unavailable"
            }
        })?;
        let mut out = serde_json::json!({"provider":self.id(),"authenticated":true});
        for key in [
            "userId",
            "username",
            "userDisplayName",
            "userAvatarUrl",
            "joinedDate",
            "level",
            "exp",
            "isVip",
        ] {
            let value = &user[key];
            if value.is_string() || value.is_number() || value.is_boolean() {
                out[key] = value.clone();
            }
        }
        Ok(out)
    }
    pub async fn auth_status(&self) -> Value {
        forward!(self, auth_status)
    }
    pub async fn login(&self) -> Result<Value, String> {
        forward!(self, login)
    }
    pub async fn login_credentials(&self, email: &str, password: &str) -> Result<Value, String> {
        match self {
            Self::AnimeHay(client) => client.login_credentials(email, password).await,
            Self::AnimeTvn(client) => client.login_credentials(email, password).await,
            _ => Err("usage: đăng nhập bằng password-file hỗ trợ AnimeHay/AnimeTVN; dùng auth login để mở trình duyệt".into()),
        }
    }
    pub async fn follow_state(&self, id: &str) -> Result<Value, String> {
        match self {
            Self::AnimeVietsub(client) => client.follow_state(id).await,
            Self::Anime47(client) => client.follow_state(id).await,
            Self::AnimeHay(client) => client.follow_state(id).await,
            Self::AnimeTvn(client) => client.follow_state(id).await,
        }
    }
    pub async fn set_follow(
        &self,
        id: &str,
        following: bool,
        dry_run: bool,
    ) -> Result<Value, String> {
        match self {
            Self::AnimeVietsub(client) => client.set_follow(id, following, dry_run).await,
            Self::Anime47(client) => client.set_follow(id, following, dry_run).await,
            Self::AnimeHay(client) => client.set_follow(id, following, dry_run).await,
            Self::AnimeTvn(client) => client.set_follow(id, following, dry_run).await,
        }
    }
    pub async fn set_list_status(
        &self,
        id: &str,
        status: Option<&str>,
        dry_run: bool,
    ) -> Result<Value, String> {
        match self {
            Self::Anime47(client) => client.set_list_status(id, status, dry_run).await,
            Self::AnimeTvn(client) => client.set_list_status(id, status, dry_run).await,
            _ => Err("usage: follow --status chỉ hỗ trợ Anime47/AnimeTVN".into()),
        }
    }
    pub async fn record_watch(&self, id: &str, episode: &Value) -> Result<(), String> {
        match self {
            Self::AnimeHay(client) => client.record_watch(id, episode).await,
            Self::AnimeTvn(client) => client.record_watch(id, episode).await,
            _ => Ok(()),
        }
    }
    pub async fn list(&self, kind: &str, page: u32) -> Result<Value, String> {
        forward!(self, list, kind, page)
    }
    pub async fn list_all(&self, kind: &str) -> Result<Value, String> {
        forward!(self, list_all, kind)
    }
}
