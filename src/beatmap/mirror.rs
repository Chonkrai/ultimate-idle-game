use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use serde::Deserialize;
use thiserror::Error;

use super::osz::{import_osz, OszError};
use super::parse::Beatmap;

#[derive(Clone, Debug, Deserialize)]
pub struct MirrorConfig {
    pub user_agent: String,
    pub search_url: String,
    pub download_url: String,
    /// Optional set-info endpoint (forward-compat; unused at runtime today).
    #[serde(default)]
    #[allow(dead_code)]
    pub set_info_url: String,
}

impl Default for MirrorConfig {
    fn default() -> Self {
        Self {
            user_agent: "osu-idle/0.3.1 (+https://github.com/Chonkrai/ultimate-idle-game)".into(),
            search_url:
                "https://mirror.hinamizawa.ai/api/v1/hinai/search?query={query}&mode=0&status=1&amount={amount}"
                    .into(),
            download_url: "https://mirror.hinamizawa.ai/api/v1/hinai/d/{set_id}n".into(),
            set_info_url: "https://mirror.hinamizawa.ai/api/v1/hinai/s/{set_id}?pp=true".into(),
        }
    }
}

impl MirrorConfig {
    pub fn load() -> Self {
        let candidates = [
            PathBuf::from("config/maps-mirror.json"),
            dirs::data_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("osu-idle")
                .join("maps-mirror.json"),
        ];
        for path in candidates {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(cfg) = serde_json::from_str::<MirrorConfig>(&raw) {
                    return cfg;
                }
            }
        }
        Self::default()
    }
}

#[derive(Clone, Debug)]
pub struct MirrorSearchHit {
    pub set_id: i64,
    pub artist: String,
    pub title: String,
    pub creator: String,
    pub difficulties: Vec<MirrorDiff>,
}

#[derive(Clone, Debug)]
pub struct MirrorDiff {
    pub version: String,
    pub stars: f64,
    #[allow(dead_code)]
    pub mode: i32,
}

