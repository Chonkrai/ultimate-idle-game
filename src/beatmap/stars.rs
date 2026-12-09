use super::parse::{ParsedHitObject, TimingPoint};

/// Section length used by classic osu! difficulty (ms).
const SECTION_LEN_MS: f64 = 400.0;
/// Weight decay across sorted strain peaks (classic DiffCalc).
const DECAY_WEIGHT: f64 = 0.9;
const DIFFICULTY_MULTIPLIER: f64 = 0.0675;
const MIN_DELTA_MS: f64 = 25.0;
const AIM_DECAY_BASE: f64 = 0.15;
const SPEED_DECAY_BASE: f64 = 0.3;

/// Star rating closer to classic osu! DiffCalc (aim + speed strain peaks).
/// Not a full lazer ppv2 port — 400 ms sections, weighted peaks, and classic
/// `aim + speed + |aim−speed|/2` combine, with light CS/AR/OD reading terms.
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
    if objects.len() == 1 {
        return (0.6 + (cs as f64 / 10.0) * 0.3 + (od as f64 / 10.0) * 0.2).min(2.0);
    }

    let radius = (54.4 - 4.48 * cs as f64).max(8.0);
    let diameter = radius * 2.0;

    let mut aim_strain = 0.0_f64;
    let mut speed_strain = 0.0_f64;
    let mut aim_peaks: Vec<f64> = Vec::new();
    let mut speed_peaks: Vec<f64> = Vec::new();

    let mut section_end = objects[0].time_ms + SECTION_LEN_MS;
    let mut max_aim_in_section = 0.0_f64;
    let mut max_speed_in_section = 0.0_f64;
    let mut prev_delta = 100.0_f64;

    for w in objects.windows(2) {
        let a = &w[0];
        let b = &w[1];
        let mut delta = (b.time_ms - a.time_ms).max(MIN_DELTA_MS);
        let bpm_scale = bpm_clock_scale(a.time_ms, timing);
        delta /= bpm_scale;

        let dx = (b.x - a.x) as f64;
        let dy = (b.y - a.y) as f64;
        let dist = (dx * dx + dy * dy).sqrt();
        let spacing = dist / diameter;

        // Classic: strain *= decay^Δt, then += raw difficulty.
        aim_strain *= AIM_DECAY_BASE.powf(delta / 1000.0);
        speed_strain *= SPEED_DECAY_BASE.powf(delta / 1000.0);

        let angle = angle_bonus(objects, w);
        // Aim difficulty ≈ distance / time (osu!px/ms scaled by radius).
        let aim_raw = spacing.powf(0.99) / (delta / 1000.0).max(0.05) * (1.0 + angle);
        aim_strain += aim_raw;

        // Speed difficulty ≈ 1/Δt with rhythm / stream bonuses.
        let speed_raw = speed_value(delta, prev_delta, spacing);
        speed_strain += speed_raw;

        while b.time_ms > section_end {
            aim_peaks.push(max_aim_in_section);
            speed_peaks.push(max_speed_in_section);
            // Carry decay across empty sections.
            let empty = SECTION_LEN_MS;
            max_aim_in_section *= AIM_DECAY_BASE.powf(empty / 1000.0);
            max_speed_in_section *= SPEED_DECAY_BASE.powf(empty / 1000.0);
            section_end += SECTION_LEN_MS;
        }
        max_aim_in_section = max_aim_in_section.max(aim_strain);
        max_speed_in_section = max_speed_in_section.max(speed_strain);
        prev_delta = delta;
    }
    aim_peaks.push(max_aim_in_section);
    speed_peaks.push(max_speed_in_section);

    let aim_diff = difficulty_from_peaks(&mut aim_peaks) * DIFFICULTY_MULTIPLIER;
    let speed_diff = difficulty_from_peaks(&mut speed_peaks) * DIFFICULTY_MULTIPLIER;

    let mut stars = aim_diff + speed_diff + (aim_diff - speed_diff).abs() / 2.0;

    let reading = (ar as f64 / 10.0) * 0.25 + (od as f64 / 10.0) * 0.22 + (cs as f64 / 7.0) * 0.2;
    stars += reading;

    let start = objects.first().map(|o| o.time_ms).unwrap_or(0.0);
    let end = objects.last().map(|o| o.time_ms).unwrap_or(start);
    let duration_s = ((end - start).max(500.0)) / 1000.0;
    let density = objects.len() as f64 / duration_s;
    stars = stars.max(0.5 + (density * 0.035).min(0.9));

    (stars.clamp(0.5, 12.0) * 100.0).round() / 100.0
}

