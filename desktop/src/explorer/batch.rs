//! Ordered, bounded catalog exports in the CLI's JSON and JSONL formats.
use futures_util::{StreamExt, stream};
use nekostream::provider::ProviderClient;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};
use tokio::{fs, io::AsyncWriteExt};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub struct Export {
    pub directory: PathBuf,
    pub section: &'static str,
    pub start: u32,
    pub max_pages: u32,
    pub concurrency: u32,
    pub jsonl: bool,
    pub cancel: CancellationToken,
    pub progress: Arc<AtomicU32>,
}

#[derive(Debug)]
pub struct Report {
    pub path: PathBuf,
    pub pages: u32,
    pub count: usize,
    pub next: Option<u32>,
    pub partial: bool,
}

pub async fn run(client: &ProviderClient, config: &Export) -> Result<Report, String> {
    export(client.id(), config, |page| {
        client.catalog_listing(config.section, page)
    })
    .await
}

async fn export<F: Future<Output = Result<Value, String>>>(
    provider: &str,
    config: &Export,
    fetch: impl Fn(u32) -> F,
) -> Result<Report, String> {
    let end = config
        .start
        .checked_add(config.max_pages)
        .ok_or("export_config")?;
    if config.start == 0
        || !(1..=1000).contains(&config.max_pages)
        || !(1..=4).contains(&config.concurrency)
        || !matches!(config.section, "latest" | "trending" | "upcoming")
        || (provider == "animehay" && config.section == "upcoming")
    {
        return Err("export_config".into());
    }
    if config.cancel.is_cancelled() {
        return Err("cancelled".into());
    }
    fs::create_dir_all(&config.directory)
        .await
        .map_err(|_| "export_io")?;
    // A dropped worker must never leave an incomplete file under the final name.
    let (handle, staging) = tempfile::Builder::new()
        .prefix(&format!("{provider}-{}-p{}-", config.section, config.start))
        .suffix(".part")
        .tempfile_in(&config.directory)
        .map_err(|_| "export_io")?
        .into_parts();
    let path = staging.with_extension(if config.jsonl { "jsonl" } else { "json" });
    let mut file = fs::File::from_std(handle);
    if !config.jsonl {
        file.write_all(br#"{"items":["#)
            .await
            .map_err(|_| "export_io")?;
    }
    let mut report = Report {
        path,
        pages: 0,
        count: 0,
        next: Some(config.start),
        partial: false,
    };
    let mut seen = HashSet::new();
    // Later pages can finish first. Commit only a contiguous prefix so the
    // first uncommitted page is always a valid resume point.
    let mut pages =
        stream::iter((config.start..end).map(fetch)).buffered(config.concurrency as usize);
    for page in config.start..end {
        let result = tokio::select! {
            biased;
            _ = config.cancel.cancelled() => None,
            result = pages.next() => result,
        };
        let Some(Ok(data)) = result else {
            report.partial = true;
            break;
        };
        let pagination = &data["pagination"];
        let Some(items) = data["items"].as_array().filter(|_| {
            pagination["currentPage"]
                .as_u64()
                .is_none_or(|n| n == u64::from(page))
        }) else {
            report.partial = true;
            break;
        };
        let mut lines = Vec::new();
        for item in items {
            if let Some(id) = item["id"].as_str()
                && !id.is_empty()
                && seen.insert(id.to_owned())
            {
                if config.jsonl {
                    let row = json!({"schemaVersion":1,"status":"ok","page":page,"data":item});
                    serde_json::to_writer(&mut lines, &row).map_err(|_| "export_io")?;
                    lines.push(b'\n');
                } else {
                    if seen.len() > 1 {
                        lines.push(b',');
                    }
                    serde_json::to_writer(&mut lines, item).map_err(|_| "export_io")?;
                }
            }
        }
        // Observe cancellation between pages only. Never split a record
        // or advertise a page that has not been flushed to the output file.
        file.write_all(&lines).await.map_err(|_| "export_io")?;
        file.flush().await.map_err(|_| "export_io")?;
        report.pages += 1;
        report.count = seen.len();
        config.progress.store(report.pages, Ordering::Relaxed);
        if lines.is_empty()
            || pagination["totalPages"]
                .as_u64()
                .is_some_and(|last| u64::from(page) >= last)
        {
            report.next = None;
            break;
        }
        report.next = Some(page + 1);
    }
    if !config.jsonl {
        let next = config.start + report.pages;
        let summary = json!({
            "pages": report.pages, "items": report.count, "nextPage": next,
            "limitReached": report.pages >= config.max_pages, "partial": report.partial,
            "resume": format!("nekostream --provider {provider} scrape catalog --section {} --start-page {next} --max-pages {} --jsonl", config.section, config.max_pages),
        });
        let footer = format!("],\"pagination\":{summary}}}\n");
        file.write_all(footer.as_bytes())
            .await
            .map_err(|_| "export_io")?;
        file.flush().await.map_err(|_| "export_io")?;
    }
    drop(file);
    staging
        .persist_noclobber(&report.path)
        .map_err(|_| "export_io")?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(dir: &tempfile::TempDir) -> Export {
        Export {
            directory: dir.path().join("exports"),
            section: "latest",
            start: 8,
            max_pages: 3,
            concurrency: 2,
            jsonl: true,
            cancel: CancellationToken::new(),
            progress: Arc::default(),
        }
    }

    #[tokio::test]
    async fn ordered_jsonl_preserves_first_occurrence_and_stops_at_duplicate_page() {
        let temp = tempfile::tempdir().unwrap();
        let cfg = config(&temp);
        let report = export("anime47", &cfg, |page| async move {
            if page == 8 {
                tokio::task::yield_now().await;
            }
            Ok(match page {
                8 => json!({"items":[{"id":"a","title":"Tập\n1"}]}),
                9 => json!({"items":[{"id":"a"},{"id":"b"},{"id":""}]}),
                _ => json!({"items":[{"id":"b"}]}),
            })
        })
        .await
        .unwrap();
        assert_eq!(
            (report.pages, report.count, report.next, report.partial),
            (3, 2, None, false)
        );
        assert_eq!(cfg.progress.load(Ordering::Relaxed), 3);
        let text = fs::read_to_string(report.path).await.unwrap();
        let rows: Vec<Value> = text
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(
            rows,
            [
                json!({"schemaVersion":1,"status":"ok","page":8,"data":{"id":"a","title":"Tập\n1"}}),
                json!({"schemaVersion":1,"status":"ok","page":9,"data":{"id":"b"}}),
            ]
        );
    }

    #[tokio::test]
    async fn cancellation_and_faults_leave_a_resumable_prefix() {
        let temp = tempfile::tempdir().unwrap();
        for cause in ["cancel", "network", "wrong_page", "invalid"] {
            let mut cfg = config(&temp);
            cfg.concurrency = 1;
            let cancel = &cfg.cancel;
            let report = export("animetvn", &cfg, |page| async move {
                if page == 8 {
                    return Ok(json!({"items":[{"id":"a"}]}));
                }
                match cause {
                    "cancel" => {
                        cancel.cancel();
                        std::future::pending().await
                    }
                    "network" => Err("offline".into()),
                    "wrong_page" => Ok(json!({"items":[],"pagination":{"currentPage":1}})),
                    _ => Ok(Value::Null),
                }
            })
            .await
            .unwrap();
            assert_eq!(
                (report.pages, report.count, report.next, report.partial),
                (1, 1, Some(9), true)
            );
            assert_eq!(cfg.progress.load(Ordering::Relaxed), 1);
            assert_eq!(
                fs::read_to_string(report.path)
                    .await
                    .unwrap()
                    .lines()
                    .count(),
                1
            );
        }
    }

    #[tokio::test]
    async fn json_includes_resume_summary_after_partial_results() {
        let temp = tempfile::tempdir().unwrap();
        let cfg = Export {
            jsonl: false,
            ..config(&temp)
        };
        let report = export("anime47", &cfg, |page| async move {
            match page {
                8 => Ok(json!({"items":[{"id":"a"},{"id":"b"}]})),
                9 => Ok(json!({"items":[{"id":"a"},{"id":"c"}]})),
                _ => Err("interrupted".into()),
            }
        })
        .await
        .unwrap();
        assert_eq!(report.path.extension().unwrap(), "json");
        let text = fs::read(report.path).await.unwrap();
        let data: Value = serde_json::from_slice(&text).unwrap();
        assert_eq!(data["items"], json!([{"id":"a"},{"id":"b"},{"id":"c"}]));
        let paging = &data["pagination"];
        assert_eq!(paging["partial"], true);
        assert_eq!(paging["pages"], 2);
        assert_eq!(paging["items"], 3);
        assert_eq!(paging["nextPage"], 10);
        assert!(
            paging["resume"]
                .as_str()
                .unwrap()
                .contains("--start-page 10")
        );
    }

    #[tokio::test]
    async fn a_dropped_export_never_publishes_unfinished_json() {
        let temp = tempfile::tempdir().unwrap();
        let cfg = Export {
            jsonl: false,
            concurrency: 1,
            ..config(&temp)
        };
        let second_page = tokio::sync::Notify::new();
        let notify = &second_page;
        tokio::select! {
            _ = second_page.notified() => (),
            _ = export("anime47", &cfg, |page| async move {
                if page == 8 {
                    return Ok(json!({"items":[{"id":"a"}]}));
                }
                notify.notify_one();
                std::future::pending().await
            }) => panic!("export should await the next page"),
        }
        assert_eq!(cfg.progress.load(Ordering::Relaxed), 1);
        assert_eq!(std::fs::read_dir(&cfg.directory).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn exports_stop_on_known_last_page_or_offer_the_next_batch() {
        let temp = tempfile::tempdir().unwrap();
        for (last, next) in [(9, None), (10, Some(10))] {
            let cfg = Export {
                max_pages: 2,
                ..config(&temp)
            };
            let report = export("anime47", &cfg, |page| async move {
                Ok(json!({"items":[{"id":page.to_string()}],"pagination":{"currentPage":page,"totalPages":last}}))
            }).await.unwrap();
            assert_eq!(
                (report.pages, report.count, report.next, report.partial),
                (2, 2, next, false)
            );
        }
    }

    #[tokio::test]
    async fn existing_export_is_never_replaced() {
        let temp = tempfile::tempdir().unwrap();
        let cfg = Export {
            max_pages: 1,
            ..config(&temp)
        };
        let dir = &cfg.directory;
        let result = export("anime47", &cfg, |_| async {
            let staging = std::fs::read_dir(dir)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            std::fs::write(staging.with_extension("jsonl"), b"keep").unwrap();
            Ok(json!({"items":[]}))
        })
        .await;
        assert_eq!(result.unwrap_err(), "export_io");
        let mut files = std::fs::read_dir(dir).unwrap();
        assert_eq!(
            std::fs::read(files.next().unwrap().unwrap().path()).unwrap(),
            b"keep"
        );
        assert!(files.next().is_none());
    }

    #[tokio::test]
    async fn invalid_bounds_do_not_create_files_or_fetch() {
        let temp = tempfile::tempdir().unwrap();
        for (start, max_pages, concurrency) in [
            (0, 1, 2),
            (1, 1001, 2),
            (1, 1, 5),
            (1, 1, 0),
            (u32::MAX, 1, 2),
        ] {
            let cfg = Export {
                start,
                max_pages,
                concurrency,
                ..config(&temp)
            };
            assert!(
                export("anime47", &cfg, |_| async { unreachable!() })
                    .await
                    .is_err()
            );
            assert!(!cfg.directory.exists());
        }
    }
}
