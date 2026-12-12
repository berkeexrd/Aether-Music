//! Native pure-Rust audio playback engine with real-time 10-band Biquad EQ DSP.
//!
//! Uses `rodio` + `symphonia` (`symphonia-all`) to decode YouTube AAC/M4A streams
//! and local MP3/FLAC/WAV/OGG/M4A files directly on the OS audio device with
//! zero WebView, zero FFmpeg, and zero external processes.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder as SymDecoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub const EQ_BANDS_HZ: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_BAND_LABELS: [&str; 10] = [
    "32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K",
];

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EqSettings {
    pub enabled: bool,
    pub bass_boost: bool,
    #[serde(default)]
    pub preamp_db: f32,
    #[serde(default = "default_true")]
    pub normalize: bool,
    pub preset_name: String,
    pub bands_db: [f32; 10],
}

fn default_true() -> bool {
    true
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            bass_boost: false,
            preamp_db: 0.0,
            normalize: true,
            preset_name: "Flat".to_string(),
            bands_db: [0.0; 10],
        }
    }
}

pub fn eq_presets() -> Vec<(&'static str, &'static str, [f32; 10])> {
    vec![
        ("Flat", "Düz", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ("Bass", "Bas", [7.0, 6.0, 4.5, 2.5, 0.5, 0.0, 0.0, 0.5, 1.0, 1.5]),
        ("Vocal", "Vokal", [-2.0, -2.0, -1.0, 1.0, 3.5, 4.5, 4.0, 2.5, 1.0, 0.0]),
        ("Electronic", "Elektronik", [5.5, 4.5, 2.0, 0.0, -1.5, 0.5, 2.0, 3.5, 4.5, 5.0]),
        ("Rock", "Rock", [4.5, 3.5, 1.5, -0.5, -1.0, 0.5, 2.5, 3.5, 4.0, 3.5]),
        ("Pop", "Pop", [-1.0, 1.5, 3.5, 4.0, 2.5, 0.0, -1.0, -1.0, 1.5, 2.5]),
        ("Jazz", "Caz", [3.0, 2.0, 1.0, 2.0, -1.5, -1.5, 0.0, 1.5, 2.5, 3.5]),
        ("Acoustic", "Akustik", [3.5, 2.5, 1.0, 0.5, 1.5, 1.5, 2.5, 3.0, 2.5, 1.5]),
        ("Late Night", "Gece Modu", [3.0, 2.0, 0.5, 0.0, 1.0, 2.0, 1.5, 0.0, -1.5, -2.5]),
    ]
}

#[derive(Debug, Clone, Default)]
pub struct AudioSnapshot {
    pub playing: bool,
    pub is_mixing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub finished_seq: u64,
    pub error: Option<String>,
}

enum AudioCmd {
    LoadFile {
        seq: u64,
        path: PathBuf,
        fallback_duration: f64,
        seek_secs: f64,
        crossfade_secs: f64,
    },
    Play,
    Pause,
    Stop,
    Seek(f64),
    SetVolume(f32),
    ReopenOutput,
    Shutdown,
}

pub struct NativeAudioEngine {
    tx: Sender<AudioCmd>,
    eq: Arc<RwLock<EqSettings>>,
    snapshot: Arc<RwLock<AudioSnapshot>>,
    seq_counter: AtomicU64,
    muted: AtomicBool,
    volume: Arc<RwLock<f32>>,
}

impl NativeAudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let eq = Arc::new(RwLock::new(EqSettings::default()));
        let snapshot = Arc::new(RwLock::new(AudioSnapshot::default()));
        let volume = Arc::new(RwLock::new(0.85f32));

        let eq_c = Arc::clone(&eq);
        let snap_c = Arc::clone(&snapshot);
        std::thread::Builder::new()
            .name("aether-audio-engine".to_string())
            .spawn(move || audio_thread_loop(rx, eq_c, snap_c))
            .expect("failed to spawn audio thread");

        Self {
            tx,
            eq,
            snapshot,
            seq_counter: AtomicU64::new(1),
            muted: AtomicBool::new(false),
            volume,
        }
    }

    pub fn load_file(&self, path: PathBuf, fallback_duration: f64, seek_secs: f64) -> u64 {
        self.load_file_with_crossfade(path, fallback_duration, seek_secs, 0.0)
    }

    pub fn load_file_with_crossfade(
        &self,
        path: PathBuf,
        fallback_duration: f64,
        seek_secs: f64,
        crossfade_secs: f64,
    ) -> u64 {
        let seq = self.seq_counter.fetch_add(1, Ordering::SeqCst);
        let _ = self.tx.send(AudioCmd::LoadFile {
            seq,
            path,
            fallback_duration,
            seek_secs,
            crossfade_secs: crossfade_secs.clamp(0.0, 12.0),
        });
        seq
    }

    pub fn play(&self) {
        let _ = self.tx.send(AudioCmd::Play);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(AudioCmd::Pause);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.tx.send(AudioCmd::Seek(secs.max(0.0)));
    }

    pub fn set_volume(&self, v: f32) {
        let clamped = v.clamp(0.0, 1.0);
        *self.volume.write() = clamped;
        if !self.muted.load(Ordering::SeqCst) {
            let _ = self.tx.send(AudioCmd::SetVolume(clamped));
        }
    }

    pub fn volume(&self) -> f32 {
        *self.volume.read()
    }

    pub fn set_muted(&self, m: bool) {
        self.muted.store(m, Ordering::SeqCst);
        let effective = if m { 0.0 } else { *self.volume.read() };
        let _ = self.tx.send(AudioCmd::SetVolume(effective));
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::SeqCst)
    }

    pub fn reopen_output(&self) {
        let _ = self.tx.send(AudioCmd::ReopenOutput);
    }

    pub fn eq_settings(&self) -> EqSettings {
        self.eq.read().clone()
    }

    pub fn set_eq_settings(&self, next: EqSettings) {
        *self.eq.write() = next;
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.snapshot.read().clone()
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(AudioCmd::Shutdown);
    }
}

