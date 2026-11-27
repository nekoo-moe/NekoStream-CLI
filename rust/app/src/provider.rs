//! Provider dispatch stays in Rust; sessions/browser pools are isolated.
use crate::{anime47::Anime47Client, avs::AvsClient};
use serde_json::Value;
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;
pub enum ProviderClient {
    AnimeVietsub(Box<AvsClient>),
    Anime47(Box<Anime47Client>),
}
macro_rules! forward {($self:ident,$method:ident $(,$arg:expr)*)=>{match $self{Self::AnimeVietsub(c)=>c.$method($($arg),*).await,Self::Anime47(c)=>c.$method($($arg),*).await}}}
impl ProviderClient {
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
            _ => Err(format!(
                "provider_deferred: {provider} chưa được hỗ trợ; chọn animevietsub hoặc anime47"
            )),
        }
    }
    pub fn id(&self) -> &'static str {
        match self {
            Self::AnimeVietsub(_) => "animevietsub",
            Self::Anime47(_) => "anime47",
        }
    }
    pub fn cancel(&self) -> CancellationToken {
        match self {
            Self::AnimeVietsub(c) => c.cancel.clone(),
            Self::Anime47(c) => c.cancel.clone(),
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
        }
    }
    pub async fn catalog_listing(&self, kind: &str, page: u32) -> Result<Value, String> {
        match self {
            Self::Anime47(c) => c.catalog_listing(kind, page).await,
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
    pub async fn auth_status(&self) -> Value {
        forward!(self, auth_status)
    }
    pub async fn login(&self) -> Result<Value, String> {
        forward!(self, login)
    }
    pub async fn list(&self, kind: &str, page: u32) -> Result<Value, String> {
        forward!(self, list, kind, page)
    }
    pub async fn list_all(&self, kind: &str) -> Result<Value, String> {
        forward!(self, list_all, kind)
    }
}
