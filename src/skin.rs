use std::path::{Path, PathBuf};

use egui::{ColorImage, TextureHandle, TextureOptions};

#[derive(Default)]
pub struct SkinTextures {
    pub hitcircle: Option<TextureHandle>,
    pub hitcircle_overlay: Option<TextureHandle>,
    pub approach: Option<TextureHandle>,
    pub cursor: Option<TextureHandle>,
    pub cursor_trail: Option<TextureHandle>,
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
        if yellowish > 8 && path.file_name().and_then(|s| s.to_str()) == Some("hitcircle.png") {
            return None;
        }
    }
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

fn load_tex(ctx: &egui::Context, name: &str, path: &Path) -> Option<TextureHandle> {
    let image = load_rgba(path)?;
    Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
}

pub fn load_skin(ctx: &egui::Context) -> SkinTextures {
    let mut skin = SkinTextures::default();
    for root in skin_search_paths() {
        if !root.exists() {
            continue;
        }
        if skin.hitcircle.is_none() {
            skin.hitcircle = load_tex(ctx, "hitcircle", &root.join("hitcircle.png"));
        }
        if skin.hitcircle_overlay.is_none() {
            for name in ["hitcircleoverlay.png", "hitcircleoverlay@2x.png"] {
                if let Some(t) = load_tex(ctx, "hitcircleoverlay", &root.join(name)) {
                    skin.hitcircle_overlay = Some(t);
                    break;
                }
            }
        }
        if skin.approach.is_none() {
            for name in ["approachcircle.png", "approachcircle@2x.png"] {
                if let Some(t) = load_tex(ctx, "approach", &root.join(name)) {
                    skin.approach = Some(t);
                    break;
                }
            }
        }
        if skin.cursor.is_none() {
            skin.cursor = load_tex(ctx, "cursor", &root.join("cursor.png"));
        }
        if skin.cursor_trail.is_none() {
            skin.cursor_trail = load_tex(ctx, "cursortrail", &root.join("cursortrail.png"));
        }
    }
    skin
}

pub fn hitsound_path() -> Option<PathBuf> {
    for root in skin_search_paths() {
        for name in ["normal-hitclap.wav", "normal-hitnormal.wav"] {
            let p = root.join(name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}
