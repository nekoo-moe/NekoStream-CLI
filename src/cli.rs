use clap::{Parser, Subcommand};
use std::path::PathBuf;
#[derive(Parser, Debug)]
#[command(name="nekostream", version=env!("CARGO_PKG_VERSION"), about="Tìm, scrape và xem AnimeVietsub/Anime47; HDX/DU giữ iframe.", after_help="Ví dụ:\n  nekostream search \"one piece\" --json\n  nekostream watch <anime-id> --episode 1 --server HDX\n  nekostream scrape catalog --max-pages 5 --jsonl\n\nExit: 0 OK, 1 runtime/network, 2 usage/provider deferred, 3 login required, 4 not found, 130 cancelled.")]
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
    Account {
        #[arg(value_parser=["favorites","history","following","watching","completed","plan_to_watch","on_hold","dropped","notifications"])]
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
    Login,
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
