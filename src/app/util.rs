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

pub(crate) fn load_background_texture(ctx: &egui::Context, path: &std::path::Path) -> Option<TextureHandle> {
    let img = image::open(path).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    if size[0] == 0 || size[1] == 0 {
        return None;
    }
    let color = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("map_bg", color, TextureOptions::LINEAR))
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
