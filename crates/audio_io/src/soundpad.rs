use std::f32::consts::TAU;
use std::fmt;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const PAD_COUNT: usize = 12;
const SYNTH_SR: u32 = 48_000;
const MAX_DECODE_SECONDS: f32 = 60.0_f32;

pub struct SoundpadSample {
    pub frames: Vec<[f32; 2]>,
    pub sample_rate: u32,
    pub duration_sec: f32,
}

impl fmt::Debug for SoundpadSample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoundpadSample")
            .field("frames", &self.frames.len())
            .field("sample_rate", &self.sample_rate)
            .field("duration_sec", &self.duration_sec)
            .finish()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SoundpadAudioParams {
    pub master_volume: f32,
    pub cut_self: bool,
    pub route_to_mixer: bool,
    pub bus_muted: bool,
    pub bus_gain_db: f32,
    pub bus_pan: f32,
    pub bus_comp: bool,
    pub pad_volumes: [f32; PAD_COUNT],
    pub pad_pitch_st: [f32; PAD_COUNT],
    pub pad_loop: [bool; PAD_COUNT],
}

impl Default for SoundpadAudioParams {
    fn default() -> Self {
        Self {
            master_volume: 0.90_f32,
            cut_self: true,
            route_to_mixer: true,
            bus_muted: false,
            bus_gain_db: 0.0_f32,
            bus_pan: 0.0_f32,
            bus_comp: true,
            pad_volumes: [0.85_f32; PAD_COUNT],
            pad_pitch_st: [0.0_f32; PAD_COUNT],
            pad_loop: [false; PAD_COUNT],
        }
    }
}

#[derive(Debug, Clone)]
pub struct SoundpadTelemetry {
    pub playing: [bool; PAD_COUNT],
    pub progress_sec: [f32; PAD_COUNT],
    pub bus_level: f32,
}

impl Default for SoundpadTelemetry {
    fn default() -> Self {
        Self {
            playing: [false; PAD_COUNT],
            progress_sec: [0.0_f32; PAD_COUNT],
            bus_level: 0.0_f32,
        }
    }
}

pub fn decode_audio_file(path: &Path) -> Result<SoundpadSample, String> {
    let file = File::open(path).map_err(|e| format!("open file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("unsupported format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| String::from("no audio track found"))?;

    let track_id = track.id;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(48_000);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("decoder init: {e}"))?;

    let mut frames: Vec<[f32; 2]> = Vec::new();
    let max_frames = ((sample_rate.max(8_000) as f32) * MAX_DECODE_SECONDS) as usize;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(format!("read packet: {e}")),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                sample_rate = spec.rate.max(8_000);
                let ch = spec.channels.count().max(1);
                let mut sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                sbuf.copy_interleaved_ref(decoded);
                let samples = sbuf.samples();

                if ch == 1 {
                    for &s in samples {
                        frames.push([s, s]);
                        if frames.len() >= max_frames {
                            break;
                        }
                    }
                } else {
                    for chunk in samples.chunks_exact(ch) {
                        frames.push([chunk[0], chunk[1]]);
                        if frames.len() >= max_frames {
                            break;
                        }
                    }
                }

                if frames.len() >= max_frames {
                    break;
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(_)) => break,
            Err(e) => return Err(format!("decode: {e}")),
        }
    }

    if frames.is_empty() {
        return Err(String::from("decoded audio is empty"));
    }

    let duration_sec = (frames.len() as f32) / (sample_rate as f32);
    Ok(SoundpadSample {
        frames,
        sample_rate,
        duration_sec,
    })
}

#[inline]
fn next_noise(rng: &mut u32) -> f32 {
    let mut x = *rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *rng = x;
    ((x as f32) / (u32::MAX as f32)) * 2.0_f32 - 1.0_f32
}