impl Drop for NativeAudioEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn open_output() -> Option<(OutputStream, OutputStreamHandle)> {
    OutputStream::try_default().ok()
}

fn audio_thread_loop(
    rx: Receiver<AudioCmd>,
    eq: Arc<RwLock<EqSettings>>,
    snapshot: Arc<RwLock<AudioSnapshot>>,
) {
    let mut output = open_output();
    let mut sink: Option<Sink> = None;
    let mut fading_sink: Option<(Sink, Instant, f64)> = None;
    let mut current_seq: u64 = 0;
    let mut current_vol: f32 = 0.85;
    let mut current_dur: f64 = 0.0;
    let mut current_path: Option<PathBuf> = None;
    let mut reported_finish_seq: u64 = 0;

    loop {
        let timeout = if fading_sink.is_some() {
            Duration::from_millis(28)
        } else {
            Duration::from_millis(55)
        };
        let cmd = rx.recv_timeout(timeout);
        match cmd {
            Ok(AudioCmd::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some((f, _, _)) = fading_sink.take() {
                    f.stop();
                }
                if let Some(s) = sink.take() {
                    s.stop();
                }
                break;
            }
            Ok(AudioCmd::ReopenOutput) => {
                if let Some((f, _, _)) = fading_sink.take() {
                    f.stop();
                }
                let was_playing = sink.as_ref().map(|s| !s.is_paused() && !s.empty()).unwrap_or(false);
                let pos = sink.as_ref().map(|s| s.get_pos().as_secs_f64()).unwrap_or(0.0);
                if let Some(s) = sink.take() {
                    s.stop();
                }
                output = open_output();
                if let (Some(ref path), Some((_, ref handle))) = (&current_path, &output) {
                    if let Ok((new_sink, dur)) = build_sink_for_file(handle, path, Arc::clone(&eq), current_vol) {
                        if pos > 0.5 {
                            let _ = new_sink.try_seek(Duration::from_secs_f64(pos));
                        }
                        if !was_playing {
                            new_sink.pause();
                        }
                        if dur > 0.0 {
                            current_dur = dur;
                        }
                        sink = Some(new_sink);
                    }
                }
            }
            Ok(AudioCmd::LoadFile {
                seq,
                path,
                fallback_duration,
                seek_secs,
                crossfade_secs,
            }) => {
                if let Some((old_fade, _, _)) = fading_sink.take() {
                    old_fade.stop();
                }

                let can_crossfade = crossfade_secs >= 0.5
                    && sink
                        .as_ref()
                        .map(|s| !s.is_paused() && !s.empty())
                        .unwrap_or(false);

                if !can_crossfade {
                    if let Some(s) = sink.take() {
                        s.stop();
                    }
                }

                current_seq = seq;
                current_path = Some(path.clone());
                if output.is_none() {
                    output = open_output();
                }
                let Some((_, ref handle)) = output else {
                    let mut st = snapshot.write();
                    st.playing = false;
                    st.is_mixing = false;
                    st.error = Some("No audio output device available".to_string());
                    continue;
                };

                let init_vol = if can_crossfade { 0.01 } else { current_vol };
                match build_sink_for_file(handle, &path, Arc::clone(&eq), init_vol) {
                    Ok((new_sink, decoded_dur)) => {
                        if can_crossfade {
                            if let Some(prev) = sink.take() {
                                fading_sink = Some((prev, Instant::now(), crossfade_secs));
                            }
                        }
                        current_dur = if decoded_dur > 0.0 {
                            decoded_dur
                        } else {
                            fallback_duration
                        };
                        if seek_secs > 0.25 {
                            let _ = new_sink.try_seek(Duration::from_secs_f64(seek_secs));
                        }
                        new_sink.play();
                        sink = Some(new_sink);
                        let mut st = snapshot.write();
                        st.playing = true;
                        st.is_mixing = fading_sink.is_some();
                        st.position_secs = seek_secs;
                        st.duration_secs = current_dur;
                        st.error = None;
                    }
                    Err(err) => {
                        if let Some(prev) = sink.take() {
                            prev.stop();
                        }
                        let mut st = snapshot.write();
                        st.playing = false;
                        st.is_mixing = false;
                        st.error = Some(err);
                    }
                }
            }
            Ok(AudioCmd::Play) => {
                if let Some(ref s) = sink {
                    s.play();
                }
                if let Some((ref f, _, _)) = fading_sink {
                    f.play();
                }
            }
            Ok(AudioCmd::Pause) => {
                if let Some(ref s) = sink {
                    s.pause();
                }
                if let Some((ref f, _, _)) = fading_sink {
                    f.pause();
                }
            }
            Ok(AudioCmd::Stop) => {
                if let Some((f, _, _)) = fading_sink.take() {
                    f.stop();
                }
                if let Some(s) = sink.take() {
                    s.stop();
                }
                current_path = None;
                let mut st = snapshot.write();
                st.playing = false;
                st.is_mixing = false;
                st.position_secs = 0.0;
            }
            Ok(AudioCmd::Seek(secs)) => {
                if let Some(ref s) = sink {
                    let _ = s.try_seek(Duration::from_secs_f64(secs));
                    snapshot.write().position_secs = secs;
                }
            }
            Ok(AudioCmd::SetVolume(v)) => {
                current_vol = v;
                if fading_sink.is_none() {
                    if let Some(ref s) = sink {
                        s.set_volume(v);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }

        // Smooth equal-power dual-deck crossfade ramp!
        if let Some((ref old_s, started, dur_secs)) = fading_sink {
            let t = (started.elapsed().as_secs_f64() / dur_secs.max(0.25)).clamp(0.0, 1.0) as f32;
            let fade_out = (t * PI * 0.5).cos().max(0.0);
            let fade_in = (t * PI * 0.5).sin().min(1.0);
            old_s.set_volume(current_vol * fade_out);
            if let Some(ref active_s) = sink {
                active_s.set_volume(current_vol * fade_in);
            }
            if t >= 1.0 || old_s.empty() {
                if let Some((done_s, _, _)) = fading_sink.take() {
                    done_s.stop();
                }
                if let Some(ref active_s) = sink {
                    active_s.set_volume(current_vol);
                }
            }
        }

        if let Some(ref s) = sink {
            let empty = s.empty();
            let paused = s.is_paused();
            let pos = s.get_pos().as_secs_f64();
            let mut st = snapshot.write();
            st.playing = !paused && !empty;
            st.is_mixing = fading_sink.is_some();
            st.position_secs = if current_dur > 0.0 {
                pos.min(current_dur)
            } else {
                pos
            };
            st.duration_secs = current_dur;
            if empty && current_seq != 0 && reported_finish_seq != current_seq {
                reported_finish_seq = current_seq;
                st.finished_seq = current_seq;
            }
        }
    }
}

/// Verify a file on disk can be probed and decoded by Symphonia before playback.
/// Returns the detected duration in seconds (or 0.0 if unknown).
pub fn probe_file_decodable(path: &std::path::Path) -> Result<f64, String> {
    let file = File::open(path).map_err(|e| format!("Audio file open error: {e}"))?;
    let ext = path.extension().and_then(|s| s.to_str());
    let src = SymphoniaSource::from_media_source(Box::new(file), ext)?;
    Ok(src
        .total_duration()
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0))
}

fn build_sink_for_file(
    handle: &OutputStreamHandle,
    path: &PathBuf,
    eq: Arc<RwLock<EqSettings>>,
    volume: f32,
) -> Result<(Sink, f64), String> {
    let file = File::open(path).map_err(|e| format!("Audio file open error: {e}"))?;
    let ext = path.extension().and_then(|s| s.to_str());
    let source = SymphoniaSource::from_media_source(Box::new(file), ext)?;
    let total_dur = source
        .total_duration()
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);

    let sink = Sink::try_new(handle).map_err(|e| format!("Audio sink error: {e}"))?;
    sink.set_volume(volume);
    let eq_source = EqSource::new(source, eq);
    sink.append(eq_source);
    Ok((sink, total_dur))
}

struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn SymDecoder>,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    duration: Option<Duration>,
    buf: VecDeque<f32>,
}