#[derive(Debug, Error)]
pub enum MirrorError {
    #[error("network: {0}")]
    Network(String),
    #[error("parse: {0}")]
    Parse(String),
    #[error(transparent)]
    Osz(#[from] OszError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("cancelled")]
    Cancelled,
}

/// Progress / completion events from background mirror jobs (UI polls these).
#[derive(Debug)]
pub enum MirrorJobEvent {
    SearchFinished(Result<Vec<MirrorSearchHit>, String>),
    DownloadProgress {
        #[allow(dead_code)]
        set_id: i64,
        received: u64,
        total: Option<u64>,
    },
    DownloadImporting {
        #[allow(dead_code)]
        set_id: i64,
    },
    DownloadFinished {
        set_id: i64,
        result: Result<usize, String>,
    },
}

/// Handle for an in-flight mirror search or download on a worker thread.
pub struct MirrorJobHandle {
    pub rx: Receiver<MirrorJobEvent>,
    cancel: std::sync::Arc<AtomicBool>,
    pub kind: MirrorJobKind,
    pub set_id: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorJobKind {
    Search,
    Download,
}

impl MirrorJobHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

pub fn search_mirror(cfg: &MirrorConfig, query: &str, amount: u32) -> Result<Vec<MirrorSearchHit>, MirrorError> {
    let q = urlencoding_lite(query);
    let url = cfg
        .search_url
        .replace("{query}", &q)
        .replace("{amount}", &amount.to_string());

    let body = http_get_text(cfg, &url)?;
    parse_search_json(&body)
}

/// Spawn search on a background thread. Does not block the caller.
pub fn spawn_search(cfg: MirrorConfig, query: String, amount: u32) -> MirrorJobHandle {
    let (tx, rx) = mpsc::channel();
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let cancel_thread = cancel.clone();
    thread::Builder::new()
        .name("mirror-search".into())
        .spawn(move || {
            if cancel_thread.load(Ordering::SeqCst) {
                let _ = tx.send(MirrorJobEvent::SearchFinished(Err("cancelled".into())));
                return;
            }
            let result = search_mirror(&cfg, &query, amount).map_err(|e| e.to_string());
            if cancel_thread.load(Ordering::SeqCst) {
                let _ = tx.send(MirrorJobEvent::SearchFinished(Err("cancelled".into())));
                return;
            }
            let _ = tx.send(MirrorJobEvent::SearchFinished(result));
        })
        .expect("spawn mirror-search");
    MirrorJobHandle {
        rx,
        cancel,
        kind: MirrorJobKind::Search,
        set_id: None,
    }
}

fn download_set_to_cache_progressive(
    cfg: &MirrorConfig,
    set_id: i64,
    cache_dir: &PathBuf,
    progress: Option<&Sender<MirrorJobEvent>>,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Beatmap>, MirrorError> {
    if cancelled(cancel) {
        return Err(MirrorError::Cancelled);
    }
    fs::create_dir_all(cache_dir)?;
    let cached_osz = cache_dir.join(format!("{set_id}.osz"));
    if !cached_osz.exists() {
        let url = cfg.download_url.replace("{set_id}", &set_id.to_string());
        let bytes = http_get_bytes_progressive(cfg, &url, set_id, progress, cancel)?;
        if cancelled(cancel) {
            return Err(MirrorError::Cancelled);
        }
        // Basic zip magic check
        if bytes.len() < 4 || &bytes[0..2] != b"PK" {
            return Err(MirrorError::Parse(
                "download did not look like a .osz zip (check mirror URL / network)".into(),
            ));
        }
        let mut f = File::create(&cached_osz)?;
        f.write_all(&bytes)?;
    }
    if let Some(tx) = progress {
        let _ = tx.send(MirrorJobEvent::DownloadImporting { set_id });
    }
    if cancelled(cancel) {
        return Err(MirrorError::Cancelled);
    }
    let maps = import_osz(&cached_osz, cache_dir)?;
    Ok(maps)
}

/// Spawn download+import on a background thread with progress events.
pub fn spawn_download(cfg: MirrorConfig, set_id: i64, cache_dir: PathBuf) -> MirrorJobHandle {
    let (tx, rx) = mpsc::channel();
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let cancel_thread = cancel.clone();
    thread::Builder::new()
        .name("mirror-download".into())
        .spawn(move || {
            let result = download_set_to_cache_progressive(
                &cfg,
                set_id,
                &cache_dir,
                Some(&tx),
                Some(cancel_thread.as_ref()),
            );
            let mapped = match result {
                Ok(maps) => Ok(maps.len()),
                Err(MirrorError::Cancelled) => Err("cancelled".into()),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(MirrorJobEvent::DownloadFinished {
                set_id,
                result: mapped,
            });
        })
        .expect("spawn mirror-download");
    MirrorJobHandle {
        rx,
        cancel,
        kind: MirrorJobKind::Download,
        set_id: Some(set_id),
    }
}

fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel
        .map(|c| c.load(Ordering::SeqCst))
        .unwrap_or(false)
}

fn http_get_text(cfg: &MirrorConfig, url: &str) -> Result<String, MirrorError> {
    let resp = ureq::get(url)
        .set("User-Agent", &cfg.user_agent)
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| MirrorError::Network(e.to_string()))?;
    if !(200..300).contains(&resp.status()) {
        return Err(MirrorError::Network(format!("HTTP {}", resp.status())));
    }
    resp.into_string()
        .map_err(|e| MirrorError::Network(e.to_string()))
}

fn http_get_bytes_progressive(
    cfg: &MirrorConfig,
    url: &str,
    set_id: i64,
    progress: Option<&Sender<MirrorJobEvent>>,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>, MirrorError> {
    if cancelled(cancel) {
        return Err(MirrorError::Cancelled);
    }
    let resp = ureq::get(url)
        .set("User-Agent", &cfg.user_agent)
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| MirrorError::Network(e.to_string()))?;
    if !(200..300).contains(&resp.status()) {
        return Err(MirrorError::Network(format!("HTTP {}", resp.status())));
    }
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok());
    if let Some(tx) = progress {
        let _ = tx.send(MirrorJobEvent::DownloadProgress {
            set_id,
            received: 0,
            total,
        });
    }

