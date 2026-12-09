use std::path::{Path, PathBuf};

use egui::{ColorImage, TextureHandle, TextureOptions};

/// Loaded skin textures + `skin.ini` conventions used at draw time.
#[derive(Default)]
pub struct SkinTextures {
    pub hitcircle: Option<TextureHandle>,
    pub hitcircle_overlay: Option<TextureHandle>,
    pub approach: Option<TextureHandle>,
    pub cursor: Option<TextureHandle>,
    pub cursor_trail: Option<TextureHandle>,
    pub hit300: Option<TextureHandle>,
    pub hit100: Option<TextureHandle>,
    pub hit50: Option<TextureHandle>,
    pub hit0: Option<TextureHandle>,
    pub config: SkinConfig,
}

/// Subset of osu! `skin.ini` that affects circle/cursor feel.
#[derive(Clone, Debug)]
pub struct SkinConfig {
    pub name: String,
    pub combo_colours: Vec<[u8; 4]>,
    pub cursor_centre: bool,
    pub cursor_expand: bool,
    pub cursor_rotate: bool,
    pub hitcircle_overlay_above_number: bool,
}

impl Default for SkinConfig {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            combo_colours: vec![
                [56, 189, 248, 255],
                [232, 121, 249, 255],
                [52, 211, 153, 255],
                [251, 146, 60, 255],
                [129, 140, 248, 255],
            ],
            cursor_centre: true,
            cursor_expand: true,
            cursor_rotate: false,
            hitcircle_overlay_above_number: true,
        }
    }
}

pub fn skin_search_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("skin"));
            paths.push(dir.join("assets").join("skin"));
        }
    }
    paths.push(PathBuf::from("assets/skin"));
    paths.push(PathBuf::from("skin"));
    paths
}

fn load_rgba(path: &Path) -> Option<ColorImage> {
    let img = image::open(path).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    // Guard: tiny soft yellow disks are often mislabeled cursortrail copies.
    if size[0] < 40 || size[1] < 40 {
        let mut yellowish = 0usize;
        let step = ((size[0] * size[1]) / 64).max(1);
        for (i, px) in img.pixels().enumerate() {
            if i % step != 0 {
                continue;
            }
            let [r, g, b, a] = px.0;
            if a > 40 && r > 180 && g > 150 && b < 120 {
                yellowish += 1;
            }
        }
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if yellowish > 8 && (name == "hitcircle.png" || name == "hitcircle@2x.png") {
            return None;
        }
    }
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

fn load_tex(ctx: &egui::Context, name: &str, path: &Path) -> Option<TextureHandle> {
    let image = load_rgba(path)?;
    // Nearest looks harsh; LINEAR matches osu! filtered sprites.
    Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
}

/// Prefer `@2x` retina assets, then 1x filenames.
fn load_first(
    ctx: &egui::Context,
    tex_name: &str,
    root: &Path,
    candidates: &[&str],
) -> Option<TextureHandle> {
    for file in candidates {
        if let Some(t) = load_tex(ctx, tex_name, &root.join(file)) {
            return Some(t);
        }
    }
    None
}

fn parse_bool(v: &str) -> bool {
    matches!(v.trim(), "1" | "true" | "True" | "yes" | "Yes")
}

fn parse_rgb(v: &str) -> Option<[u8; 4]> {
    let parts: Vec<_> = v.split(',').map(str::trim).collect();
    if parts.len() < 3 {
        return None;
    }
    let r = parts[0].parse().ok()?;
    let g = parts[1].parse().ok()?;
    let b = parts[2].parse().ok()?;
    Some([r, g, b, 255])
}

pub fn parse_skin_ini(text: &str) -> SkinConfig {
    let mut cfg = SkinConfig::default();
    let mut section = String::new();
    let mut combos = Vec::new();

    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match section.as_str() {
            "general" => match key {
                "Name" => cfg.name = value.to_string(),
                "CursorCentre" => cfg.cursor_centre = parse_bool(value),
                "CursorExpand" => cfg.cursor_expand = parse_bool(value),
                "CursorRotate" => cfg.cursor_rotate = parse_bool(value),
                "HitCircleOverlayAboveNumber" | "HitCircleOverlayAboveNumer" => {
                    cfg.hitcircle_overlay_above_number = parse_bool(value);
                }
                _ => {}
            },
            "colours" | "colors" => {
                if key.starts_with("Combo") {
                    if let Some(c) = parse_rgb(value) {
                        combos.push(c);
                    }
                }
            }
            _ => {}
        }
    }

    if !combos.is_empty() {
        cfg.combo_colours = combos;
    }
    cfg
}

