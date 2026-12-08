use std::io::Cursor;
use std::sync::{Arc, Mutex};

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};

use crate::game::types::Judgment;
use crate::skin::hitsound_paths;

/// Low-latency hitsound playback: samples preloaded into memory, short-lived sinks.
pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    volume: Arc<Mutex<f32>>,
    pub enabled: bool,
    /// Primary sample (normal-hitnormal preferred).
    normal: Option<Arc<Vec<u8>>>,
    clap: Option<Arc<Vec<u8>>>,
    finish: Option<Arc<Vec<u8>>>,
    whistle: Option<Arc<Vec<u8>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (stream, handle) = OutputStream::try_default()
            .map(|(s, h)| (Some(s), Some(h)))
            .unwrap_or((None, None));

        let mut normal = None;
        let mut clap = None;
        let mut finish = None;
        let mut whistle = None;
        for (name, path) in hitsound_paths() {
            if let Ok(bytes) = std::fs::read(&path) {
                let arc = Arc::new(bytes);
                match name.as_str() {
                    "normal-hitnormal.wav" | "soft-hitnormal.wav" | "drum-hitnormal.wav" => {
                        if normal.is_none() {
                            normal = Some(arc);
                        }
                    }
                    "normal-hitclap.wav" => clap = Some(arc),
                    "normal-hitfinish.wav" => finish = Some(arc),
                    "normal-hitwhistle.wav" => whistle = Some(arc),
                    _ => {
                        if normal.is_none() {
                            normal = Some(arc);
                        }
                    }
                }
            }
        }

        Self {
            _stream: stream,
            handle,
            volume: Arc::new(Mutex::new(0.55)),
            enabled: true,
            normal,
            clap,
            finish,
            whistle,
        }
    }

    pub fn set_volume(&self, v: f32) {
        if let Ok(mut g) = self.volume.lock() {
            *g = v.clamp(0.0, 1.0);
        }
    }

    pub fn play(&self, judgment: Judgment) {
        if !self.enabled || judgment == Judgment::Miss {
            return;
        }
        let Some(handle) = &self.handle else { return };
        let vol = self.volume.lock().map(|v| *v).unwrap_or(0.5);
        if vol <= 0.01 {
            return;
        }

        // Prefer normal; clap as backup. Finish/whistle reserved for layered samples later.
        let sample = self
            .normal
            .as_ref()
            .or(self.clap.as_ref())
            .or(self.finish.as_ref())
            .or(self.whistle.as_ref());

        if let Some(bytes) = sample {
            if self.play_bytes(handle, bytes, vol) {
                return;
            }
        }

        self.play_synth(handle, judgment, vol);
    }

    /// Metronome tick for offset calibration.
    pub fn play_tick(&self) {
        let Some(handle) = &self.handle else { return };
        let vol = self.volume.lock().map(|v| *v).unwrap_or(0.5).max(0.2);
        if let Ok(sink) = Sink::try_new(handle) {
            let sr = 44_100;
            let len = (sr as f32 * 0.03) as usize;
            let samples: Vec<f32> = (0..len)
                .map(|i| {
                    let t = i as f32 / sr as f32;
                    let env = (1.0 - t / 0.03).max(0.0);
                    (t * 1200.0 * std::f32::consts::TAU).sin() * env * 0.4
                })
                .collect();
            let source = rodio::buffer::SamplesBuffer::new(1, sr, samples);
            sink.set_volume(vol);
            sink.append(source);
            sink.detach();
        }
    }

    fn play_bytes(&self, handle: &OutputStreamHandle, bytes: &Arc<Vec<u8>>, vol: f32) -> bool {
        let Ok(sink) = Sink::try_new(handle) else {
            return false;
        };
        let cursor = Cursor::new(bytes.as_ref().clone());
        let Ok(source) = Decoder::new(cursor) else {
            return false;
        };
        sink.set_volume(vol);
        sink.append(source);
        sink.detach();
        true
    }

    fn play_synth(&self, handle: &OutputStreamHandle, judgment: Judgment, vol: f32) {
        if let Ok(sink) = Sink::try_new(handle) {
            let freq = match judgment {
                Judgment::Perfect => 880.0,
                Judgment::Good => 660.0,
                Judgment::Ok => 440.0,
                Judgment::Miss => 220.0,
            };
            let sr = 44_100;
            let len = (sr as f32 * 0.05) as usize;
            let samples: Vec<f32> = (0..len)
                .map(|i| {
                    let t = i as f32 / sr as f32;
                    let env = (1.0 - t / 0.05).max(0.0);
                    (t * freq * std::f32::consts::TAU).sin() * env * 0.35
                })
                .collect();
            let source = rodio::buffer::SamplesBuffer::new(1, sr, samples);
            sink.set_volume(vol);
            sink.append(source);
            sink.detach();
        }
    }
}