    let mut reader = resp.into_reader();
    let mut bytes = if let Some(n) = total {
        Vec::with_capacity(n.min(64 * 1024 * 1024) as usize)
    } else {
        Vec::with_capacity(256 * 1024)
    };
    let mut buf = [0u8; 64 * 1024];
    let mut last_report = 0u64;
    loop {
        if cancelled(cancel) {
            return Err(MirrorError::Cancelled);
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| MirrorError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        let received = bytes.len() as u64;
        // Throttle UI progress spam (~every 256 KiB or first/last chunk).
        if progress.is_some() && (received == n as u64 || received - last_report >= 256 * 1024) {
            last_report = received;
            if let Some(tx) = progress {
                let _ = tx.send(MirrorJobEvent::DownloadProgress {
                    set_id,
                    received,
                    total,
                });
            }
        }
    }
    if let Some(tx) = progress {
        let _ = tx.send(MirrorJobEvent::DownloadProgress {
            set_id,
            received: bytes.len() as u64,
            total,
        });
    }
    Ok(bytes)
}

fn parse_search_json(body: &str) -> Result<Vec<MirrorSearchHit>, MirrorError> {
    // CheeseGull-style: either array of sets, or { result: [...] }, or nested Children.
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| MirrorError::Parse(e.to_string()))?;

    let arr = if let Some(a) = value.as_array() {
        a.clone()
    } else if let Some(a) = value.get("result").and_then(|v| v.as_array()) {
        a.clone()
    } else if let Some(a) = value.get("sets").and_then(|v| v.as_array()) {
        a.clone()
    } else {
        return Err(MirrorError::Parse(
            "unexpected search JSON shape (swap mirror URL in config/maps-mirror.json)".into(),
        ));
    };

    let mut out = Vec::new();
    for item in arr {
        let set_id = item
            .get("SetID")
            .or_else(|| item.get("Id"))
            .or_else(|| item.get("id"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if set_id <= 0 {
            continue;
        }
        let artist = json_str(&item, &["Artist", "artist"]);
        let title = json_str(&item, &["Title", "title"]);
        let creator = json_str(&item, &["Creator", "creator", "mapper"]);
        let mut difficulties = Vec::new();
        let children = item
            .get("ChildrenBeatmaps")
            .or_else(|| item.get("Children"))
            .or_else(|| item.get("beatmaps"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for c in children {
            let mode = c
                .get("Mode")
                .or_else(|| c.get("mode"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            if mode != 0 {
                continue; // std only
            }
            let version = json_str(&c, &["DiffName", "Version", "version", "difficulty"]);
            let stars = c
                .get("DifficultyRating")
                .or_else(|| c.get("Difficultyrating"))
                .or_else(|| c.get("stars"))
                .or_else(|| c.get("star_rating"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            difficulties.push(MirrorDiff {
                version,
                stars,
                mode,
            });
        }
        if difficulties.is_empty() {
            difficulties.push(MirrorDiff {
                version: "Unknown".into(),
                stars: 0.0,
                mode: 0,
            });
        }
        out.push(MirrorSearchHit {
            set_id,
            artist,
            title,
            creator,
            difficulties,
        });
    }
    Ok(out)
}

fn json_str(v: &serde_json::Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(|x| x.as_str()) {
            return s.to_string();
        }
    }
    String::new()
}

/// Minimal URL encoding for query strings (no extra crate).
fn urlencoding_lite(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    fn serve_bytes_once(body: &'static [u8], content_length: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let len_hdr = if content_length {
                format!("Content-Length: {}\r\n", body.len())
            } else {
                String::new()
            };
            let header = format!(
                "HTTP/1.1 200 OK\r\nConnection: close\r\n{len_hdr}\r\n"
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(body);
        });
        format!("http://{addr}/file")
    }

    #[test]
    fn progressive_download_reports_and_reads() {
        // Minimal PK zip magic + padding so progress throttling still ends cleanly.
        let mut body = vec![b'P', b'K'];
        body.extend(std::iter::repeat(0u8).take(300_000));
        let body_static: &'static [u8] = Box::leak(body.into_boxed_slice());
        let url = serve_bytes_once(body_static, true);
        let cfg = MirrorConfig {
            user_agent: "test".into(),
            search_url: String::new(),
            download_url: url.clone(),
            set_info_url: String::new(),
        };
        let (tx, rx) = mpsc::channel();
        let bytes = http_get_bytes_progressive(&cfg, &url, 42, Some(&tx), None).unwrap();
        assert_eq!(bytes.len(), body_static.len());
        assert_eq!(&bytes[0..2], b"PK");
        let mut saw_progress = false;
        while let Ok(ev) = rx.try_recv() {
            if let MirrorJobEvent::DownloadProgress {
                set_id,
                received,
                total,
            } = ev
            {
                assert_eq!(set_id, 42);
                assert!(received <= body_static.len() as u64);
                assert_eq!(total, Some(body_static.len() as u64));
                saw_progress = true;
            }
        }
        assert!(saw_progress);
    }

    #[test]
    fn progressive_download_respects_cancel() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            // Large body so cancel can fire mid-read.
            let body = vec![0u8; 8 * 1024 * 1024];
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            // Slow-ish write
            for chunk in body.chunks(64 * 1024) {
                let _ = stream.write_all(chunk);
                thread::sleep(Duration::from_millis(5));
            }
        });
        let url = format!("http://{addr}/big");
        let cfg = MirrorConfig {
            user_agent: "test".into(),
            search_url: String::new(),
            download_url: url.clone(),
            set_info_url: String::new(),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_flag = cancel.clone();
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            cancel_flag.store(true, Ordering::SeqCst);
        });
        let err = http_get_bytes_progressive(&cfg, &url, 1, None, Some(cancel.as_ref()))
            .expect_err("should cancel");
        assert!(matches!(err, MirrorError::Cancelled));
        handle.join().unwrap();
    }

    #[test]
    fn parse_search_json_cheese_gull_array() {
        let body = r#"[{"SetID":123,"Artist":"A","Title":"T","Creator":"C","ChildrenBeatmaps":[{"Mode":0,"DiffName":"Easy","DifficultyRating":1.5}]}]"#;
        let hits = parse_search_json(body).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].set_id, 123);
        assert_eq!(hits[0].difficulties[0].version, "Easy");
    }