impl SymphoniaSource {
    fn from_media_source(src: Box<dyn MediaSource>, ext_hint: Option<&str>) -> Result<Self, String> {
        let mss = MediaSourceStream::new(src, Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = ext_hint {
            if !ext.eq_ignore_ascii_case("bin") && !ext.eq_ignore_ascii_case("part") {
                hint.with_extension(ext);
            }
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("Audio probe error: {e}"))?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "No decodable audio track found".to_string())?;
        let track_id = track.id;
        let params = track.codec_params.clone();

        let decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|e| format!("Audio codec init error: {e}"))?;

        let sample_rate = params.sample_rate.unwrap_or(44_100);
        let channels = params
            .channels
            .map(|c| c.count() as u16)
            .unwrap_or(2)
            .max(1);
        let duration = match (params.n_frames, params.time_base) {
            (Some(frames), Some(tb)) => {
                let t = tb.calc_time(frames);
                Some(Duration::from_secs_f64(t.seconds as f64 + t.frac))
            }
            (Some(frames), None) => Some(Duration::from_secs_f64(frames as f64 / sample_rate as f64)),
            _ => None,
        };

        let mut s = Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration,
            buf: VecDeque::with_capacity(8192),
        };
        s.decode_next_packet();
        Ok(s)
    }

    fn decode_next_packet(&mut self) -> bool {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => return false,
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    self.sample_rate = spec.rate;
                    self.channels = (spec.channels.count() as u16).max(1);
                    let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                    sample_buf.copy_interleaved_ref(decoded);
                    self.buf.extend(sample_buf.samples().iter().copied());
                    if !self.buf.is_empty() {
                        return true;
                    }
                }
                Err(SymError::DecodeError(_)) => continue,
                Err(_) => return false,
            }
        }
    }
}

