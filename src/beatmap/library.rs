use std::fs;
use std::path::{Path, PathBuf};

use super::osz::{import_osz, scan_folder_for_maps, OszError};
use super::parse::Beatmap;

#[derive(Clone, Debug)]
pub struct BeatmapEntry {
    pub map: Beatmap,
    /// Import origin (library bookkeeping; UI may ignore).
    #[allow(dead_code)]
    pub source: MapSource,
    /// Cached map key — avoids `format!` every hub row/frame.
    pub key: String,
    /// Lowercased search blob built once at insert — hub filter is O(entries) string contains only.
    pub search_hay: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapSource {
    LocalImport,
    SongsFolder,
    MirrorCache,
}

/// How the song-select library list is ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibrarySort {
    /// Easiest → hardest (default for song select).
    #[default]
    StarsAsc,
    /// Hardest → easiest.
    StarsDesc,
    Artist,
    Title,
}

impl LibrarySort {
    pub const ALL: [LibrarySort; 4] = [
        LibrarySort::StarsAsc,
        LibrarySort::StarsDesc,
        LibrarySort::Artist,
        LibrarySort::Title,
    ];

    pub fn label(self) -> &'static str {
        match self {
            // ASCII hyphen — egui default fonts lack → and show a tofu box.
            LibrarySort::StarsAsc => "★ Low - High",
            LibrarySort::StarsDesc => "★ High - Low",
            LibrarySort::Artist => "Artist",
            LibrarySort::Title => "Title",
        }
    }
}

pub struct MapLibrary {
    pub root: PathBuf,
    pub entries: Vec<BeatmapEntry>,
    pub filter: String,
    pub sort: LibrarySort,
    pub status: String,
    /// Bumped on rescan / sort so filtered index cache invalidates.
    revision: u64,
    cached_filter: String,
    cached_revision: u64,
    cached_indices: Vec<usize>,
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
            sort: LibrarySort::default(),
            status: String::new(),
            revision: 0,
            cached_filter: String::new(),
            cached_revision: u64::MAX,
            cached_indices: Vec::new(),
        };
        lib.rescan();
        lib
    }

    pub fn set_sort(&mut self, sort: LibrarySort) {
        if self.sort != sort {
            self.sort = sort;
            self.sort_entries();
            self.revision = self.revision.wrapping_add(1);
        }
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
                    self.entries.push(BeatmapEntry::from_map(map, source.clone()));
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
                        self.entries.push(BeatmapEntry::from_map(map, MapSource::SongsFolder));
                    }
                }
            }
        }
        self.sort_entries();
        self.revision = self.revision.wrapping_add(1);
        self.status = format!("{} difficulties in library", self.entries.len());
    }

    /// Cached filtered indices for the hub list. Rebuilds only when filter/library revision changes.
    pub fn filtered_indices(&mut self) -> &[usize] {
        if self.cached_revision == self.revision && self.cached_filter == self.filter {
            return &self.cached_indices;
        }
        let q = self.filter.trim().to_lowercase();
        self.cached_indices.clear();
        if q.is_empty() {
            self.cached_indices.extend(0..self.entries.len());
        } else {
            for (i, e) in self.entries.iter().enumerate() {
                if e.search_hay.contains(&q) {
                    self.cached_indices.push(i);
                }
            }
        }
        self.cached_filter = self.filter.clone();
        self.cached_revision = self.revision;
        &self.cached_indices
    }

    fn sort_entries(&mut self) {
        match self.sort {
            LibrarySort::StarsAsc => {
                self.entries.sort_by(|a, b| {
                    a.map
                        .star_rating
                        .partial_cmp(&b.map.star_rating)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(artist_cmp(a, b))
                        .then(title_cmp(a, b))
                });
            }
            LibrarySort::StarsDesc => {
                self.entries.sort_by(|a, b| {
                    b.map
                        .star_rating
                        .partial_cmp(&a.map.star_rating)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(artist_cmp(a, b))
                        .then(title_cmp(a, b))
                });
            }
            LibrarySort::Artist => {
                self.entries.sort_by(|a, b| {
                    artist_cmp(a, b)
                        .then(title_cmp(a, b))
                        .then(
                            a.map
                                .star_rating
                                .partial_cmp(&b.map.star_rating)
                                .unwrap_or(std::cmp::Ordering::Equal),
                        )
                });
            }
            LibrarySort::Title => {
                self.entries.sort_by(|a, b| {
                    title_cmp(a, b).then(artist_cmp(a, b)).then(
                        a.map
                            .star_rating
                            .partial_cmp(&b.map.star_rating)
                            .unwrap_or(std::cmp::Ordering::Equal),
                    )
                });
            }
        }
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
        fs::write(
            self.root.join("songs-link.txt"),
            path.to_string_lossy().as_bytes(),
        )?;
        self.rescan();
        self.status = format!("Linked Songs folder: {}", path.display());
        Ok(())
    }

    pub fn mirror_cache_dir(&self) -> PathBuf {
        self.root.join("mirror")
    }
}

impl BeatmapEntry {
    fn from_map(map: Beatmap, source: MapSource) -> Self {
        let key = map.key();
        let search_hay = format!(
            "{} {} {} {} {:.2}",
            map.display_artist_str(),
            map.display_title_str(),
            map.creator,
            map.version,
            map.star_rating
        )
        .to_lowercase();
        Self {
            map,
            source,
            key,
            search_hay,
        }
    }
}

fn artist_cmp(a: &BeatmapEntry, b: &BeatmapEntry) -> std::cmp::Ordering {
    a.map
        .display_artist_str()
        .to_lowercase()
        .cmp(&b.map.display_artist_str().to_lowercase())
}

fn title_cmp(a: &BeatmapEntry, b: &BeatmapEntry) -> std::cmp::Ordering {
    a.map
        .display_title_str()
        .to_lowercase()
        .cmp(&b.map.display_title_str().to_lowercase())
}

pub fn maps_root() -> PathBuf {
    let base = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("osu-idle")
        .join("maps");
    let _ = fs::create_dir_all(&base);
    base
}
