use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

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
            user_agent: "osu-idle/0.3 (+https://github.com/Chonkrai/ultimate-idle-game)".into(),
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

pub fn download_set_to_cache(
    cfg: &MirrorConfig,
    set_id: i64,
    cache_dir: &PathBuf,
) -> Result<Vec<Beatmap>, MirrorError> {
    fs::create_dir_all(cache_dir)?;
    let cached_osz = cache_dir.join(format!("{set_id}.osz"));
    if !cached_osz.exists() {
        let url = cfg.download_url.replace("{set_id}", &set_id.to_string());
        let bytes = http_get_bytes(cfg, &url)?;
        // Basic zip magic check
        if bytes.len() < 4 || &bytes[0..2] != b"PK" {
            return Err(MirrorError::Parse(
                "download did not look like a .osz zip (check mirror URL / network)".into(),
            ));
        }
        let mut f = File::create(&cached_osz)?;
        f.write_all(&bytes)?;
    }
    let maps = import_osz(&cached_osz, cache_dir)?;
    Ok(maps)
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

fn http_get_bytes(cfg: &MirrorConfig, url: &str) -> Result<Vec<u8>, MirrorError> {
    let resp = ureq::get(url)
        .set("User-Agent", &cfg.user_agent)
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| MirrorError::Network(e.to_string()))?;
    if !(200..300).contains(&resp.status()) {
        return Err(MirrorError::Network(format!("HTTP {}", resp.status())));
    }
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| MirrorError::Network(e.to_string()))?;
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