pub fn load_skin(ctx: &egui::Context) -> SkinTextures {
    let mut skin = SkinTextures::default();
    for root in skin_search_paths() {
        if !root.exists() {
            continue;
        }

        let ini_path = root.join("skin.ini");
        if ini_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&ini_path) {
                skin.config = parse_skin_ini(&text);
            }
        }

        if skin.hitcircle.is_none() {
            skin.hitcircle = load_first(
                ctx,
                "hitcircle",
                &root,
                &["hitcircle@2x.png", "hitcircle.png"],
            );
        }
        if skin.hitcircle_overlay.is_none() {
            skin.hitcircle_overlay = load_first(
                ctx,
                "hitcircleoverlay",
                &root,
                &["hitcircleoverlay@2x.png", "hitcircleoverlay.png"],
            );
        }
        if skin.approach.is_none() {
            skin.approach = load_first(
                ctx,
                "approach",
                &root,
                &["approachcircle@2x.png", "approachcircle.png"],
            );
        }
        if skin.cursor.is_none() {
            skin.cursor = load_first(ctx, "cursor", &root, &["cursor@2x.png", "cursor.png"]);
        }
        if skin.cursor_trail.is_none() {
            skin.cursor_trail = load_first(
                ctx,
                "cursortrail",
                &root,
                &["cursortrail@2x.png", "cursortrail.png"],
            );
        }
        if skin.hit300.is_none() {
            skin.hit300 = load_first(ctx, "hit300", &root, &["hit300@2x.png", "hit300.png"]);
        }
        if skin.hit100.is_none() {
            skin.hit100 = load_first(ctx, "hit100", &root, &["hit100@2x.png", "hit100.png"]);
        }
        if skin.hit50.is_none() {
            skin.hit50 = load_first(ctx, "hit50", &root, &["hit50@2x.png", "hit50.png"]);
        }
        if skin.hit0.is_none() {
            skin.hit0 = load_first(ctx, "hit0", &root, &["hit0@2x.png", "hit0.png"]);
        }
    }
    skin
}

impl SkinTextures {
    pub fn combo_colour(&self, index: usize) -> [u8; 4] {
        let colours = &self.config.combo_colours;
        if colours.is_empty() {
            return [56, 189, 248, 255];
        }
        colours[index % colours.len()]
    }

}

/// Hitsound sample paths (prefer normal-hitnormal, then clap/finish/whistle).
pub fn hitsound_paths() -> Vec<(String, PathBuf)> {
    let names = [
        "normal-hitnormal.wav",
        "normal-hitclap.wav",
        "normal-hitfinish.wav",
        "normal-hitwhistle.wav",
        "soft-hitnormal.wav",
        "drum-hitnormal.wav",
    ];
    let mut out = Vec::new();
    for root in skin_search_paths() {
        for name in names {
            let p = root.join(name);
            if p.exists() && !out.iter().any(|(n, _)| n == name) {
                out.push((name.to_string(), p));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_beby_skin_ini_subset() {
        let text = r#"
[General]
Name: BEBYYYYYYY[Yellow Cursor]
CursorRotate: 0
CursorExpand: 0
CursorCentre: 1
HitCircleOverlayAboveNumer: 0

[Colours]
Combo1: 61,125,242
Combo2: 200,80,90
"#;
        let cfg = parse_skin_ini(text);
        assert_eq!(cfg.name, "BEBYYYYYYY[Yellow Cursor]");
        assert!(cfg.cursor_centre);
        assert!(!cfg.cursor_expand);
        assert!(!cfg.cursor_rotate);
        assert!(!cfg.hitcircle_overlay_above_number);
        assert_eq!(cfg.combo_colours.len(), 2);
        assert_eq!(cfg.combo_colours[0], [61, 125, 242, 255]);
    }
}