    /// Live network smoke (ignored by default). Run with:
    /// `cargo test beatmap::mirror::tests::live_spawn_search_smoke -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_spawn_search_smoke() {
        let cfg = MirrorConfig::default();
        let started = std::time::Instant::now();
        let handle = spawn_search(cfg, "freedom".into(), 3);
        assert!(
            started.elapsed() < Duration::from_millis(50),
            "spawn_search blocked caller"
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let mut result = None;
        while std::time::Instant::now() < deadline {
            while let Ok(ev) = handle.rx.try_recv() {
                if let MirrorJobEvent::SearchFinished(r) = ev {
                    result = Some(r);
                }
            }
            if result.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let hits = result
            .expect("search did not finish")
            .expect("search error");
        assert!(!hits.is_empty(), "expected at least one hit");
        eprintln!("live search returned {} sets", hits.len());
    }

    #[test]
    fn spawn_download_is_nonblocking_and_reports_finish() {
        // PK magic only — import will fail after download; we still prove the worker
        // runs off-thread and delivers progress + a terminal event.
        let mut body = vec![b'P', b'K'];
        body.extend(std::iter::repeat(0u8).take(8_000));
        let body_static: &'static [u8] = Box::leak(body.into_boxed_slice());
        let url = serve_bytes_once(body_static, true);
        let cfg = MirrorConfig {
            user_agent: "test".into(),
            search_url: String::new(),
            download_url: url,
            set_info_url: String::new(),
        };
        let dir = std::env::temp_dir().join(format!(
            "osu-idle-mirror-smoke-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let started = std::time::Instant::now();
        let handle = spawn_download(cfg, 99, dir.clone());
        // Returning quickly means we did not block on the HTTP body in this thread.
        assert!(
            started.elapsed() < Duration::from_millis(200),
            "spawn_download blocked the caller"
        );
        let mut saw_progress = false;
        let mut finished = None;
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            while let Ok(ev) = handle.rx.try_recv() {
                match ev {
                    MirrorJobEvent::DownloadProgress { .. } => saw_progress = true,
                    MirrorJobEvent::DownloadFinished { set_id, result } => {
                        assert_eq!(set_id, 99);
                        finished = Some(result);
                    }
                    MirrorJobEvent::DownloadImporting { .. } => {}
                    MirrorJobEvent::SearchFinished(_) => panic!("unexpected search event"),
                }
            }
            if finished.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(saw_progress, "expected progress events");
        let result = finished.expect("download worker did not finish");
        // Fake PK body is not a valid .osz; worker must still terminate cleanly.
        assert!(result.is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
