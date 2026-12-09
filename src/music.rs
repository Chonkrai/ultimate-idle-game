use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};

/// Background song playback. Use [`position_ms`] as the gameplay clock in map mode.
pub struct MusicPlayer {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    sink: Option<Sink>,
    volume: Arc<Mutex<f32>>,
    pub playing: bool,
}

impl MusicPlayer {
    pub fn new() -> Self {
        let (stream, handle) = OutputStream::try_default()
            .map(|(s, h)| (Some(s), Some(h)))
            .unwrap_or((None, None));
        Self {
            _stream: stream,
            handle,
            sink: None,
            volume: Arc::new(Mutex::new(0.55)),
            playing: false,
        }
    }

    pub fn set_volume(&self, v: f32) {
        if let Ok(mut g) = self.volume.lock() {
            *g = v.clamp(0.0, 1.0);
        }
        if let Some(sink) = &self.sink {
            sink.set_volume(v.clamp(0.0, 1.0));
        }
    }

    pub fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.playing = false;
    }

    pub fn play_file(&mut self, path: &Path) -> Result<(), String> {
        self.stop();
        let Some(handle) = &self.handle else {
            return Err("no audio output device".into());
        };
        let file = File::open(path).map_err(|e| e.to_string())?;
        let source = Decoder::new(BufReader::new(file)).map_err(|e| e.to_string())?;
        let sink = Sink::try_new(handle).map_err(|e| e.to_string())?;
        let vol = self.volume.lock().map(|v| *v).unwrap_or(0.55);
        sink.set_volume(vol);
        sink.append(source);
        self.sink = Some(sink);
        self.playing = true;
        Ok(())
    }

    /// Audio clock in milliseconds from start of the decode stream.
    pub fn position_ms(&self) -> f64 {
        self.sink
            .as_ref()
            .map(|s| s.get_pos().as_secs_f64() * 1000.0)
            .unwrap_or(0.0)
    }

    pub fn pause(&mut self) {
        if let Some(s) = &self.sink {
            s.pause();
        }
        // Keep `playing` true so MapClock still prefers the frozen sink position
        // rather than jumping to wall elapsed while paused.
    }

    pub fn resume(&mut self) {
        if let Some(s) = &self.sink {
            s.play();
        }
    }

    #[allow(dead_code)]
    pub fn is_sink_paused(&self) -> bool {
        self.sink.as_ref().map(|s| s.is_paused()).unwrap_or(false)
    }

    /// Seek the playing stream to `ms` on the audio timeline. Returns false if
    /// seek is unsupported for the current decoder.
    pub fn try_seek(&self, ms: f64) -> bool {
        let Some(s) = &self.sink else {
            return false;
        };
        s.try_seek(Duration::from_secs_f64((ms / 1000.0).max(0.0)))
            .is_ok()
    }
}