pub fn synth_builtin_pad(pad_idx: usize) -> Option<SoundpadSample> {
    let sr = SYNTH_SR as f32;
    let duration_sec = match pad_idx {
        0 => 1.6_f32, // AIRHORN
        1 => 1.4_f32, // VINE BOOM
        2 => 0.9_f32, // GLITCH HIT
        3 => 1.5_f32, // STATIC BURST
        4 => 2.2_f32, // BASS DROP
        5 => 2.4_f32, // CRICKETS
        6 => 1.1_f32, // ALERT BEEP
        7 => 1.6_f32, // METAL CLANG
        _ => return None,
    };

    let len = (duration_sec * sr) as usize;
    let mut frames = Vec::with_capacity(len);
    let mut rng: u32 = 0x27C0_BA17 ^ ((pad_idx as u32 + 1) * 0x9E37_79B9);
    let mut ph_a = 0.0_f32;
    let mut lp_state = 0.0_f32;

    for i in 0..len {
        let t = (i as f32) / sr;
        let u = (i as f32) / (len as f32);
        let fade_in = (t / 0.008_f32).clamp(0.0_f32, 1.0_f32);
        let fade_out = ((duration_sec - t) / 0.025_f32).clamp(0.0_f32, 1.0_f32);
        let edge = fade_in * fade_out;

        let (l, r) = match pad_idx {
            // 0: AIRHORN (три расстроенные пилы + брасс-драйв)
            0 => {
                let env = if t < 0.14_f32 {
                    1.0_f32
                } else if t < 0.21_f32 {
                    0.18_f32
                } else if t < 0.35_f32 {
                    1.0_f32
                } else if t < 0.42_f32 {
                    0.18_f32
                } else {
                    (1.0_f32 - ((t - 0.42_f32) / 1.18_f32).powf(2.2_f32)).max(0.0_f32)
                };
                let vib = 1.0_f32 + 0.008_f32 * (TAU * 7.0_f32 * t).sin();
                let freqs = [392.0_f32, 493.88_f32, 587.33_f32, 783.99_f32];
                let mut sum = 0.0_f32;
                for (k, &f) in freqs.iter().enumerate() {
                    let p = (t * f * vib * (1.0_f32 + (k as f32) * 0.0025_f32)).fract();
                    sum += (p * 2.0_f32 - 1.0_f32) * 0.28_f32;
                }
                let y = (sum * 2.1_f32).tanh() * env * 0.65_f32;
                (y, y)
            }
            // 1: VINE BOOM (ударный транзиент + глубокий суббас-свип)
            1 => {
                let f = 145.0_f32 * (-t * 14.0_f32).exp() + 36.0_f32;
                ph_a = (ph_a + TAU * f / sr).rem_euclid(TAU);
                let sub = ph_a.sin() * (-t * 2.4_f32).exp();
                let punch = next_noise(&mut rng) * (-t * 42.0_f32).exp() * 0.55_f32;
                let y = ((sub * 1.9_f32 + punch) * 1.4_f32).tanh() * 0.82_f32;
                (y, y)
            }
            // 2: GLITCH HIT (биткраш-удар с резкими шагами частоты)
            2 => {
                let step = ((t * 22.0_f32) as u32) % 4;
                let f = match step {
                    0 => 220.0_f32,
                    1 => 880.0_f32,
                    2 => 140.0_f32,
                    _ => 1320.0_f32,
                };
                ph_a = (ph_a + TAU * f / sr).rem_euclid(TAU);
                let raw = ph_a.sin().signum() * 0.55_f32 + next_noise(&mut rng) * 0.35_f32;
                let quant = (raw * 5.0_f32).round() / 5.0_f32;
                let env = (-t * 3.8_f32).exp();
                (quant * env * 0.68_f32, quant * env * 0.62_f32)
            }
            // 3: STATIC BURST (полосовой радио-шум с биением)
            3 => {
                let n = next_noise(&mut rng);
                lp_state += (n - lp_state) * 0.35_f32;
                let bp = (n - lp_state) * 1.5_f32;
                let chop = 0.65_f32 + 0.35_f32 * (TAU * 18.0_f32 * t).sin();
                let env = (1.0_f32 - u * 0.7_f32) * chop;
                let y = (bp * 1.6_f32).tanh() * env * 0.52_f32;
                (y, -y * 0.9_f32)
            }
            // 4: BASS DROP (мощный кинематографический спад 120 Гц -> 28 Гц)
            4 => {
                let f = 28.0_f32 + 95.0_f32 * (1.0_f32 - u).powf(2.4_f32);
                ph_a = (ph_a + TAU * f / sr).rem_euclid(TAU);
                let env = (1.0_f32 - u.powf(1.8_f32)).max(0.0_f32);
                let body = ph_a.sin() + 0.35_f32 * (ph_a * 2.0_f32).sin();
                let y = (body * 1.5_f32).tanh() * env * 0.78_f32;
                (y, y)
            }
            // 5: CRICKETS (ритмичный стрекот сверчков)
            5 => {
                let cycle = (t * 2.6_f32).fract();
                let chirp = if cycle < 0.35_f32 {
                    ((TAU * 36.0_f32 * cycle).sin().max(0.0_f32)).powf(2.0_f32)
                } else {
                    0.0_f32
                };
                let tone = (TAU * 4350.0_f32 * t).sin() + 0.5_f32 * (TAU * 4420.0_f32 * t).sin();
                let y = tone * chirp * 0.42_f32;
                (y, y * 0.92_f32)
            }
            // 6: ALERT BEEP (индустриальный двойной сигнал тревоги)
            6 => {
                let gate = if (t < 0.22_f32) || (t > 0.32_f32 && t < 0.54_f32) || (t > 0.64_f32 && t < 0.96_f32) {
                    1.0_f32
                } else {
                    0.0_f32
                };
                let tone = (TAU * 980.0_f32 * t).sin() + 0.3_f32 * (TAU * 1960.0_f32 * t).sin();
                let y = (tone * 1.3_f32).tanh() * gate * 0.56_f32;
                (y, y)
            }
            // 7: METAL CLANG (негармонический металлический удар)
            7 => {
                let ratios = [1.0_f32, 1.47_f32, 2.09_f32, 2.86_f32, 3.91_f32, 5.13_f32];
                let mut sum = 0.0_f32;
                for (k, &r_mult) in ratios.iter().enumerate() {
                    let decay = (-t * (2.6_f32 + (k as f32) * 1.1_f32)).exp();
                    sum += (TAU * 310.0_f32 * r_mult * t).sin() * decay * 0.25_f32;
                }
                let hit = next_noise(&mut rng) * (-t * 60.0_f32).exp() * 0.45_f32;
                let y = ((sum + hit) * 1.4_f32).tanh() * 0.72_f32;
                (y, y * 0.95_f32)
            }
            _ => (0.0_f32, 0.0_f32),
        };

        frames.push([(l * edge).clamp(-0.98_f32, 0.98_f32), (r * edge).clamp(-0.98_f32, 0.98_f32)]);
    }

    Some(SoundpadSample {
        frames,
        sample_rate: SYNTH_SR,
        duration_sec,
    })
}

