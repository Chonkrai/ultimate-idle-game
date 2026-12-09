//! osu!-like hitcircle stacking (lazer v6+ style, circles only).

use std::collections::VecDeque;

use super::balance::{STACK_DISTANCE, STACK_LENIENCY};
use super::patterns::ScheduledNote;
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

/// Bake stack offsets into the endless note queue and any active circles that
/// have **not** entered their approach window yet. Already-visible circles are
/// never moved (esports-stable positions).
pub fn bake_queue_stacks(
    queue: &mut VecDeque<ScheduledNote>,
    circles: &mut [HitCircle],
    preempt_ms: f64,
    cs: f32,
    now: f64,
) {
    let mut unappeared: Vec<usize> = circles
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.hit && !c.missed && c.hit_at - preempt_ms > now)
        .map(|(i, _)| i)
        .collect();

    if unappeared.is_empty() && queue.is_empty() {
        return;
    }

    unappeared.sort_by(|&a, &b| {
        circles[a]
            .hit_at
            .partial_cmp(&circles[b].hit_at)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(circles[a].id.cmp(&circles[b].id))
    });

    // tmp layout: [unappeared circles...][queue notes...] — both time-ordered groups
    // merged by sorting with a source tag so we can write back.
    #[derive(Clone, Copy)]
    enum Src {
        Circle(usize),
        Queue(usize),
    }

    let mut tmp: Vec<HitCircle> = Vec::with_capacity(unappeared.len() + queue.len());
    let mut src: Vec<Src> = Vec::with_capacity(unappeared.len() + queue.len());

    for &i in &unappeared {
        let c = &circles[i];
        tmp.push(HitCircle {
            id: c.id,
            base_x: c.base_x,
            base_y: c.base_y,
            x: c.base_x,
            y: c.base_y,
            hit_at: c.hit_at,
            expire_at: c.expire_at,
            hit: false,
            missed: false,
            stack_height: 0,
            combo_color: c.combo_color,
            combo_number: c.combo_number,
        });
        src.push(Src::Circle(i));
    }
    for (qi, note) in queue.iter().enumerate() {
        tmp.push(HitCircle {
            id: 1_000_000 + qi as u64,
            base_x: note.base_x,
            base_y: note.base_y,
            x: note.base_x,
            y: note.base_y,
            hit_at: note.hit_at,
            expire_at: note.hit_at,
            hit: false,
            missed: false,
            stack_height: 0,
            combo_color: 0,
            combo_number: 1,
        });
        src.push(Src::Queue(qi));
    }

    let mut order: Vec<usize> = (0..tmp.len()).collect();
    order.sort_by(|&a, &b| {
        tmp[a]
            .hit_at
            .partial_cmp(&tmp[b].hit_at)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(tmp[a].id.cmp(&tmp[b].id))
    });
    let mut sorted: Vec<HitCircle> = order.iter().map(|&i| tmp[i].clone()).collect();
    let sorted_src: Vec<Src> = order.iter().map(|&i| src[i]).collect();
    apply_stacking(&mut sorted, preempt_ms, cs);

    for (c, s) in sorted.into_iter().zip(sorted_src) {
        match s {
            Src::Circle(i) => {
                circles[i].stack_height = c.stack_height;
                circles[i].x = c.x;
                circles[i].y = c.y;
            }
            Src::Queue(qi) => {
                if let Some(note) = queue.get_mut(qi) {
                    note.stack_height = c.stack_height;
                    note.x = c.x;
                    note.y = c.y;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::balance::{stack_offset_osu, FIXED_CS};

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
        let preempt = 600.0;
        let mut cs = vec![
            circle(1, 100.0, 100.0, 1000.0),
            circle(2, 100.0, 100.0, 1600.0),
        ];
        apply_stacking(&mut cs, preempt, FIXED_CS);
        assert_eq!(cs[0].stack_height, 0);
        assert_eq!(cs[1].stack_height, 0);
    }

    #[test]
    fn bake_does_not_move_already_visible_circles() {
        let preempt = 600.0;
        let now = 500.0; // circle 1 already visible (hit_at - preempt = 400)
        let mut circles = vec![circle(1, 100.0, 100.0, 1000.0)];
        circles[0].x = 100.0;
        circles[0].y = 100.0;
        let mut queue = VecDeque::from(vec![ScheduledNote {
            hit_at: 1100.0,
            base_x: 100.0,
            base_y: 100.0,
            x: 100.0,
            y: 100.0,
            stack_height: 0,
            kind: crate::game::patterns::PatternKind::Single,
        }]);
        bake_queue_stacks(&mut queue, &mut circles, preempt, FIXED_CS, now);
        assert!(
            (circles[0].x - 100.0).abs() < 0.01 && (circles[0].y - 100.0).abs() < 0.01,
            "visible circle must stay put"
        );
    }
}
