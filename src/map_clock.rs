//! Gameplay clock for beatmap play.
//!
//! osu! hit object times are milliseconds on the audio timeline (t=0 = start of the
//! audio file). `AudioLeadIn` is silence *before* that timeline begins.
//!
//! During lead-in we drive time from the wall clock (negative…0). Once audio is
//! started we realign the wall anchor to that instant, prefer the sink position
//! once it is advancing, and never jump backward (no early “catch-up” drift).

use crate::music::MusicPlayer;

#[derive(Debug, Clone)]
pub struct MapClock {
    /// egui time (ms) when the map session began (start of lead-in).
    session_wall_ms: f64,
    lead_in_ms: f64,
    audio_started: bool,
    /// True once sink position has been accepted as the timeline source.
    audio_locked: bool,
    /// Last authoritative gameplay time (ms on audio timeline).
    last_now_ms: f64,
    /// Accumulated wall time spent paused (ms).
    paused_total_ms: f64,
    /// Wall time when the current pause began, if paused.
    paused_at_wall_ms: Option<f64>,
}

impl MapClock {
    pub fn start(wall_now_ms: f64, lead_in_ms: f64) -> Self {
        Self {
            session_wall_ms: wall_now_ms,
            lead_in_ms: lead_in_ms.max(0.0),
            audio_started: false,
            audio_locked: false,
            last_now_ms: -lead_in_ms.max(0.0),
            paused_total_ms: 0.0,
            paused_at_wall_ms: None,
        }
    }

    /// Freeze / unfreeze wall-driven lead-in so pause does not skip the timeline.
    pub fn set_paused(&mut self, paused: bool, wall_now_ms: f64) {
        if paused {
            if self.paused_at_wall_ms.is_none() {
                self.paused_at_wall_ms.replace(wall_now_ms);
            }
        } else if let Some(at) = self.paused_at_wall_ms.take() {
            self.paused_total_ms += (wall_now_ms - at).max(0.0);
        }
    }

    /// Wall elapsed since session start, excluding paused time.
    fn since_session(&self, wall_now_ms: f64) -> f64 {
        let live_pause = self
            .paused_at_wall_ms
            .map(|at| (wall_now_ms - at).max(0.0))
            .unwrap_or(0.0);
        (wall_now_ms - self.session_wall_ms - self.paused_total_ms - live_pause).max(0.0)
    }

    /// Whether lead-in is done and audio should be (or stay) playing.
    pub fn should_start_audio(&self, wall_now_ms: f64) -> bool {
        !self.audio_started && self.since_session(wall_now_ms) >= self.lead_in_ms
    }

    /// Call immediately after `play_file` returns (or fails). Realigns the wall
    /// anchor so timeline t=0 matches “audio start now”, cancelling decode/open delay.
    pub fn mark_audio_started(&mut self, wall_now_ms: f64) {
        self.audio_started = true;
        self.audio_locked = false;
        // session_wall + lead_in + paused == wall_now  ⇒  wall_on_timeline == 0
        let live_pause = self
            .paused_at_wall_ms
            .map(|at| (wall_now_ms - at).max(0.0))
            .unwrap_or(0.0);
        self.session_wall_ms =
            wall_now_ms - self.lead_in_ms - self.paused_total_ms - live_pause;
        self.last_now_ms = 0.0;
    }

    /// Current gameplay time in ms on the audio timeline (may be negative in lead-in).
    /// `audio_offset_ms`: user calibration — subtracted so positive offset makes hits feel later.
    pub fn now_ms(&mut self, wall_now_ms: f64, music: &MusicPlayer, audio_offset_ms: f64) -> f64 {
        let since = self.since_session(wall_now_ms);

        if !self.audio_started {
            let t = since - self.lead_in_ms - audio_offset_ms;
            self.last_now_ms = t;
            return t;
        }

        let wall_on_timeline = since - self.lead_in_ms;
        let audio = music.position_ms();

        let raw = if !music.playing {
            wall_on_timeline
        } else if self.audio_locked {
            // Stay on sink once locked. Only fall back if the sink clearly dies.
            if audio < 1.0 && wall_on_timeline > 1_000.0 {
                wall_on_timeline
            } else {
                audio
            }
        } else if audio >= 15.0 {
            // Sink is advancing — lock onto it.
            self.audio_locked = true;
            audio
        } else {
            // Sink still at ~0 after open/decode: keep wall (realigned at start).
            wall_on_timeline
        };

        let mut t = raw - audio_offset_ms;
        // Never jump backward more than a tiny jitter allowance (prevents catch-up snaps).
        if self.last_now_ms > 0.0 && t < self.last_now_ms - 35.0 {
            t = self.last_now_ms;
        }
        self.last_now_ms = t;
        t
    }

    /// Convert a high-res wall timestamp (egui ms) to map timeline ms using the same rules.
    pub fn wall_to_map_ms(
        &self,
        wall_now_ms: f64,
        music: &MusicPlayer,
        audio_offset_ms: f64,
    ) -> f64 {
        let since = self.since_session(wall_now_ms);
        if !self.audio_started {
            return since - self.lead_in_ms - audio_offset_ms;
        }
        let wall_on_timeline = since - self.lead_in_ms;
        let audio = music.position_ms();
        let raw = if music.playing && (self.audio_locked || audio >= 15.0) {
            audio
        } else {
            wall_on_timeline
        };
        let t = raw - audio_offset_ms;
        // Match now_ms monotonicity for hit presses.
        if self.last_now_ms > 0.0 && t < self.last_now_ms - 35.0 {
            self.last_now_ms
        } else {
            t
        }
    }