fn difficulty_from_peaks(peaks: &mut [f64]) -> f64 {
    peaks.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let mut difficulty = 0.0;
    let mut weight = 1.0;
    for &p in peaks.iter() {
        difficulty += p * weight;
        weight *= DECAY_WEIGHT;
    }
    difficulty.sqrt()
}

fn speed_value(delta: f64, prev_delta: f64, spacing: f64) -> f64 {
    // Rough classic singles scaling.
    let single = (150.0 / delta.max(MIN_DELTA_MS)).powi(3) * 0.1;
    let rhythm = if (delta - prev_delta).abs() > 10.0 {
        1.15
    } else {
        1.0
    };
    let stream_factor = if spacing < 1.4 { 1.4 } else { 0.85 };
    single * rhythm * stream_factor
}

fn angle_bonus(objects: &[ParsedHitObject], window: &[ParsedHitObject]) -> f64 {
    let Some(i) = objects.iter().position(|o| {
        (o.time_ms - window[0].time_ms).abs() < f64::EPSILON
            && (o.x - window[0].x).abs() < f32::EPSILON
    }) else {
        return 0.0;
    };
    if i == 0 {
        return 0.0;
    }
    let p0 = &objects[i - 1];
    let p1 = &window[0];
    let p2 = &window[1];
    let v1x = (p1.x - p0.x) as f64;
    let v1y = (p1.y - p0.y) as f64;
    let v2x = (p2.x - p1.x) as f64;
    let v2y = (p2.y - p1.y) as f64;
    let n1 = (v1x * v1x + v1y * v1y).sqrt();
    let n2 = (v2x * v2x + v2y * v2y).sqrt();
    if n1 < 1.0 || n2 < 1.0 {
        return 0.0;
    }
    let cos = ((v1x * v2x + v1y * v2y) / (n1 * n2)).clamp(-1.0, 1.0);
    ((1.0 - cos) * 0.15).clamp(0.0, 0.3)
}

fn bpm_clock_scale(time_ms: f64, timing: &[TimingPoint]) -> f64 {
    let mut beat_length = 500.0;
    for tp in timing {
        if tp.time_ms > time_ms {
            break;
        }
        if tp.uninherited && tp.beat_length > 0.0 {
            beat_length = tp.beat_length;
        }
    }
    let bpm = 60_000.0 / beat_length;
    (bpm / 120.0).clamp(0.7, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatmap::parse::{HitObjectKind, ParsedHitObject, TimingPoint};

    fn circle(t: f64, x: f32, y: f32) -> ParsedHitObject {
        ParsedHitObject {
            time_ms: t,
            x,
            y,
            kind: HitObjectKind::Circle,
            new_combo: false,
        }
    }

    fn timing_120() -> Vec<TimingPoint> {
        vec![TimingPoint {
            time_ms: 0.0,
            beat_length: 500.0,
            uninherited: true,
        }]
    }

    #[test]
    fn denser_streams_rate_harder_than_sparse() {
        let mut sparse = Vec::new();
        let mut stream = Vec::new();
        for i in 0..48 {
            sparse.push(circle(i as f64 * 450.0, 120.0 + (i % 3) as f32 * 80.0, 200.0));
            stream.push(circle(
                i as f64 * 60.0,
                180.0 + ((i % 6) as f32 - 2.5) * 18.0,
                192.0 + ((i % 4) as f32 - 1.5) * 12.0,
            ));
        }
        let s_sparse = estimate_star_rating(4.0, 8.0, 7.0, &sparse, &timing_120());
        let s_stream = estimate_star_rating(4.0, 9.0, 8.0, &stream, &timing_120());
        assert!(
            s_stream > s_sparse + 0.8,
            "stream {s_stream} should outrank sparse {s_sparse}"
        );
    }

    #[test]
    fn higher_cs_increases_stars() {
        let mut objs = Vec::new();
        for i in 0..40 {
            let ang = i as f64 * 0.7;
            objs.push(circle(
                i as f64 * 120.0,
                256.0 + (ang.cos() * 140.0) as f32,
                192.0 + (ang.sin() * 100.0) as f32,
            ));
        }
        let low = estimate_star_rating(3.0, 8.0, 7.0, &objs, &timing_120());
        let high = estimate_star_rating(6.5, 8.0, 7.0, &objs, &timing_120());
        assert!(high > low, "CS6.5 ({high}) > CS3 ({low})");
    }

    #[test]
    fn empty_map_is_half_star() {
        assert!((estimate_star_rating(4.0, 5.0, 5.0, &[], &[]) - 0.5).abs() < 1e-9);
    }
}
