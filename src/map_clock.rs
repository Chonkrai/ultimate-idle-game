//! Gameplay clock for beatmap play.
//!
//! osu! hit object times are milliseconds on the audio timeline (t=0 = start of the
//! audio file). `AudioLeadIn` is silence *before* that timeline begins.
//!
//! During lead-in we drive time from the wall clock (negative…0). Once audio is
//! playing we prefer the sink position; if the sink stalls we fall back to wall
//! elapsed so gameplay never freezes.

use crate::music::MusicPlayer;

#[derive(Debug, Clone)]
pub struct MapClock {
    /// egui time (ms) when the map session began (start of lead-in).
    session_wall_ms: f64,
    lead_in_ms: f64,
    audio_started: bool,
    /// Last authoritative gameplay time (ms on audio timeline).
    last_now_ms: f64,
}

impl MapClock {
    pub fn start(wall_now_ms: f64, lead_in_ms: f64) -> Self {
        Self {
            session_wall_ms: wall_now_ms,
            lead_in_ms: lead_in_ms.max(0.0),
            audio_started: false,
            last_now_ms: -lead_in_ms.max(0.0),
        }
    }

    /// Wall elapsed since session start.
    fn since_session(&self, wall_now_ms: f64) -> f64 {
        (wall_now_ms - self.session_wall_ms).max(0.0)
    }

    /// Whether lead-in is done and audio should be (or stay) playing.
    pub fn should_start_audio(&self, wall_now_ms: f64) -> bool {
        !self.audio_started && self.since_session(wall_now_ms) >= self.lead_in_ms
    }

    pub fn mark_audio_started(&mut self) {
        self.audio_started = true;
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

        // Sink stalled / failed: keep moving with wall so objects don't freeze.
        // When not playing (failed start), still advance on wall — pause is handled by the caller.
        let raw = if music.playing && audio < 1.0 && wall_on_timeline > 400.0 {
            wall_on_timeline
        } else if music.playing {
            // Prefer audio clock; if it lags wall by a huge amount, ease toward wall
            // only when audio is clearly stuck (not normal decode jitter).
            if wall_on_timeline - audio > 1500.0 && audio < wall_on_timeline * 0.25 {
                wall_on_timeline
            } else {
                audio
            }
        } else {
            wall_on_timeline
        };

        let t = raw - audio_offset_ms;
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
        let raw = if music.playing && audio >= 1.0 {
            audio
        } else {
            wall_on_timeline
        };
        raw - audio_offset_ms
    }

    pub fn last_now_ms(&self) -> f64 {
        self.last_now_ms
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
        clock.mark_audio_started();
        assert!((clock.last_now_ms() - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn audio_offset_shifts_timeline() {
        let mut clock = MapClock::start(0.0, 0.0);
        clock.mark_audio_started();
        let music = MusicPlayer::new();
        // No sink → wall path; offset 50 → gameplay time is 50 ms earlier.
        let t = clock.now_ms(200.0, &music, 50.0);
        assert!((t - 150.0).abs() < 0.01, "got {t}");
    }
}