#[derive(Debug, Clone, Copy, Default)]
struct VoiceState {
    playing: bool,
    pos: f64,
}

pub struct SoundpadEngine {
    slots: [Option<Arc<SoundpadSample>>; PAD_COUNT],
    voices: [VoiceState; PAD_COUNT],
    rms_sq: f32,
}

impl Default for SoundpadEngine {
    fn default() -> Self {
        let slots = std::array::from_fn(|i| synth_builtin_pad(i).map(Arc::new));
        Self {
            slots,
            voices: [VoiceState::default(); PAD_COUNT],
            rms_sq: 0.0_f32,
        }
    }
}

impl SoundpadEngine {
    pub fn load_sample(&mut self, idx: usize, sample: Arc<SoundpadSample>) {
        if idx < PAD_COUNT {
            self.slots[idx] = Some(sample);
            self.voices[idx] = VoiceState::default();
        }
    }

    pub fn clear_slot(&mut self, idx: usize) {
        if idx < PAD_COUNT {
            self.slots[idx] = None;
            self.voices[idx] = VoiceState::default();
        }
    }

    pub fn trigger(&mut self, idx: usize, cut_self: bool) {
        if idx >= PAD_COUNT || self.slots[idx].is_none() {
            return;
        }
        if self.voices[idx].playing {
            self.voices[idx].playing = false;
            self.voices[idx].pos = 0.0_f64;
            return;
        }
        if cut_self {
            self.stop_all();
        }
        self.voices[idx].playing = true;
        self.voices[idx].pos = 0.0_f64;
    }

    pub fn stop_all(&mut self) {
        for v in &mut self.voices {
            v.playing = false;
            v.pos = 0.0_f64;
        }
    }

