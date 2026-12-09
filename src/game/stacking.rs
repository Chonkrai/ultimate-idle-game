//! osu!-like hitcircle stacking (lazer v6+ style, circles only).

use super::balance::{STACK_DISTANCE, STACK_LENIENCY};
use super::types::HitCircle;

/// Apply stack heights to circles that share nearly-identical positions
/// within `preempt * stack_leniency` ms, then write display positions.
pub fn apply_stacking(circles: &mut [HitCircle], preempt_ms: f64, cs: f32) {
    for c in circles.iter_mut() {
        c.stack_height = 0;
    }

    let threshold = preempt_ms * STACK_LENIENCY;
    let n = circles.len();
    if n < 2 {
        for c in circles.iter_mut() {
            apply_offset(c, cs);
        }
        return;
    }

    // Process from latest → earliest (osu!stable / lazer algorithm).
    for i in (1..n).rev() {
        if circles[i].stack_height != 0 {
            continue;
        }
        let mut obj_i = i;
        let mut n_idx = i;

        loop {
            if n_idx == 0 {
                break;
            }
            n_idx -= 1;

            if circles[obj_i].hit_at - circles[n_idx].hit_at > threshold {
                break;
            }

            let dx = circles[n_idx].base_x - circles[obj_i].base_x;
            let dy = circles[n_idx].base_y - circles[obj_i].base_y;
            if (dx * dx + dy * dy).sqrt() < STACK_DISTANCE {
                circles[n_idx].stack_height = circles[obj_i].stack_height + 1;
                obj_i = n_idx;
            }
        }
    }

    for c in circles.iter_mut() {
        apply_offset(c, cs);
    }
}

fn apply_offset(c: &mut HitCircle, cs: f32) {
    let (ox, oy) = super::balance::stack_offset_osu(c.stack_height, cs);
    c.x = c.base_x + ox;
    c.y = c.base_y + oy;
}

/// Recompute stacking for the active (not yet resolved) subset + any recently
/// spawned peers that still share the time window. Call after spawning.
pub fn restack_active(circles: &mut [HitCircle], preempt_ms: f64, cs: f32) {
    // Only stack unresolved objects; keep resolved ones visually frozen.
    let mut active: Vec<usize> = circles
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.hit && !c.missed)
        .map(|(i, _)| i)
        .collect();
    active.sort_by(|&a, &b| {
        circles[a]
            .hit_at
            .partial_cmp(&circles[b].hit_at)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut tmp: Vec<HitCircle> = active.iter().map(|&i| circles[i].clone()).collect();
    apply_stacking(&mut tmp, preempt_ms, cs);
    for (k, &i) in active.iter().enumerate() {
        circles[i].stack_height = tmp[k].stack_height;
        circles[i].x = tmp[k].x;
        circles[i].y = tmp[k].y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::balance::{FIXED_CS, stack_offset_osu};

    fn circle(id: u64, x: f32, y: f32, hit_at: f64) -> HitCircle {
        HitCircle {
            id,
            base_x: x,
            base_y: y,
            x,
            y,
            hit_at,
            expire_at: hit_at + 200.0,
            hit: false,
            missed: false,
            stack_height: 0,
            combo_color: 0,
            combo_number: 1,
        }
    }

    #[test]
    fn overlapping_notes_get_increasing_stack_height() {
        let preempt = 600.0;
        let mut cs = vec![
            circle(1, 100.0, 100.0, 1000.0),
            circle(2, 100.0, 100.0, 1100.0),
            circle(3, 100.0, 100.0, 1200.0),
        ];
        apply_stacking(&mut cs, preempt, FIXED_CS);
        assert_eq!(cs[0].stack_height, 2);
        assert_eq!(cs[1].stack_height, 1);
        assert_eq!(cs[2].stack_height, 0);
        let (ox, _) = stack_offset_osu(2, FIXED_CS);
        assert!((cs[0].x - (100.0 + ox)).abs() < 0.01);
        // Later note stays at base; earlier notes shift up-left — no identical positions.
        assert!((cs[0].x - cs[2].x).abs() > 1.0);
        assert!((cs[1].x - cs[2].x).abs() > 0.5);
    }

    #[test]
    fn far_apart_notes_do_not_stack() {
        let preempt = 600.0;
        let mut cs = vec![
            circle(1, 100.0, 100.0, 1000.0),
            circle(2, 200.0, 200.0, 1100.0),
        ];
        apply_stacking(&mut cs, preempt, FIXED_CS);
        assert_eq!(cs[0].stack_height, 0);
        assert_eq!(cs[1].stack_height, 0);
    }

    #[test]
    fn outside_stack_threshold_no_stack() {
        let preempt = 600.0; // threshold = 420ms
        let mut cs = vec![
            circle(1, 100.0, 100.0, 1000.0),
            circle(2, 100.0, 100.0, 1600.0),
        ];
        apply_stacking(&mut cs, preempt, FIXED_CS);
        assert_eq!(cs[0].stack_height, 0);
        assert_eq!(cs[1].stack_height, 0);
    }
}