impl Iterator for SymphoniaSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        if let Some(sample) = self.buf.pop_front() {
            return Some(sample);
        }
        if self.decode_next_packet() {
            self.buf.pop_front()
        } else {
            None
        }
    }
}

impl Source for SymphoniaSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let secs = pos.as_secs();
        let frac = pos.subsec_nanos() as f64 / 1_000_000_000.0;
        let _ = self.format.seek(
            SeekMode::Coarse,
            SeekTo::Time {
                time: Time::new(secs, frac),
                track_id: Some(self.track_id),
            },
        );
        self.decoder.reset();
        self.buf.clear();
        Ok(())
    }
}

// ------------------------------------------------ Real-time 10-Band Biquad EQ

#[derive(Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f32, c: &BiquadCoeffs) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

fn peaking_eq(sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) -> BiquadCoeffs {
    if gain_db.abs() < 0.05 || freq_hz >= sample_rate * 0.45 {
        return BiquadCoeffs {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
    }
    let a = 10.0f32.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * freq_hz / sample_rate;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q);

    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w0;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha / a;

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

struct EqSource<S> {
    inner: S,
    eq: Arc<RwLock<EqSettings>>,
    channels: usize,
    sample_rate: u32,
    cur_channel: usize,
    sample_counter: u32,
    enabled: bool,
    preamp_gain: f32,
    normalize: bool,
    coeffs: [BiquadCoeffs; 10],
    states: Vec<[BiquadState; 10]>,
}

impl<S: Source<Item = f32>> EqSource<S> {
    fn new(inner: S, eq: Arc<RwLock<EqSettings>>) -> Self {
        let channels = inner.channels().max(1) as usize;
        let sample_rate = inner.sample_rate().max(8000);
        let mut s = Self {
            inner,
            eq,
            channels,
            sample_rate,
            cur_channel: 0,
            sample_counter: 0,
            enabled: false,
            preamp_gain: 1.0,
            normalize: true,
            coeffs: [BiquadCoeffs::default(); 10],
            states: vec![[BiquadState::default(); 10]; channels],
        };
        s.refresh_coeffs();
        s
    }

    fn refresh_coeffs(&mut self) {
        let cfg = self.eq.read().clone();
        self.enabled = cfg.enabled || cfg.bass_boost;
        self.normalize = cfg.normalize;
        self.preamp_gain = if cfg.enabled {
            10.0f32.powf(cfg.preamp_db.clamp(-6.0, 6.0) / 20.0)
        } else {
            1.0
        };
        let sr = self.sample_rate as f32;
        for i in 0..10 {
            let mut db = if cfg.enabled { cfg.bands_db[i] } else { 0.0 };
            if cfg.bass_boost {
                if i == 0 {
                    db += 4.5;
                } else if i == 1 {
                    db += 3.5;
                } else if i == 2 {
                    db += 1.5;
                }
            }
            self.coeffs[i] = peaking_eq(sr, EQ_BANDS_HZ[i], 1.25, db.clamp(-12.0, 12.0));
        }
    }
}

impl<S: Source<Item = f32>> Iterator for EqSource<S> {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        let mut x = self.inner.next()?;
        self.sample_counter = self.sample_counter.wrapping_add(1);
        if self.sample_counter & 1023 == 0 {
            self.refresh_coeffs();
        }
        let ch = self.cur_channel;
        self.cur_channel = (self.cur_channel + 1) % self.channels;

        if self.enabled {
            x *= self.preamp_gain;
            let ch_states = &mut self.states[ch];
            for i in 0..10 {
                x = ch_states[i].process(x, &self.coeffs[i]);
            }
        }
        if self.normalize && x.abs() > 0.85 {
            x = x.signum() * (0.85 + 0.15 * ((x.abs() - 0.85) / 0.15).tanh());
        }
        Some(x.clamp(-0.98, 0.98))
    }
}

