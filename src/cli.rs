use clap::{Parser, Subcommand};
use std::path::PathBuf;
#[derive(Parser, Debug)]
#[command(name="nekostream", version=env!("CARGO_PKG_VERSION"), about="Tìm, scrape và xem AnimeVietsub/Anime47/AnimeHay/AnimeTVN; giữ iframe provider.", after_help="Ví dụ:\n  nekostream search \"one piece\" --json\n  nekostream watch <anime-id> --episode 1 --server HDX\n  nekostream --provider animehay watch <anime-id> --episode-id <id> --server AHS\n  nekostream --provider animetvn search \"one piece\" --json\n  nekostream scrape catalog --max-pages 5 --jsonl\n\nExit: 0 OK, 1 runtime/network, 2 usage/provider deferred, 3 login required, 4 not found, 130 cancelled.")]
pub struct Cli {
    #[arg(long, global = true)]
    pub json: bool,
    #[arg(long, global = true, env = "NEKOSTREAM_DATA_DIR")]
    pub data_dir: Option<PathBuf>,
    #[arg(long, global = true, env = "NEKOSTREAM_PLAYER_DIR")]
    pub player_dir: Option<PathBuf>,
    #[arg(long, global = true, default_value = "animevietsub")]
    pub provider: String,
    #[arg(long, global = true, help = "Explicit origin override; not persisted")]
    pub base_url: Option<String>,
    #[command(subcommand)]
    pub command: Option<Commands>,
}
#[derive(Subcommand, Debug)]
pub enum Commands {
    Search {
        query: String,
    },
    /// Browse the full provider catalog with page counts; upcoming includes unaired titles.
    Catalog {
        #[arg(long,default_value="latest",value_parser=["latest","trending","upcoming"])]
        section: String,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        page: u32,
    },
    Detail {
        id: String,
        #[arg(long)]
        enrich: bool,
    },
    Episodes {
        id: String,
    },
    Servers {
        episode: String,
    },
    Resolve {
        episode: String,
        #[arg(long, default_value = "HDX")]
        server: String,
    },
    Watch {
        id: String,
        #[arg(long)]
        episode: Option<u32>,
        /// Select an exact episode ID, including fractional episodes and specials.
        #[arg(long, conflicts_with = "episode")]
        episode_id: Option<String>,
        #[arg(long)]
        server: Option<String>,
        #[arg(long)]
        quality: Option<String>,
    },
    Scrape {
        #[command(subcommand)]
        command: ScrapeCommand,
    },
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Check or update a provider follow; repeated updates are idempotent.
    #[command(
        after_help = "Ví dụ:\n  nekostream --provider animevietsub follow <anime-id> --check --json\n  nekostream --provider anime47 follow <anime-id> --status plan_to_watch --json\n  nekostream --provider anime47 follow <anime-id> --remove --json\n  nekostream --provider animetvn follow <anime-id> --status watching --json\n\nAnime47: theo dõi mặc định thêm vào Đang xem; --status chọn danh sách trên tài khoản provider.\nAnimeTVN: theo dõi mặc định thêm vào Chưa xem; --status hỗ trợ plan_to_watch/watching/completed."
    )]
    Follow {
        id: String,
        #[arg(long, conflicts_with_all = ["remove", "dry_run", "status"])]
        check: bool,
        #[arg(long)]
        remove: bool,
        #[arg(long)]
        dry_run: bool,
        /// Provider list category; AnimeTVN supports watching/completed/plan_to_watch.
        #[arg(long, conflicts_with = "remove", value_parser = ["favorite", "watching", "completed", "on_hold", "dropped", "plan_to_watch"])]
        status: Option<String>,
    },
    Account {
        #[arg(value_parser=["favorites","history","following","watching","continue-watching","completed","plan_to_watch","on_hold","dropped","notifications"])]
        kind: String,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        page: u32,
        #[arg(long)]
        all: bool,
    },
    History {
        #[command(subcommand)]
        command: HistoryCommand,
    },
    Settings {
        #[command(subcommand)]
        command: SettingsCommand,
    },
    Domains {
        #[arg(long)]
        refresh: bool,
    },
    Doctor,
    Runtime {
        #[command(subcommand)]
        command: RuntimeCommand,
    },
    /// Install the latest native release and restart; --check only checks availability.
    Update {
        #[arg(long, alias = "check-only")]
        check: bool,
    },
}
#[derive(Subcommand, Debug)]
pub enum ScrapeCommand {
    Home {
        #[arg(long,default_value="latest",value_parser=["latest","trending","upcoming"])]
        section: String,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        page: u32,
    },
    Schedule,
    Genres,
    Genre {
        genre: String,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        page: u32,
    },
    Catalog {
        #[arg(long,default_value_t=5,value_parser=clap::value_parser!(u32).range(1..=1000))]
        max_pages: u32,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        start_page: u32,
        #[arg(long,default_value_t=2,value_parser=clap::value_parser!(u32).range(1..=4))]
        concurrency: u32,
        #[arg(long,default_value="latest",value_parser=["latest","trending","upcoming"])]
        section: String,
        #[arg(long)]
        jsonl: bool,
    },
}
#[derive(Subcommand, Debug)]
pub enum AuthCommand {
    #[command(group(clap::ArgGroup::new("account_identity").args(["email", "username"]).multiple(false)))]
    Login {
        /// AnimeHay account email; the password is read only from a private file.
        #[arg(long, requires = "password_file")]
        email: Option<String>,
        /// AnimeTVN account username; the password is read only from a private file.
        #[arg(long, requires = "password_file")]
        username: Option<String>,
        #[arg(long, requires = "account_identity")]
        password_file: Option<PathBuf>,
    },
    Status,
    Logout,
}
#[derive(Subcommand, Debug)]
pub enum HistoryCommand {
    List,
    Clear {
        #[arg(long)]
        yes: bool,
    },
}
#[derive(Subcommand, Debug)]
pub enum SettingsCommand {
    Show,
    Set {
        key: String,
        value: String,
    },
    Reset {
        #[arg(long)]
        yes: bool,
    },
}
#[derive(Subcommand, Debug)]
pub enum RuntimeCommand {
    Status,
    Install,
}
