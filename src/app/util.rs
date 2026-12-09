use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

use crate::game::auto::auto_upgrade_def;
use crate::game::balance::{relax_pp_mult, upgrade_def, RELAX_PP_MULT_CAP};
use crate::game::types::{Grade, UpgradeId};

pub(crate) fn upgrade_effect_blurb(id: UpgradeId, level: u32) -> String {
    if id == UpgradeId::Relax {
        let mult = relax_pp_mult(level);
        return format!(
            "Relax PP ×{:.0}% (cap ×{:.0}%)",
            mult * 100.0,
            RELAX_PP_MULT_CAP * 100.0
        );
    }
    if let Some(def) = upgrade_def(id) {
        let total = def.effect_per_level * level as f64;
        return format!(
            "+{:.2}/lv · now {:.2}",
            def.effect_per_level, total
        );
    }
    if let Some(def) = auto_upgrade_def(id) {
        let total = def.effect_per_level * level as f64;
        return format!(
            "+{:.2}/lv · now {:.2}",
            def.effect_per_level, total
        );
    }
    format!("Lv {level}")
}

/// Longest edge cap for map backgrounds uploaded to GPU (avoids multi‑MB decode hitch + VRAM).
const MAX_BG_EDGE: u32 = 1600;
/// Song-select row thumbnails — small enough for many concurrent uploads.
const MAX_THUMB_EDGE: u32 = 320;

/// Decode + downscale on a worker; returns None if the file cannot be opened.
pub(crate) fn decode_background_image(path: &std::path::Path) -> Option<ColorImage> {
    decode_image_capped(path, MAX_BG_EDGE)
}

pub(crate) fn decode_library_thumb(path: &std::path::Path) -> Option<ColorImage> {
    decode_image_capped(path, MAX_THUMB_EDGE)
}

fn decode_image_capped(path: &std::path::Path, max_edge: u32) -> Option<ColorImage> {
    let img = image::open(path).ok()?.into_rgba8();
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return None;
    }
    let img = if w.max(h) > max_edge {
        image::imageops::thumbnail(&img, max_edge, max_edge)
    } else {
        img
    };
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

pub(crate) fn upload_background_texture(
    ctx: &egui::Context,
    image: ColorImage,
) -> TextureHandle {
    ctx.load_texture("map_bg", image, TextureOptions::LINEAR)
}

pub(crate) fn upload_library_thumb(
    ctx: &egui::Context,
    key: &str,
    image: ColorImage,
) -> TextureHandle {
    ctx.load_texture(
        format!("lib_thumb_{key}"),
        image,
        TextureOptions::LINEAR,
    )
}

pub(crate) fn format_length(ms: f64) -> String {
    let secs = (ms / 1000.0).max(0.0) as u32;
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

pub(crate) fn format_score_digits(pp: f64) -> String {
    let n = pp.floor().max(0.0) as u64;
    format!("{n:08}")
}

/// Format a combo number into a stack buffer (no heap alloc for typical values).
pub(crate) fn format_u32_into(mut n: u32, buf: &mut [u8; 11]) -> &str {
    if n == 0 {
        buf[0] = b'0';
        return std::str::from_utf8(&buf[..1]).unwrap_or("0");
    }
    let mut i = buf.len();
    while n > 0 && i > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    std::str::from_utf8(&buf[i..]).unwrap_or("0")
}

pub(crate) fn grade_color(g: Grade) -> Color32 {
    match g {
        Grade::Ss => Color32::from_rgb(250, 204, 21),
        Grade::S => Color32::from_rgb(250, 204, 21),
        Grade::A => Color32::from_rgb(52, 211, 153),
        Grade::B => Color32::from_rgb(125, 211, 252),
        Grade::C => Color32::from_rgb(251, 146, 60),
        Grade::D => Color32::from_rgb(251, 113, 133),
    }
}

pub(crate) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}
