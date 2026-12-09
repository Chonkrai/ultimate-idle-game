use std::path::{Path, PathBuf};

use thiserror::Error;

/// Parsed osu! difficulty.
///
/// Hit object list mirrors the `.osu` file. Slider tails / spinner placeholders may
/// exist for star calc, but **map play** only spawns Circles + SliderHeads (no
/// synthetic extras mixed into gameplay).
#[derive(Clone, Debug)]
#[allow(dead_code)] // Several parsed fields reserved for future slider/HP UI.
pub struct Beatmap {
    pub path: PathBuf,
    pub folder: PathBuf,
    pub audio_filename: String,
    pub audio_lead_in_ms: f64,
    pub title: String,
    pub title_unicode: String,
    pub artist: String,
    pub artist_unicode: String,
    pub creator: String,
    pub version: String,
    pub beatmap_id: i64,
    pub beatmapset_id: i64,
    pub hp: f32,
    pub cs: f32,
    pub od: f32,
    pub ar: f32,
    pub slider_multiplier: f32,
    pub background: Option<String>,
    pub timing_points: Vec<TimingPoint>,
    pub hit_objects: Vec<ParsedHitObject>,
    /// Approximate length from last object (ms).
    pub length_ms: f64,
    pub star_rating: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct TimingPoint {
    pub time_ms: f64,
    pub beat_length: f64,
    pub uninherited: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitObjectKind {
    Circle,
    /// Slider converted to circle(s); original was a slider.
    SliderHead,
    SliderTail,
    /// Spinner converted to a single circle.
    Spinner,
}

#[derive(Clone, Debug)]
pub struct ParsedHitObject {
    pub x: f32,
    pub y: f32,
    pub time_ms: f64,
    /// Original object kind (circles used in-game; sliders/spinners converted).
    #[allow(dead_code)]
    pub kind: HitObjectKind,
    pub new_combo: bool,
}

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid beatmap: {0}")]
    Invalid(String),
}

impl Beatmap {
    pub fn display_title_str(&self) -> &str {
        if !self.title_unicode.is_empty() {
            &self.title_unicode
        } else {
            &self.title
        }
    }

    pub fn display_artist_str(&self) -> &str {
        if !self.artist_unicode.is_empty() {
            &self.artist_unicode
        } else {
            &self.artist
        }
    }

    pub fn display_title(&self) -> String {
        self.display_title_str().to_string()
    }

    #[allow(dead_code)] // String form kept for call sites that need ownership.
    pub fn display_artist(&self) -> String {
        self.display_artist_str().to_string()
    }

    pub fn key(&self) -> String {
        if self.beatmap_id > 0 {
            format!("b{}", self.beatmap_id)
        } else {
            format!(
                "local:{}:{}",
                self.folder.file_name().and_then(|s| s.to_str()).unwrap_or("map"),
                self.version
            )
        }
    }

    pub fn audio_path(&self) -> PathBuf {
        self.folder.join(&self.audio_filename)
    }

    pub fn background_path(&self) -> Option<PathBuf> {
        self.background.as_ref().map(|b| self.folder.join(b))
    }
}

pub fn parse_osu_file(path: &Path) -> Result<Beatmap, ParseError> {
    let raw = std::fs::read_to_string(path)?;
    parse_osu_str(&raw, path)
}

pub fn parse_osu_str(raw: &str, path: &Path) -> Result<Beatmap, ParseError> {
    let folder = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut section = String::new();
    let mut audio_filename = String::from("audio.mp3");
    let mut audio_lead_in_ms = 0.0;
    let mut title = String::new();
    let mut title_unicode = String::new();
    let mut artist = String::new();
    let mut artist_unicode = String::new();
    let mut creator = String::new();
    let mut version = String::new();
    let mut beatmap_id: i64 = 0;
    let mut beatmapset_id: i64 = 0;
    let mut hp = 5.0_f32;
    let mut cs = 4.0_f32;
    let mut od = 5.0_f32;
    let mut ar = 5.0_f32;
    let mut slider_multiplier = 1.4_f32;
    let mut background: Option<String> = None;
    let mut timing_points = Vec::new();
    let mut hit_objects = Vec::new();

    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }

        match section.as_str() {
            "General" => {
                if let Some((k, v)) = split_kv(line) {
                    match k {
                        "AudioFilename" => audio_filename = v.to_string(),
                        "AudioLeadIn" => audio_lead_in_ms = v.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }
            }
            "Metadata" => {
                if let Some((k, v)) = split_kv(line) {
                    match k {
                        "Title" => title = v.to_string(),
                        "TitleUnicode" => title_unicode = v.to_string(),
                        "Artist" => artist = v.to_string(),
                        "ArtistUnicode" => artist_unicode = v.to_string(),
                        "Creator" => creator = v.to_string(),
                        "Version" => version = v.to_string(),
                        "BeatmapID" => beatmap_id = v.parse().unwrap_or(0),
                        "BeatmapSetID" => beatmapset_id = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            "Difficulty" => {
                if let Some((k, v)) = split_kv(line) {
                    match k {
                        "HPDrainRate" => hp = v.parse().unwrap_or(hp),
                        "CircleSize" => cs = v.parse().unwrap_or(cs),
                        "OverallDifficulty" => od = v.parse().unwrap_or(od),
                        "ApproachRate" => ar = v.parse().unwrap_or(ar),
                        "SliderMultiplier" => slider_multiplier = v.parse().unwrap_or(slider_multiplier),
                        _ => {}
                    }
                }
            }
            "Events" => {
                // 0,0,"bg.jpg",0,0  or Video,...
                let parts: Vec<&str> = line.split(',').collect();
                if parts.len() >= 3 && (parts[0] == "0" || parts[0] == "Background") {
                    let name = parts[2].trim().trim_matches('"');
                    if !name.is_empty() {
                        background = Some(name.to_string());
                    }
                }
            }
            "TimingPoints" => {
                let parts: Vec<&str> = line.split(',').collect();
                if parts.len() >= 2 {
                    let time_ms: f64 = parts[0].parse().unwrap_or(0.0);
                    let beat_length: f64 = parts[1].parse().unwrap_or(500.0);
                    let uninherited = parts.get(6).and_then(|s| s.parse::<i32>().ok()).unwrap_or(1) == 1;
                    timing_points.push(TimingPoint {
                        time_ms,
                        beat_length,
                        uninherited,
                    });
                }
            }
            "HitObjects" => {
                if let Some(objs) = parse_hit_object_line(line, slider_multiplier, &timing_points) {
                    hit_objects.extend(objs);
                }
            }
            _ => {}
        }
    }

    if hit_objects.is_empty() {
        return Err(ParseError::Invalid("no hit objects".into()));
    }

    hit_objects.sort_by(|a, b| a.time_ms.partial_cmp(&b.time_ms).unwrap_or(std::cmp::Ordering::Equal));
    let length_ms = hit_objects.last().map(|h| h.time_ms).unwrap_or(0.0) + 1000.0;
    let star_rating = super::stars::estimate_star_rating(cs, ar, od, &hit_objects, &timing_points);

    Ok(Beatmap {
        path: path.to_path_buf(),
        folder,
        audio_filename,
        audio_lead_in_ms,
        title,
        title_unicode,
        artist,
        artist_unicode,
        creator,
        version,
        beatmap_id,
        beatmapset_id,
        hp,
        cs,
        od,
        ar,
        slider_multiplier,
        background,
        timing_points,
        hit_objects,
        length_ms,
        star_rating,
    })
}

fn split_kv(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once(':')?;
    Some((k.trim(), v.trim()))
}

fn parse_hit_object_line(
    line: &str,
    slider_multiplier: f32,
    timing: &[TimingPoint],
) -> Option<Vec<ParsedHitObject>> {
    let parts: Vec<&str> = line.split(',').collect();
    if parts.len() < 5 {
        return None;
    }
    let x: f32 = parts[0].parse().ok()?;
    let y: f32 = parts[1].parse().ok()?;
    let time_ms: f64 = parts[2].parse().ok()?;
    let type_bits: u32 = parts[3].parse().ok()?;
    let new_combo = (type_bits & 4) != 0;

    let mut out = Vec::new();

    if type_bits & 1 != 0 {
        out.push(ParsedHitObject {
            x,
            y,
            time_ms,
            kind: HitObjectKind::Circle,
            new_combo,
        });
    } else if type_bits & 2 != 0 {
        // Slider: head + simple tail estimate from length / velocity.
        out.push(ParsedHitObject {
            x,
            y,
            time_ms,
            kind: HitObjectKind::SliderHead,
            new_combo,
        });
        // curve|slides|length  — parts[5] is curve, [6] slides, [7] length
        if parts.len() >= 8 {
            let slides: f32 = parts[6].parse().unwrap_or(1.0);
            let length: f32 = parts[7].parse().unwrap_or(0.0);
            let beat_len = timing_at(timing, time_ms);
            // duration ≈ length / (SliderMultiplier * 100) * beatLength * slides
            let sv = slider_multiplier.max(0.1);
            let duration = (length as f64 / (sv as f64 * 100.0)) * beat_len * slides.max(1.0) as f64;
            // Tail position: last curve point if present, else head.
            let (tx, ty) = slider_end_pos(parts[5], x, y);
            out.push(ParsedHitObject {
                x: tx,
                y: ty,
                time_ms: time_ms + duration.max(50.0),
                kind: HitObjectKind::SliderTail,
                new_combo: false,
            });
        }
    } else if type_bits & 8 != 0 {
        // Spinner: single circle at center when spinner ends (or starts).
        let end: f64 = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(time_ms + 1000.0);
        out.push(ParsedHitObject {
            x: 256.0,
            y: 192.0,
            time_ms: (time_ms + end) * 0.5,
            kind: HitObjectKind::Spinner,
            new_combo,
        });
    }

    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn timing_at(timing: &[TimingPoint], time_ms: f64) -> f64 {
    let mut beat = 500.0;
    for tp in timing {
        if tp.time_ms > time_ms {
            break;
        }
        if tp.uninherited && tp.beat_length > 0.0 {
            beat = tp.beat_length;
        }
    }
    beat
}

fn slider_end_pos(curve: &str, sx: f32, sy: f32) -> (f32, f32) {
    // e.g. B|x:y|x:y
    let mut last = (sx, sy);
    if let Some((_, rest)) = curve.split_once('|') {
        for p in rest.split('|') {
            if let Some((a, b)) = p.split_once(':') {
                if let (Ok(x), Ok(y)) = (a.parse::<f32>(), b.parse::<f32>()) {
                    last = (x, y);
                }
            }
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"osu file format v14
[General]
AudioFilename: song.mp3
AudioLeadIn: 0

[Metadata]
Title: Test
Artist: Artist
Creator: Mapper
Version: Easy
BeatmapID: 1
BeatmapSetID: 10

[Difficulty]
HPDrainRate:5
CircleSize:3
OverallDifficulty:4
ApproachRate:5
SliderMultiplier:1.4

[Events]
0,0,"bg.jpg",0,0

[TimingPoints]
0,500,4,2,0,100,1,0

[HitObjects]
256,192,1000,1,0,0:0:0:0:
100,100,1500,2,0,B|200:100|300:150,1,150
256,192,3000,12,0,4000
"#;

    #[test]
    fn parses_circles_sliders_spinners() {
        let map = parse_osu_str(SAMPLE, Path::new("test.osu")).unwrap();
        assert_eq!(map.title, "Test");
        assert_eq!(map.cs, 3.0);
        assert!(map.hit_objects.len() >= 3);
        assert!(map.hit_objects.iter().any(|h| h.kind == HitObjectKind::Circle));
        assert!(map.hit_objects.iter().any(|h| h.kind == HitObjectKind::SliderHead));
        assert!(map.hit_objects.iter().any(|h| h.kind == HitObjectKind::Spinner));
        assert!(map.star_rating > 0.0);
    }

    #[test]
    fn sample_map_playable_objects_are_circle_and_slider_head_only() {
        let map = parse_osu_str(SAMPLE, Path::new("test.osu")).unwrap();
        let playable: Vec<_> = map
            .hit_objects
            .iter()
            .filter(|h| {
                matches!(
                    h.kind,
                    HitObjectKind::Circle | HitObjectKind::SliderHead
                )
            })
            .collect();
        // 1 circle + 1 slider head from SAMPLE (tail + spinner excluded from play).
        assert_eq!(playable.len(), 2);
        assert!(map
            .hit_objects
            .iter()
            .any(|h| h.kind == HitObjectKind::SliderTail));
    }
}
