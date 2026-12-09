//! Flow-oriented pattern sequencer inspired by common osu! stamina maps.
//!
//! Goals: readable spacing/angles, jump→stream entries, bursts/triples that
//! feel like real maps rather than pure RNG scatter.

use rand::Rng;

use super::balance::{PLAYFIELD_H, PLAYFIELD_W};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternKind {
    Single,
    Burst,
    Triple,
    Stream,
    JumpStream, // short jump into a stream
}

#[derive(Clone, Debug)]
pub struct ScheduledNote {
    pub hit_at: f64,
    /// Unstacked map position.
    pub base_x: f32,
    pub base_y: f32,
    /// Display position (stack offset baked by `bake_queue_stacks`).
    pub x: f32,
    pub y: f32,
    pub stack_height: i32,
    #[allow(dead_code)]
    pub kind: PatternKind,
}

#[derive(Clone, Debug)]
pub struct SequencerState {
    pub next_pattern_at: f64,
    pub last_x: f32,
    pub last_y: f32,
    pub last_angle: f32,
    pub combo_color: usize,
    pub combo_serial: u32,
}

impl Default for SequencerState {
    fn default() -> Self {
        Self {
            next_pattern_at: 0.0,
            last_x: PLAYFIELD_W * 0.5,
            last_y: PLAYFIELD_H * 0.5,
            last_angle: 0.0,
            combo_color: 0,
            combo_serial: 0,
        }
    }
}

pub fn beat_ms(bpm: f64) -> f64 {
    60_000.0 / bpm.max(60.0)
}

pub fn unlocked_kinds(pattern_level: u32) -> Vec<PatternKind> {
    let mut kinds = vec![PatternKind::Single];
    if pattern_level >= 1 {
        kinds.push(PatternKind::Burst);
    }
    if pattern_level >= 3 {
        kinds.push(PatternKind::Triple);
    }
    if pattern_level >= 5 {
        kinds.push(PatternKind::Stream);
    }
    if pattern_level >= 7 {
        kinds.push(PatternKind::JumpStream);
    }
    kinds
}

fn pick_kind(level: u32, rng: &mut impl Rng) -> PatternKind {
    let kinds = unlocked_kinds(level);
    let weights: Vec<f64> = kinds
        .iter()
        .map(|k| match k {
            PatternKind::Single => (6.0 - level as f64).max(1.0),
            PatternKind::Burst => 2.0 + (level as f64).min(4.0),
            PatternKind::Triple => 1.0 + ((level as f64) - 2.0).max(0.0).min(4.0),
            PatternKind::Stream => 1.0 + ((level as f64) - 4.0).max(0.0).min(5.0),
            PatternKind::JumpStream => 0.8 + ((level as f64) - 6.0).max(0.0).min(4.0),
        })
        .collect();
    let total: f64 = weights.iter().sum();
    let mut r = rng.gen::<f64>() * total;
    for (i, w) in weights.iter().enumerate() {
        r -= w;
        if r <= 0.0 {
            return kinds[i];
        }
    }
    *kinds.last().unwrap()
}

/// Beat offsets (0 = downbeat). 1.0 = one beat.
fn offsets_for(kind: PatternKind, pattern_level: u32) -> Vec<f64> {
    match kind {
        PatternKind::Single => vec![0.0],
        PatternKind::Burst => vec![0.0, 0.5],
        PatternKind::Triple => vec![0.0, 0.5, 1.0],
        PatternKind::Stream => {
            let n = (6 + pattern_level.saturating_sub(5)).min(12);
            (0..n).map(|i| i as f64 * 0.5).collect()
        }
        PatternKind::JumpStream => {
            // Jump on downbeat, then 1/2 stream
            let n = (5 + pattern_level.saturating_sub(7)).min(10);
            let mut o = vec![0.0];
            for i in 0..n {
                o.push(1.0 + i as f64 * 0.5);
            }
            o
        }
    }
}

fn clamp_pos(x: f32, y: f32, pad: f32) -> (f32, f32) {
    (
        x.clamp(pad, PLAYFIELD_W - pad),
        y.clamp(pad, PLAYFIELD_H - pad),
    )
}

fn rand_range(rng: &mut impl Rng, a: f32, b: f32) -> f32 {
    rng.gen_range(a..=b)
}

