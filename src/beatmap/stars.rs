use super::parse::{ParsedHitObject, TimingPoint};

/// Lightweight star estimate for gating / PP scaling.
/// Not osu!ppv2 — good enough for idle progression and easy to replace later.
pub fn estimate_star_rating(
    cs: f32,
    ar: f32,
    od: f32,
    objects: &[ParsedHitObject],
    timing: &[TimingPoint],
) -> f64 {
    if objects.is_empty() {
        return 0.5;
    }
    let start = objects.first().map(|o| o.time_ms).unwrap_or(0.0);
    let end = objects.last().map(|o| o.time_ms).unwrap_or(start);
    let duration_s = ((end - start).max(500.0)) / 1000.0;
    let density = objects.len() as f64 / duration_s;

    let mut bpm = 120.0;
    for tp in timing {
        if tp.uninherited && tp.beat_length > 0.0 {
            bpm = 60_000.0 / tp.beat_length;
        }
    }
    let bpm_factor = (bpm / 120.0).clamp(0.6, 2.2);

    // Average spacing (osu!px) between consecutive notes.
    let mut spacing = 0.0;
    let mut pairs = 0;
    for w in objects.windows(2) {
        let dx = w[1].x - w[0].x;
        let dy = w[1].y - w[0].y;
        spacing += (dx * dx + dy * dy).sqrt() as f64;
        pairs += 1;
    }
    let avg_spacing = if pairs > 0 { spacing / pairs as f64 } else { 80.0 };
    let aim = (avg_spacing / 100.0).clamp(0.3, 3.0);

    let tech = (cs as f64 / 5.0) * 0.55 + (ar as f64 / 10.0) * 0.45 + (od as f64 / 10.0) * 0.4;
    let speed = density * 0.22 * bpm_factor;

    let stars = 0.4 + tech + speed + aim * 0.35;
    (stars * 100.0).round() / 100.0
}