impl<S: Source<Item = f32>> Source for EqSource<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        for ch in &mut self.states {
            *ch = [BiquadState::default(); 10];
        }
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::innertube::InnerTubeEngine;
    use std::io::Cursor;

    #[tokio::test]
    async fn live_youtube_aac_decode_and_eq_dsp() {
        let engine = InnerTubeEngine::new();
        for q in ["sezen aksu", "kordel sakla", "semicenk"] {
            let songs = engine.search_songs(q, 2).await.expect("search failed");
            assert!(!songs.is_empty(), "no results for {q}");
            let vid = &songs[0].video_id;
            let t0 = std::time::Instant::now();
            let (rec, bytes, ctype) = engine
                .resolve_and_download_audio(vid, "normal", false)
                .await
                .unwrap_or_else(|e| panic!("failed for {q} ({vid}): {e}"));
            assert!(rec.info.url.starts_with("https://"));
            assert!(bytes.len() > 50_000, "downloaded audio too small: {}", bytes.len());

            let source = SymphoniaSource::from_media_source(Box::new(Cursor::new(bytes.clone())), None)
                .expect("Symphonia M4A/AAC decode failed");
            let sr = source.sample_rate();
            let ch = source.channels();
            let eq = Arc::new(RwLock::new(EqSettings {
                enabled: true,
                bass_boost: true,
                preamp_db: 0.0,
                normalize: true,
                preset_name: "Bass Boost".to_string(),
                bands_db: [6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.5, 1.0, 1.5, 1.5],
            }));
            let mut eq_src = EqSource::new(source, eq);
            let mut sample_count = 0usize;
            let mut peak = 0.0f32;
            for _ in 0..4096 {
                if let Some(s) = eq_src.next() {
                    assert!(s.is_finite(), "EQ DSP produced NaN/Inf");
                    peak = peak.max(s.abs());
                    sample_count += 1;
                }
            }
            println!(
                "OK [{q}] {vid} ({ctype}) in {:.2}s: sr={sr}Hz ch={ch} bytes={} peak={peak:.4}",
                t0.elapsed().as_secs_f32(),
                bytes.len()
            );
            assert!(sr >= 22050);
            assert!(ch >= 1);
            assert_eq!(sample_count, 4096);
        }
    }
}