/// Place notes with flow: prefer continuing angle, gentle curvature, CS-aware spacing.
fn place_notes(
    kind: PatternKind,
    offsets: &[f64],
    pad: f32,
    radius: f32,
    state: &mut SequencerState,
    rng: &mut impl Rng,
) -> Vec<(f32, f32)> {
    // Comfortable spacing relative to CS radius (edge-to-edge ~0.4–1.6 diameters).
    let diam = radius * 2.0;

    match kind {
        PatternKind::Single => {
            // Flow jump from last note, not pure random teleport.
            let jump = rand_range(rng, diam * 1.2, diam * 3.2);
            let turn = rand_range(rng, -1.1, 1.1);
            state.last_angle += turn;
            let mut x = state.last_x + state.last_angle.cos() * jump;
            let mut y = state.last_y + state.last_angle.sin() * jump;
            let c = clamp_pos(x, y, pad);
            x = c.0;
            y = c.1;
            // Bounce off walls by flipping angle components.
            if (x - state.last_x).abs() < 1.0 && jump > 10.0 {
                state.last_angle = std::f32::consts::PI - state.last_angle;
            }
            if (y - state.last_y).abs() < 1.0 && jump > 10.0 {
                state.last_angle = -state.last_angle;
            }
            state.last_x = x;
            state.last_y = y;
            state.combo_color = (state.combo_color + 1) % 5;
            state.combo_serial = 0;
            vec![(x, y)]
        }
        PatternKind::Burst | PatternKind::Triple => {
            // Tight linear / slight-angle stackable snaps for stamina.
            let spacing = rand_range(rng, diam * 0.35, diam * 0.85);
            let ang = state.last_angle + rand_range(rng, -0.35, 0.35);
            state.last_angle = ang;
            // Start near last flow point
            let start_jump = rand_range(rng, diam * 0.8, diam * 2.0);
            let (mut ax, mut ay) = clamp_pos(
                state.last_x + ang.cos() * start_jump,
                state.last_y + ang.sin() * start_jump,
                pad,
            );
            // Small chance of a true stack (identical position) for stacking practice.
            let force_stack = rng.gen_bool(0.18);
            let mut out = Vec::with_capacity(offsets.len());
            for i in 0..offsets.len() {
                if i == 0 || force_stack {
                    out.push((ax, ay));
                } else {
                    let p = clamp_pos(
                        ax + ang.cos() * spacing * i as f32,
                        ay + ang.sin() * spacing * i as f32,
                        pad,
                    );
                    ax = p.0;
                    ay = p.1;
                    out.push(p);
                }
            }
            if let Some(&(x, y)) = out.last() {
                state.last_x = x;
                state.last_y = y;
            }
            state.combo_color = (state.combo_color + 1) % 5;
            state.combo_serial = 0;
            out
        }
        PatternKind::Stream => place_stream(offsets.len(), pad, diam, false, state, rng),
        PatternKind::JumpStream => {
            // First note is a jump; remaining form a stream.
            let jump = rand_range(rng, diam * 1.8, diam * 3.5);
            state.last_angle += rand_range(rng, -0.9, 0.9);
            let (jx, jy) = clamp_pos(
                state.last_x + state.last_angle.cos() * jump,
                state.last_y + state.last_angle.sin() * jump,
                pad,
            );
            state.last_x = jx;
            state.last_y = jy;
            state.combo_color = (state.combo_color + 1) % 5;
            state.combo_serial = 0;
            let mut out = vec![(jx, jy)];
            let rest = place_stream(offsets.len().saturating_sub(1), pad, diam, true, state, rng);
            out.extend(rest);
            out
        }
    }
}

fn place_stream(
    n: usize,
    pad: f32,
    diam: f32,
    continue_flow: bool,
    state: &mut SequencerState,
    rng: &mut impl Rng,
) -> Vec<(f32, f32)> {
    if n == 0 {
        return vec![];
    }
    let step = rand_range(rng, diam * 0.45, diam * 0.75);
    // Gentle curvature — avoid chaotic zigzag.
    let curve = rand_range(rng, -0.22, 0.22);
    if !continue_flow {
        // Soft entry from last anchor
        let entry = rand_range(rng, diam * 0.9, diam * 1.8);
        state.last_angle += rand_range(rng, -0.6, 0.6);
        let (x, y) = clamp_pos(
            state.last_x + state.last_angle.cos() * entry,
            state.last_y + state.last_angle.sin() * entry,
            pad,
        );
        state.last_x = x;
        state.last_y = y;
        state.combo_color = (state.combo_color + 1) % 5;
        state.combo_serial = 0;
    }

    let mut out = Vec::with_capacity(n);
    let mut x = state.last_x;
    let mut y = state.last_y;
    let mut ang = state.last_angle;
    for i in 0..n {
        if i > 0 || !continue_flow {
            if i > 0 {
                ang += curve + rand_range(rng, -0.08, 0.08);
                x += ang.cos() * step;
                y += ang.sin() * step;
                let c = clamp_pos(x, y, pad);
                // Wall bounce keeps stream readable
                if (c.0 - x).abs() > 0.5 {
                    ang = std::f32::consts::PI - ang;
                }
                if (c.1 - y).abs() > 0.5 {
                    ang = -ang;
                }
                x = c.0;
                y = c.1;
            }
        }
        out.push((x, y));
    }
    state.last_x = x;
    state.last_y = y;
    state.last_angle = ang;
    out
}

pub fn schedule_next_pattern(
    out: &mut std::collections::VecDeque<ScheduledNote>,
    state: &mut SequencerState,
    now: f64,
    bpm: f64,
    pattern_level: u32,
    pad: f32,
    radius: f32,
    gap_beats: f64,
    rng: &mut impl Rng,
) -> usize {
    let beat = beat_ms(bpm);
    let start_at = now.max(state.next_pattern_at);
    let grid = (start_at / beat).ceil() * beat;
    let kind = pick_kind(pattern_level, rng);
    let offsets = offsets_for(kind, pattern_level);
    let positions = place_notes(kind, &offsets, pad, radius, state, rng);

    for (i, off) in offsets.iter().enumerate() {
        let (x, y) = positions[i];
        out.push_back(ScheduledNote {
            hit_at: grid + off * beat,
            base_x: x,
            base_y: y,
            x,
            y,
            stack_height: 0,
            kind,
        });
    }

    let last = *offsets.last().unwrap_or(&0.0);
    state.next_pattern_at = grid + (last + gap_beats) * beat;
    offsets.len()
}
