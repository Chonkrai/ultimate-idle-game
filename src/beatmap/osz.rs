use std::fs::{self, File};
use std::io::{copy, BufReader};
use std::path::{Path, PathBuf};

use thiserror::Error;
use zip::ZipArchive;

use super::parse::{parse_osu_file, Beatmap, ParseError};

#[derive(Debug, Error)]
pub enum OszError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("parse: {0}")]
    Parse(#[from] ParseError),
    #[error("{0}")]
    Msg(String),
}

/// Extract `.osz` (zip) into `dest_dir/<folder_name>/` and parse all `.osu` diffs.
pub fn import_osz(osz_path: &Path, dest_root: &Path) -> Result<Vec<Beatmap>, OszError> {
    let file = File::open(osz_path)?;
    let mut archive = ZipArchive::new(BufReader::new(file))?;

    let stem = osz_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported");
    let dest = dest_root.join(sanitize_folder(stem));
    fs::create_dir_all(&dest)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().replace('\\', "/");
        if name.ends_with('/') {
            continue;
        }
        // Flatten nested zip folders to dest root (osz usually has files at root or one folder).
        let rel = Path::new(&name)
            .file_name()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(format!("file_{i}")));
        let out_path = dest.join(&rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&out_path)?;
        copy(&mut entry, &mut out)?;
    }

    scan_folder_for_maps(&dest)
}

pub fn scan_folder_for_maps(folder: &Path) -> Result<Vec<Beatmap>, OszError> {
    let mut maps = Vec::new();
    scan_recursive(folder, &mut maps)?;
    if maps.is_empty() {
        return Err(OszError::Msg(format!(
            "no .osu files found in {}",
            folder.display()
        )));
    }
    Ok(maps)
}

fn scan_recursive(dir: &Path, out: &mut Vec<Beatmap>) -> Result<(), OszError> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_recursive(&path, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("osu"))
            .unwrap_or(false)
        {
            match parse_osu_file(&path) {
                Ok(m) => out.push(m),
                Err(e) => eprintln!("skip {}: {e}", path.display()),
            }
        }
    }
    Ok(())
}

fn sanitize_folder(name: &str) -> String {
    name.chars()
        .map(|c| {
            if r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}