    pub fn last_now_ms(&self) -> f64 {
        self.last_now_ms
    }

    pub fn audio_started(&self) -> bool {
        self.audio_started
    }

    /// Jump the gameplay timeline to `target_ms` (audio timeline). Used by intro skip.
    /// Caller must seek the music sink to the same target when audio is playing.
    pub fn skip_to(&mut self, target_ms: f64, wall_now_ms: f64) {
        let target = target_ms.max(0.0);
        let live_pause = self
            .paused_at_wall_ms
            .map(|at| (wall_now_ms - at).max(0.0))
            .unwrap_or(0.0);
        self.audio_started = true;
        // Prefer sink after seek settles; wall stays aligned as fallback.
        self.audio_locked = false;
        self.session_wall_ms =
            wall_now_ms - self.lead_in_ms - target - self.paused_total_ms - live_pause;
        self.last_now_ms = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lead_in_stays_negative_until_audio() {
        let mut clock = MapClock::start(1_000.0, 500.0);
        let music = MusicPlayer::new();
        let t = clock.now_ms(1_200.0, &music, 0.0);
        assert!(t < 0.0, "expected negative during lead-in, got {t}");
        assert!(clock.should_start_audio(1_500.0));
        assert!(!clock.should_start_audio(1_400.0));
        clock.mark_audio_started(1_500.0);
        assert!((clock.last_now_ms() - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn audio_offset_shifts_timeline() {
        let mut clock = MapClock::start(0.0, 0.0);
        clock.mark_audio_started(0.0);
        let music = MusicPlayer::new();
        // No sink → wall path; offset 50 → gameplay time is 50 ms earlier.
        let t = clock.now_ms(200.0, &music, 50.0);
        assert!((t - 150.0).abs() < 0.01, "got {t}");
    }

    #[test]
    fn pause_does_not_advance_lead_in() {
        let mut clock = MapClock::start(0.0, 1_000.0);
        let music = MusicPlayer::new();
        let t0 = clock.now_ms(200.0, &music, 0.0);
        clock.set_paused(true, 200.0);
        // 500 ms of wall while paused should not move lead-in.
        assert!(!clock.should_start_audio(700.0));
        clock.set_paused(false, 700.0);
        let t1 = clock.now_ms(700.0, &music, 0.0);
        assert!((t1 - t0).abs() < 0.01, "paused lead-in jumped: {t0} -> {t1}");
        // After resume, another 300 ms of real time advances normally.
        let t2 = clock.now_ms(1_000.0, &music, 0.0);
        assert!((t2 - (t0 + 300.0)).abs() < 0.01, "got {t2} from {t0}");
    }

    #[test]
    fn pause_after_audio_keeps_last_now_stable() {
        let mut clock = MapClock::start(0.0, 0.0);
        clock.mark_audio_started(0.0);
        let music = MusicPlayer::new();
        // No sink → wall path before pause.
        let t0 = clock.now_ms(500.0, &music, 0.0);
        assert!((t0 - 500.0).abs() < 0.01, "got {t0}");
        clock.set_paused(true, 500.0);
        // Caller freezes on last_now while paused (app path); wall still ticks.
        assert!((clock.last_now_ms() - t0).abs() < 0.01);
        clock.set_paused(false, 2_000.0);
        // Resume must not include the 1500 ms pause in wall-driven time.
        let t1 = clock.now_ms(2_000.0, &music, 0.0);
        assert!(
            (t1 - 500.0).abs() < 0.01,
            "post-audio pause leaked into timeline: {t1}"
        );
        let t2 = clock.now_ms(2_250.0, &music, 0.0);
        assert!((t2 - 750.0).abs() < 0.01, "got {t2}");
    }

    #[test]
    fn mark_audio_started_realigns_after_blocking_open() {
        let mut clock = MapClock::start(0.0, 0.0);
        let music = MusicPlayer::new();
        // Simulate play_file blocking for 250 ms before mark.
        clock.mark_audio_started(250.0);
        let t = clock.now_ms(250.0, &music, 0.0);
        assert!(
            t.abs() < 0.01,
            "timeline should be ~0 right after delayed audio start, got {t}"
        );
        let t2 = clock.now_ms(450.0, &music, 0.0);
        assert!((t2 - 200.0).abs() < 0.01, "got {t2}");
    }

    #[test]
    fn timeline_does_not_jump_backward() {
        let mut clock = MapClock::start(0.0, 0.0);
        clock.mark_audio_started(0.0);
        let music = MusicPlayer::new();
        let t0 = clock.now_ms(300.0, &music, 0.0);
        // Even if a stale read would go backward, clock stays monotonic.
        let t1 = clock.now_ms(100.0, &music, 0.0);
        assert!(t1 + 0.01 >= t0 - 35.0, "jumped backward: {t0} -> {t1}");
    }

    #[test]
    fn skip_to_jumps_timeline_forward() {
        let mut clock = MapClock::start(0.0, 1_500.0);
        let music = MusicPlayer::new();
        let _ = clock.now_ms(200.0, &music, 0.0);
        clock.skip_to(29_000.0, 200.0);
        assert!(clock.audio_started());
        let t = clock.now_ms(200.0, &music, 0.0);
        assert!((t - 29_000.0).abs() < 0.01, "got {t}");
        let t2 = clock.now_ms(700.0, &music, 0.0);
        assert!((t2 - 29_500.0).abs() < 0.01, "got {t2}");
    }
}