    pub fn any_playing(&self) -> bool {
        self.voices.iter().any(|v| v.playing)
    }

    #[inline]
    pub fn next_stereo(&mut self, engine_sr: u32, cfg: &SoundpadAudioParams) -> [f32; 2] {
        let out_sr = engine_sr.max(8_000) as f64;
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for i in 0..PAD_COUNT {
            if !self.voices[i].playing {
                continue;
            }
            let Some(sample) = self.slots[i].as_ref() else {
                self.voices[i].playing = false;
                continue;
            };
            let len = sample.frames.len();
            if len == 0 {
                self.voices[i].playing = false;
                continue;
            }

            let pos = self.voices[i].pos;
            let idx0 = (pos as usize).min(len - 1);
            let idx1 = (idx0 + 1).min(len - 1);
            let frac = (pos - (idx0 as f64)) as f32;

            let f0 = sample.frames[idx0];
            let f1 = sample.frames[idx1];
            let sl = f0[0] + (f1[0] - f0[0]) * frac;
            let sr = f0[1] + (f1[1] - f0[1]) * frac;

            let vol = cfg.pad_volumes[i].clamp(0.0_f32, 1.5_f32);
            sum_l += sl * vol;
            sum_r += sr * vol;

            let pitch_ratio = 2.0_f64.powf((cfg.pad_pitch_st[i].clamp(-12.0_f32, 12.0_f32) as f64) / 12.0_f64);
            let step = ((sample.sample_rate.max(8_000) as f64) / out_sr) * pitch_ratio;
            let next_pos = pos + step;

            if next_pos >= (len as f64) {
                if cfg.pad_loop[i] {
                    self.voices[i].pos = next_pos % (len as f64);
                } else {
                    self.voices[i].playing = false;
                    self.voices[i].pos = 0.0_f64;
                }
            } else {
                self.voices[i].pos = next_pos;
            }
        }

        let master = cfg.master_volume.clamp(0.0_f32, 1.5_f32);
        let bus_gain = 10.0_f32.powf(cfg.bus_gain_db.clamp(-24.0_f32, 24.0_f32) / 20.0_f32);
        let mut l = sum_l * master * bus_gain;
        let mut r = sum_r * master * bus_gain;

        if cfg.bus_comp {
            l = (l * 1.15_f32).tanh() * 0.92_f32;
            r = (r * 1.15_f32).tanh() * 0.92_f32;
        } else {
            l = l.clamp(-0.98_f32, 0.98_f32);
            r = r.clamp(-0.98_f32, 0.98_f32);
        }

        let pan = cfg.bus_pan.clamp(-1.0_f32, 1.0_f32);
        if pan > 0.0_f32 {
            l *= 1.0_f32 - pan;
        } else if pan < 0.0_f32 {
            r *= 1.0_f32 + pan;
        }

        // Обновляем реальный RMS-уровень шины CH 02 (до Mute, чтобы видеть активность на мьюте)
        let energy = 0.5_f32 * (l * l + r * r);
        let alpha = if energy > self.rms_sq { 0.008_f32 } else { 0.0005_f32 };
        self.rms_sq += (energy - self.rms_sq) * alpha;

        if cfg.bus_muted {
            [0.0_f32, 0.0_f32]
        } else {
            [l, r]
        }
    }

    pub fn telemetry(&self) -> SoundpadTelemetry {
        let mut playing = [false; PAD_COUNT];
        let mut progress_sec = [0.0_f32; PAD_COUNT];

        for i in 0..PAD_COUNT {
            playing[i] = self.voices[i].playing;
            if let Some(s) = self.slots[i].as_ref() {
                progress_sec[i] =
                    ((self.voices[i].pos as f32) / (s.sample_rate.max(1) as f32))
                        .clamp(0.0_f32, s.duration_sec);
            }
        }

        let rms = self.rms_sq.max(1e-12_f32).sqrt();
        let db = (20.0_f32 * rms.log10()).clamp(-60.0_f32, 0.0_f32);
        let bus_level = ((db + 60.0_f32) / 60.0_f32).clamp(0.0_f32, 1.0_f32);

        SoundpadTelemetry {
            playing,
            progress_sec,
            bus_level: if bus_level < 0.02_f32 { 0.0_f32 } else { bus_level },
        }
    }
}