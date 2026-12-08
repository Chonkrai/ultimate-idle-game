use std::fs::File;
use std::io::BufReader;
use std::sync::{Arc, Mutex};

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};

use crate::game::types::Judgment;

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    volume: Arc<Mutex<f32>>,
    pub enabled: bool,
    wav_bytes: Option<Arc<Vec<u8>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (stream, handle) = OutputStream::try_default()
            .map(|(s, h)| (Some(s), Some(h)))
            .unwrap_or((None, None));
        let wav_bytes = crate::skin::hitsound_path().and_then(|p| std::fs::read(p).ok().map(Arc::new));
        Self {
            _stream: stream,
            handle,
            volume: Arc::new(Mutex::new(0.55)),
            enabled: true,
            wav_bytes,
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

        if let Some(bytes) = &self.wav_bytes {
            if let Ok(sink) = Sink::try_new(handle) {
                let cursor = std::io::Cursor::new(bytes.as_ref().clone());
                if let Ok(source) = Decoder::new(BufReader::new(cursor)) {
                    sink.set_volume(vol);
                    sink.append(source);
                    sink.detach();
                    return;
                }
            }
        }

        // Synth fallback: short noise blip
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

// Silence unused import warning paths on some rodio feature sets
#[allow(dead_code)]
fn _keep_file_type(_: File) {}
