use std::fs;
use std::path::{Path, PathBuf};

use super::osz::{import_osz, scan_folder_for_maps, OszError};
use super::parse::Beatmap;

#[derive(Clone, Debug)]
pub struct BeatmapEntry {
    pub map: Beatmap,
    pub source: MapSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapSource {
    LocalImport,
    SongsFolder,
    MirrorCache,
}

pub struct MapLibrary {
    pub root: PathBuf,
    pub entries: Vec<BeatmapEntry>,
    pub filter: String,
    pub status: String,
}

impl MapLibrary {
    pub fn open() -> Self {
        let root = maps_root();
        let _ = fs::create_dir_all(root.join("imported"));
        let _ = fs::create_dir_all(root.join("mirror"));
        let mut lib = Self {
            root,
            entries: Vec::new(),
            filter: String::new(),
            status: String::new(),
        };
        lib.rescan();
        lib
    }

    pub fn rescan(&mut self) {
        self.entries.clear();
        let imported = self.root.join("imported");
        let mirror = self.root.join("mirror");
        for (dir, source) in [
            (imported, MapSource::LocalImport),
            (mirror, MapSource::MirrorCache),
        ] {
            if let Ok(maps) = scan_folder_for_maps(&dir) {
                for map in maps {
                    self.entries.push(BeatmapEntry { map, source: source.clone() });
                }
            }
        }
        // Also scan optional Songs junction
        let songs_link = self.root.join("songs-link.txt");
        if let Ok(path) = fs::read_to_string(songs_link) {
            let path = PathBuf::from(path.trim());
            if path.is_dir() {
                if let Ok(maps) = scan_folder_for_maps(&path) {
                    for map in maps {
                        self.entries.push(BeatmapEntry {
                            map,
                            source: MapSource::SongsFolder,
                        });
                    }
                }
            }
        }
        self.entries.sort_by(|a, b| {
            a.map
                .display_artist()
                .to_lowercase()
                .cmp(&b.map.display_artist().to_lowercase())
                .then(
                    a.map
                        .display_title()
                        .to_lowercase()
                        .cmp(&b.map.display_title().to_lowercase()),
                )
                .then(a.map.star_rating.partial_cmp(&b.map.star_rating).unwrap_or(std::cmp::Ordering::Equal))
        });
        self.status = format!("{} difficulties in library", self.entries.len());
    }

    pub fn filtered(&self) -> Vec<&BeatmapEntry> {
        let q = self.filter.trim().to_lowercase();
        if q.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|e| {
                let hay = format!(
                    "{} {} {} {} {}",
                    e.map.display_artist(),
                    e.map.display_title(),
                    e.map.creator,
                    e.map.version,
                    e.map.star_rating
                )
                .to_lowercase();
                hay.contains(&q)
            })
            .collect()
    }

    pub fn import_osz_file(&mut self, path: &Path) -> Result<usize, OszError> {
        let dest = self.root.join("imported");
        let maps = import_osz(path, &dest)?;
        let n = maps.len();
        self.rescan();
        self.status = format!("Imported {n} difficulties from {}", path.display());
        Ok(n)
    }

    pub fn set_songs_folder(&mut self, path: &Path) -> Result<(), OszError> {
        if !path.is_dir() {
            return Err(OszError::Msg("not a folder".into()));
        }
        fs::write(self.root.join("songs-link.txt"), path.to_string_lossy().as_bytes())?;
        self.rescan();
        self.status = format!("Linked Songs folder: {}", path.display());
        Ok(())
    }

    pub fn mirror_cache_dir(&self) -> PathBuf {
        self.root.join("mirror")
    }
}

pub fn maps_root() -> PathBuf {
    let base = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("osu-idle")
        .join("maps");
    let _ = fs::create_dir_all(&base);
    base
}
