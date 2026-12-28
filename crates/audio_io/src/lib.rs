pub mod soundpad;

use std::f32::consts::TAU;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use monolith_dsp::denoise::AiDenoiser;
use monolith_dsp::processor::{
    MicDspProcessor, MicDspSettings, OutputDspProcessor, OutputDspSettings,
};
use monolith_dsp::voice_fx::{VoiceFxProcessor, VoiceFxSettings};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::soundpad::{SoundpadAudioParams, SoundpadEngine, SoundpadSample, SoundpadTelemetry};

pub const MAX_AUX_CHANNELS: usize = 6;

const FFT_SIZE: usize = 2048;
const MAX_LOOPER_SECONDS: f32 = 10.0_f32;
const BAND_CENTERS_HZ: [f32; 10] = [
    32.0_f32, 64.0_f32, 125.0_f32, 250.0_f32, 500.0_f32, 1000.0_f32, 2000.0_f32, 4000.0_f32,
    8000.0_f32, 16000.0_f32,
];

#[derive(Debug, Clone, Copy)]
pub struct AudioStreamConfig {
    pub sample_rate: u32,
    pub buffer_frames: u32,
    pub channels: u16,
}

impl Default for AudioStreamConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            buffer_frames: 256,
            channels: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LooperMode {
    Idle,
    Recording,
    Playing,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AuxChannelConfig {
    pub id: u32,
    pub device_idx: usize,
    pub gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub eq_enabled: bool,
    pub gate_enabled: bool,
    pub comp_enabled: bool,
    pub voice_fx_enabled: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct LiveAudioParams {
    pub ai_denoise: bool,
    pub mic_dsp: MicDspSettings,
    pub voice_fx: VoiceFxSettings,
    pub soundpad: SoundpadAudioParams,
    pub output_dsp: OutputDspSettings,
    pub monitor_enabled: bool,
    pub aux_count: usize,
    pub aux: [AuxChannelConfig; MAX_AUX_CHANNELS],
}

impl Default for LiveAudioParams {
    fn default() -> Self {
        Self {
            ai_denoise: true,
            mic_dsp: MicDspSettings::default(),
            voice_fx: VoiceFxSettings::default(),
            soundpad: SoundpadAudioParams::default(),
            output_dsp: OutputDspSettings::default(),
            monitor_enabled: false,
            aux_count: 0,
            aux: [AuxChannelConfig::default(); MAX_AUX_CHANNELS],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DeviceInventory {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub virtual_outputs: Vec<String>,
    pub default_input_idx: Option<usize>,
    pub default_output_idx: Option<usize>,
    pub vb_cable_installed: bool,
}

#[derive(Debug, Clone)]
pub struct AudioTelemetry {
    pub live_active: bool,
    pub vb_out_active: bool,
    pub monitor_out_active: bool,
    pub active_input_idx: Option<usize>,
    pub active_input_name: String,
    pub active_vb_name: String,
    pub active_monitor_name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub input_db: f32,
    pub peak_db: f32,
    pub gate_open: bool,
    pub hard_clipping: bool,
    pub denoise_reduction_db: f32,
    pub vad_prob: f32,
    pub spectrum: [f32; 10],
    pub output_spectrum: [f32; 10],
    pub instant_sample: f32,
    pub looper_mode: LooperMode,
    pub looper_elapsed_sec: f32,
    pub looper_duration_sec: f32,
    pub looper_has_audio: bool,
    pub soundpad: SoundpadTelemetry,
    pub aux_count: usize,
    pub aux_levels: [(u32, f32); MAX_AUX_CHANNELS],
    pub inventory_rev: u64,
    pub last_error: Option<String>,
}

impl Default for AudioTelemetry {
    fn default() -> Self {
        Self {
            live_active: false,
            vb_out_active: false,
            monitor_out_active: false,
            active_input_idx: None,
            active_input_name: String::from("NONE"),
            active_vb_name: String::from("NONE"),
            active_monitor_name: String::from("NONE"),
            sample_rate: 48_000,
            channels: 1,
            input_db: -60.0_f32,
            peak_db: -60.0_f32,
            gate_open: false,
            hard_clipping: false,
            denoise_reduction_db: 0.0_f32,
            vad_prob: 0.0_f32,
            spectrum: [0.0_f32; 10],
            output_spectrum: [0.0_f32; 10],
            instant_sample: 0.0_f32,
            looper_mode: LooperMode::Idle,
            looper_elapsed_sec: 0.0_f32,
            looper_duration_sec: 0.0_f32,
            looper_has_audio: false,
            soundpad: SoundpadTelemetry::default(),
            aux_count: 0,
            aux_levels: [(0, 0.0_f32); MAX_AUX_CHANNELS],
            inventory_rev: 0,
            last_error: None,
        }
    }
}

enum AudioCommand {
    SelectInput(usize),
    SelectOutput(usize),
    SelectVirtualOutput(usize),
    RefreshDevices,
    LooperToggleRecord,
    LooperTogglePlay,
    LooperStop,
    SoundpadTrigger(usize),
    SoundpadStopAll,
    SoundpadLoad(usize, Arc<SoundpadSample>),
    SoundpadClear(usize),
}

pub struct AudioEngineHandle {
    tx: Sender<AudioCommand>,
    params: Arc<Mutex<LiveAudioParams>>,
    telemetry: Arc<Mutex<AudioTelemetry>>,
    inventory: Arc<Mutex<DeviceInventory>>,
}

impl AudioEngineHandle {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let params = Arc::new(Mutex::new(LiveAudioParams::default()));
        let telemetry = Arc::new(Mutex::new(AudioTelemetry::default()));
        let inventory = Arc::new(Mutex::new(DeviceInventory::default()));

        let params_bg = Arc::clone(&params);
        let tel_bg = Arc::clone(&telemetry);
        let inv_bg = Arc::clone(&inventory);

        thread::Builder::new()
            .name(String::from("monolith-wasapi-io"))
            .spawn(move || {
                run_audio_supervisor(rx, params_bg, tel_bg, inv_bg);
            })
            .expect("failed to spawn audio supervisor thread");

        Self {
            tx,
            params,
            telemetry,
            inventory,
        }
    }

    pub fn set_params(&self, p: LiveAudioParams) {
        if let Ok(mut g) = self.params.lock() {
            *g = p;
        }
    }

    pub fn select_input(&self, idx: usize) {
        let _ = self.tx.send(AudioCommand::SelectInput(idx));
    }

    pub fn select_output(&self, idx: usize) {
        let _ = self.tx.send(AudioCommand::SelectOutput(idx));
    }

    pub fn select_virtual_output(&self, idx: usize) {
        let _ = self.tx.send(AudioCommand::SelectVirtualOutput(idx));
    }

    pub fn refresh_devices(&self) {
        let _ = self.tx.send(AudioCommand::RefreshDevices);
    }

    pub fn looper_record_toggle(&self) {
        let _ = self.tx.send(AudioCommand::LooperToggleRecord);
    }

    pub fn looper_play_toggle(&self) {
        let _ = self.tx.send(AudioCommand::LooperTogglePlay);
    }

    pub fn looper_stop(&self) {
        let _ = self.tx.send(AudioCommand::LooperStop);
    }

    pub fn soundpad_trigger(&self, idx: usize) {
        let _ = self.tx.send(AudioCommand::SoundpadTrigger(idx));
    }

    pub fn soundpad_stop_all(&self) {
        let _ = self.tx.send(AudioCommand::SoundpadStopAll);
    }

    pub fn soundpad_load(&self, idx: usize, sample: Arc<SoundpadSample>) {
        let _ = self.tx.send(AudioCommand::SoundpadLoad(idx, sample));
    }

    pub fn soundpad_clear(&self, idx: usize) {
        let _ = self.tx.send(AudioCommand::SoundpadClear(idx));
    }

    pub fn telemetry(&self) -> AudioTelemetry {
        self.telemetry
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn inventory(&self) -> DeviceInventory {
        self.inventory
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

struct StreamResampler {
    phase: f64,
    prev_l: f32,
    prev_r: f32,
}

impl Default for StreamResampler {
    fn default() -> Self {
        Self {
            phase: 0.0_f64,
            prev_l: 0.0_f32,
            prev_r: 0.0_f32,
        }
    }
}

impl StreamResampler {
    fn reset(&mut self) {
        self.phase = 0.0_f64;
        self.prev_l = 0.0_f32;
        self.prev_r = 0.0_f32;
    }

    fn push_stereo(
        &mut self,
        l: f32,
        r: f32,
        in_sr: u32,
        out_sr: u32,
        prod: &mut HeapProd<[f32; 2]>,
    ) {
        let ratio = (in_sr.max(8_000) as f64) / (out_sr.max(8_000) as f64);
        let max_occ = ((out_sr.max(8_000) as usize) * 45) / 1000;

        while self.phase < 1.0_f64 {
            let t = self.phase as f32;
            let ol = self.prev_l + (l - self.prev_l) * t;
            let or = self.prev_r + (r - self.prev_r) * t;
            if prod.occupied_len() < max_occ {
                let _ = prod.try_push([ol, or]);
            }
            self.phase += ratio;
        }
        self.phase -= 1.0_f64;
        self.prev_l = l;
        self.prev_r = r;
    }
}

struct OutputSlot {
    _stream: Stream,
    prod: HeapProd<[f32; 2]>,
    sample_rate: u32,
    resampler: StreamResampler,
    name: String,
}

struct AuxRuntimeSlot {
    id: u32,
    device_idx: usize,
    _stream: Option<Stream>,
    cons: Option<HeapCons<f32>>,
    in_sr: u32,
    phase: f64,
    prev_s: f32,
    curr_s: f32,
    dsp: MicDspProcessor,
    vfx: VoiceFxProcessor,
    rms_sq: f32,
}

impl AuxRuntimeSlot {
    fn open(id: u32, device_idx: usize, devices: &[Device], engine_sr: u32) -> Self {
        let mut slot = Self {
            id,
            device_idx,
            _stream: None,
            cons: None,
            in_sr: engine_sr,
            phase: 0.0_f64,
            prev_s: 0.0_f32,
            curr_s: 0.0_f32,
            dsp: MicDspProcessor::new(engine_sr),
            vfx: VoiceFxProcessor::new(engine_sr),
            rms_sq: 0.0_f32,
        };
        if let Some(dev) = devices.get(device_idx) {
            let rb = HeapRb::<f32>::new(16_384);
            let (prod, cons) = rb.split();
            if let Ok((stream, sr, _ch)) = open_input_stream(dev, prod) {
                slot._stream = Some(stream);
                slot.cons = Some(cons);
                slot.in_sr = sr.max(8_000);
            }
        }
        slot
    }

    fn set_engine_sr(&mut self, engine_sr: u32) {
        self.dsp.set_sample_rate(engine_sr);
        self.vfx.set_sample_rate(engine_sr);
    }

    #[inline]
    fn pop_resampled(&mut self, engine_sr: u32) -> f32 {
        let Some(cons) = self.cons.as_mut() else {
            return 0.0_f32;
        };
        if self.in_sr == engine_sr {
            return cons.try_pop().unwrap_or(0.0_f32);
        }
        let ratio = (self.in_sr as f64) / (engine_sr.max(8_000) as f64);
        while self.phase >= 1.0_f64 {
            self.prev_s = self.curr_s;
            self.curr_s = cons.try_pop().unwrap_or(self.prev_s * 0.98_f32);
            self.phase -= 1.0_f64;
        }
        let t = self.phase as f32;
        let out = self.prev_s + (self.curr_s - self.prev_s) * t;
        self.phase += ratio;
        out
    }

    fn drain_excess(&mut self) {
        if let Some(cons) = self.cons.as_mut() {
            let max_backlog = ((self.in_sr as usize) * 50) / 1000;
            while cons.occupied_len() > max_backlog {
                let _ = cons.try_pop();
            }
        }
    }

    fn vu_level(&self) -> f32 {
        let rms = self.rms_sq.max(1e-12_f32).sqrt();
        let db = (20.0_f32 * rms.log10()).clamp(-60.0_f32, 0.0_f32);
        let norm = ((db + 60.0_f32) / 60.0_f32).clamp(0.0_f32, 1.0_f32);
        if norm < 0.02_f32 {
            0.0_f32
        } else {
            norm
        }
    }
}

fn scan_wasapi_devices() -> (DeviceInventory, Vec<Device>, Vec<Device>, Vec<Device>) {
    let host = cpal::default_host();
    let default_in_name = host.default_input_device().and_then(|d| d.name().ok());
    let default_out_name = host.default_output_device().and_then(|d| d.name().ok());

    let mut input_devices = Vec::new();
    let mut input_names = Vec::new();
    let mut default_input_idx = None;

    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                if default_input_idx.is_none() && default_in_name.as_deref() == Some(name.as_str())
                {
                    default_input_idx = Some(input_names.len());
                }
                input_names.push(name);
                input_devices.push(dev);
            }
        }
    }
    if default_input_idx.is_none() && !input_names.is_empty() {
        default_input_idx = Some(0);
    }

    let mut output_devices = Vec::new();
    let mut output_names = Vec::new();
    let mut virtual_devices = Vec::new();
    let mut virtual_outputs = Vec::new();
    let mut default_output_idx = None;

    if let Ok(devs) = host.output_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                if default_output_idx.is_none()
                    && default_out_name.as_deref() == Some(name.as_str())
                {
                    default_output_idx = Some(output_names.len());
                }
                let lower = name.to_lowercase();
                if lower.contains("cable input")
                    || lower.contains("vb-audio")
                    || lower.contains("virtual cable")
                {
                    if let Ok(vdev) = find_output_by_name(&host, &name) {
                        virtual_outputs.push(name.clone());
                        virtual_devices.push(vdev);
                    }
                }
                output_names.push(name);
                output_devices.push(dev);
            }
        }
    }
    if default_output_idx.is_none() && !output_names.is_empty() {
        default_output_idx = Some(0);
    }

    let vb_cable_installed = !virtual_outputs.is_empty();
    let inv = DeviceInventory {
        inputs: input_names,
        outputs: output_names,
        virtual_outputs,
        default_input_idx,
        default_output_idx,
        vb_cable_installed,
    };

    (inv, input_devices, output_devices, virtual_devices)
}

fn find_output_by_name(host: &cpal::Host, target: &str) -> Result<Device, ()> {
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if d.name().ok().as_deref() == Some(target) {
                return Ok(d);
            }
        }
    }
    Err(())
}

fn open_input_stream(
    device: &Device,
    mut prod: HeapProd<f32>,
) -> Result<(Stream, u32, u16), String> {
    let supported = device
        .default_input_config()
        .map_err(|e| format!("default_input_config: {e}"))?;
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels().max(1);
    let fmt = supported.sample_format();
    let cfg: StreamConfig = supported.into();
    let ch_usize = channels as usize;

    let err_fn = |err| {
        eprintln!("WASAPI input stream error: {err}");
    };

    let stream = match fmt {
        SampleFormat::F32 => device.build_input_stream(
            &cfg,
            move |data: &[f32], _| {
                for frame in data.chunks(ch_usize) {
                    let sum: f32 = frame.iter().copied().sum();
                    let _ = prod.try_push(sum / (frame.len() as f32));
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            &cfg,
            move |data: &[i16], _| {
                for frame in data.chunks(ch_usize) {
                    let sum: f32 = frame.iter().map(|&s| (s as f32) / 32768.0_f32).sum();
                    let _ = prod.try_push(sum / (frame.len() as f32));
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            &cfg,
            move |data: &[u16], _| {
                for frame in data.chunks(ch_usize) {
                    let sum: f32 = frame
                        .iter()
                        .map(|&s| ((s as f32) - 32768.0_f32) / 32768.0_f32)
                        .sum();
                    let _ = prod.try_push(sum / (frame.len() as f32));
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            &cfg,
            move |data: &[i32], _| {
                for frame in data.chunks(ch_usize) {
                    let sum: f32 = frame
                        .iter()
                        .map(|&s| (s as f32) / 2_147_483_648.0_f32)
                        .sum();
                    let _ = prod.try_push(sum / (frame.len() as f32));
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Unsupported WASAPI input format: {other:?}")),
    }
    .map_err(|e| format!("build_input_stream: {e}"))?;

    stream.play().map_err(|e| format!("input stream.play: {e}"))?;
    Ok((stream, sample_rate, channels))
}

fn open_output_slot(device: &Device, name: String) -> Result<OutputSlot, String> {
    let supported = device
        .default_output_config()
        .map_err(|e| format!("default_output_config: {e}"))?;
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels().max(1);
    let fmt = supported.sample_format();
    let cfg: StreamConfig = supported.into();
    let ch_usize = channels as usize;

    let rb = HeapRb::<[f32; 2]>::new(8_192);
    let (prod, mut cons) = rb.split();

    let err_fn = |err| {
        eprintln!("WASAPI output stream error: {err}");
    };

    let stream = match fmt {
        SampleFormat::F32 => device.build_output_stream(
            &cfg,
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(ch_usize) {
                    let [l, r] = cons.try_pop().unwrap_or([0.0_f32, 0.0_f32]);
                    if ch_usize == 1 {
                        frame[0] = ((l + r) * 0.5_f32).clamp(-1.0_f32, 1.0_f32);
                    } else {
                        frame[0] = l.clamp(-1.0_f32, 1.0_f32);
                        frame[1] = r.clamp(-1.0_f32, 1.0_f32);
                        for extra in &mut frame[2..] {
                            *extra = 0.0_f32;
                        }
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &cfg,
            move |data: &mut [i16], _| {
                for frame in data.chunks_mut(ch_usize) {
                    let [l, r] = cons.try_pop().unwrap_or([0.0_f32, 0.0_f32]);
                    if ch_usize == 1 {
                        let m = ((l + r) * 0.5_f32).clamp(-1.0_f32, 1.0_f32);
                        frame[0] = (m * 32767.0_f32) as i16;
                    } else {
                        frame[0] = (l.clamp(-1.0_f32, 1.0_f32) * 32767.0_f32) as i16;
                        frame[1] = (r.clamp(-1.0_f32, 1.0_f32) * 32767.0_f32) as i16;
                        for extra in &mut frame[2..] {
                            *extra = 0;
                        }
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &cfg,
            move |data: &mut [u16], _| {
                for frame in data.chunks_mut(ch_usize) {
                    let [l, r] = cons.try_pop().unwrap_or([0.0_f32, 0.0_f32]);
                    if ch_usize == 1 {
                        let m = ((l + r) * 0.5_f32).clamp(-1.0_f32, 1.0_f32);
                        frame[0] = ((m * 0.5_f32 + 0.5_f32) * 65535.0_f32) as u16;
                    } else {
                        frame[0] = ((l.clamp(-1.0_f32, 1.0_f32) * 0.5_f32 + 0.5_f32) * 65535.0_f32) as u16;
                        frame[1] = ((r.clamp(-1.0_f32, 1.0_f32) * 0.5_f32 + 0.5_f32) * 65535.0_f32) as u16;
                        for extra in &mut frame[2..] {
                            *extra = 32768;
                        }
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_output_stream(
            &cfg,
            move |data: &mut [i32], _| {
                for frame in data.chunks_mut(ch_usize) {
                    let [l, r] = cons.try_pop().unwrap_or([0.0_f32, 0.0_f32]);
                    if ch_usize == 1 {
                        let m = ((l + r) * 0.5_f32).clamp(-1.0_f32, 1.0_f32);
                        frame[0] = (m * 2_147_483_647.0_f32) as i32;
                    } else {
                        frame[0] = (l.clamp(-1.0_f32, 1.0_f32) * 2_147_483_647.0_f32) as i32;
                        frame[1] = (r.clamp(-1.0_f32, 1.0_f32) * 2_147_483_647.0_f32) as i32;
                        for extra in &mut frame[2..] {
                            *extra = 0;
                        }
                    }
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Unsupported WASAPI output format: {other:?}")),
    }
    .map_err(|e| format!("build_output_stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("output stream.play: {e}"))?;

    Ok(OutputSlot {
        _stream: stream,
        prod,
        sample_rate,
        resampler: StreamResampler::default(),
        name,
    })
}

fn apply_loop_edge_fades(buf: &mut [f32]) {
    let fade = 256usize.min(buf.len() / 4);
    if fade == 0 {
        return;
    }
    let len = buf.len();
    for i in 0..fade {
        let g = (i as f32) / (fade as f32);
        buf[i] *= g;
        buf[len - 1 - i] *= g;
    }
}

fn update_10band_fft(
    ring: &[f32; FFT_SIZE],
    ring_pos: usize,
    hann: &[f32; FFT_SIZE],
    fft: &dyn Fft<f32>,
    fft_buf: &mut [Complex<f32>],
    sr: u32,
    smooth_spec: &mut [f32; 10],
) {
    for i in 0..FFT_SIZE {
        let s = ring[(ring_pos + i) % FFT_SIZE];
        fft_buf[i] = Complex::new(s * hann[i], 0.0_f32);
    }
    fft.process(fft_buf);

    let sr_f = sr.max(8_000) as f32;
    let norm_div = (FFT_SIZE as f32) * 0.25_f32;
    let max_bin = FFT_SIZE / 2 - 1;

    for (b, &fc) in BAND_CENTERS_HZ.iter().enumerate() {
        let lo_hz = fc * 0.7071_f32;
        let hi_hz = fc * 1.4142_f32;
        let bin_lo = ((lo_hz * (FFT_SIZE as f32)) / sr_f)
            .floor()
            .clamp(1.0_f32, max_bin as f32) as usize;
        let bin_hi = ((hi_hz * (FFT_SIZE as f32)) / sr_f)
            .ceil()
            .clamp(bin_lo as f32, max_bin as f32) as usize;

        let mut peak_mag = 0.0_f32;
        for c in &fft_buf[bin_lo..=bin_hi] {
            let m = c.norm() / norm_div;
            if m > peak_mag {
                peak_mag = m;
            }
        }
        let band_db = 20.0_f32 * peak_mag.max(1e-6_f32).log10();
        let target = ((band_db + 64.0_f32) / 52.0_f32).clamp(0.0_f32, 1.25_f32);
        let kb = if target > smooth_spec[b] {
            0.55_f32
        } else {
            0.22_f32
        };
        smooth_spec[b] += (target - smooth_spec[b]) * kb;
    }
}

fn run_audio_supervisor(
    rx: mpsc::Receiver<AudioCommand>,
    params_shared: Arc<Mutex<LiveAudioParams>>,
    telemetry: Arc<Mutex<AudioTelemetry>>,
    inventory_shared: Arc<Mutex<DeviceInventory>>,
) {
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let mut fft_buf = vec![Complex::new(0.0_f32, 0.0_f32); FFT_SIZE];
    let mut mic_fft_ring = [0.0_f32; FFT_SIZE];
    let mut out_fft_ring = [0.0_f32; FFT_SIZE];
    let mut ring_pos = 0usize;

    let mut hann = [0.0_f32; FFT_SIZE];
    for (i, w) in hann.iter_mut().enumerate() {
        *w = 0.5_f32 * (1.0_f32 - (TAU * (i as f32) / ((FFT_SIZE - 1) as f32)).cos());
    }

    let (mut inv, mut input_devices, mut output_devices, mut virtual_devices) = scan_wasapi_devices();
    let mut rev: u64 = 1;
    if let Ok(mut g) = inventory_shared.lock() {
        *g = inv.clone();
    }

    let mut active_stream: Option<Stream> = None;
    let mut consumer: Option<HeapCons<f32>> = None;
    let mut active_sr: u32 = 48_000;
    let mut active_ch: u16 = 1;
    let mut active_idx: Option<usize> = None;
    let mut active_name = String::from("NONE");
    let mut last_error: Option<String> = None;

    let mut vb_out: Option<OutputSlot> = None;
    let mut mon_out: Option<OutputSlot> = None;

    if let Some(def_idx) = inv.default_input_idx {
        if let Some(dev) = input_devices.get(def_idx) {
            let rb = HeapRb::<f32>::new(16_384);
            let (prod, cons) = rb.split();
            match open_input_stream(dev, prod) {
                Ok((stream, sr, ch)) => {
                    active_stream = Some(stream);
                    consumer = Some(cons);
                    active_sr = sr;
                    active_ch = ch;
                    active_idx = Some(def_idx);
                    active_name = inv.inputs[def_idx].clone();
                }
                Err(e) => last_error = Some(e),
            }
        }
    }

    if let (Some(vdev), Some(vname)) = (virtual_devices.first(), inv.virtual_outputs.first()) {
        match open_output_slot(vdev, vname.clone()) {
            Ok(slot) => vb_out = Some(slot),
            Err(e) => last_error = Some(e),
        }
    }

    if let Some(def_out) = inv.default_output_idx {
        if let (Some(odev), Some(oname)) = (output_devices.get(def_out), inv.outputs.get(def_out)) {
            match open_output_slot(odev, oname.clone()) {
                Ok(slot) => mon_out = Some(slot),
                Err(e) => last_error = Some(e),
            }
        }
    }

    let mut denoiser = AiDenoiser::new(active_sr);
    let mut mic_dsp = MicDspProcessor::new(active_sr);
    let mut voice_fx = VoiceFxProcessor::new(active_sr);
    let mut soundpad = SoundpadEngine::default();
    let mut out_dsp = OutputDspProcessor::new(active_sr);
    let mut aux_slots: Vec<AuxRuntimeSlot> = Vec::new();

    let mut looper_buf: Vec<f32> = Vec::new();
    let mut looper_mode = LooperMode::Idle;
    let mut looper_play_pos: usize = 0;

    let mut latest_det_db = -60.0_f32;
    let mut peak_db = -60.0_f32;
    let mut last_gate_open = false;
    let mut clip_hold_frames: u32 = 0;
    let mut smooth_spec = [0.0_f32; 10];
    let mut out_smooth_spec = [0.0_f32; 10];
    let mut last_sample = 0.0_f32;
    let mut raw_chunk: Vec<f32> = Vec::with_capacity(2048);
    let mut last_fft_at = Instant::now();
    let mut last_clock_at = Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(4)) {
            Ok(AudioCommand::SelectInput(req_idx)) => {
                active_stream = None;
                consumer = None;
                mic_fft_ring.fill(0.0_f32);
                out_fft_ring.fill(0.0_f32);
                ring_pos = 0;
                if let Some(slot) = vb_out.as_mut() {
                    slot.resampler.reset();
                }
                if let Some(slot) = mon_out.as_mut() {
                    slot.resampler.reset();
                }

                if let Some(dev) = input_devices.get(req_idx) {
                    let rb = HeapRb::<f32>::new(16_384);
                    let (prod, cons) = rb.split();
                    match open_input_stream(dev, prod) {
                        Ok((stream, sr, ch)) => {
                            active_stream = Some(stream);
                            consumer = Some(cons);
                            active_sr = sr;
                            active_ch = ch;
                            active_idx = Some(req_idx);
                            active_name = inv
                                .inputs
                                .get(req_idx)
                                .cloned()
                                .unwrap_or_else(|| String::from("MIC"));
                            denoiser.set_sample_rate(active_sr);
                            mic_dsp.set_sample_rate(active_sr);
                            voice_fx.set_sample_rate(active_sr);
                            out_dsp.set_sample_rate(active_sr);
                            for slot in &mut aux_slots {
                                slot.set_engine_sr(active_sr);
                            }
                            last_error = None;
                        }
                        Err(e) => {
                            active_idx = None;
                            last_error = Some(e);
                        }
                    }
                }
            }
            Ok(AudioCommand::SelectOutput(req_idx)) => {
                mon_out = None;
                if let (Some(dev), Some(name)) =
                    (output_devices.get(req_idx), inv.outputs.get(req_idx))
                {
                    match open_output_slot(dev, name.clone()) {
                        Ok(slot) => {
                            mon_out = Some(slot);
                            last_error = None;
                        }
                        Err(e) => last_error = Some(e),
                    }
                }
            }
            Ok(AudioCommand::SelectVirtualOutput(req_idx)) => {
                vb_out = None;
                if let (Some(dev), Some(name)) = (
                    virtual_devices.get(req_idx),
                    inv.virtual_outputs.get(req_idx),
                ) {
                    match open_output_slot(dev, name.clone()) {
                        Ok(slot) => {
                            vb_out = Some(slot);
                            last_error = None;
                        }
                        Err(e) => last_error = Some(e),
                    }
                }
            }
            Ok(AudioCommand::RefreshDevices) => {
                let prev_in = active_name.clone();
                let prev_mon = mon_out.as_ref().map(|s| s.name.clone());
                let prev_vb = vb_out.as_ref().map(|s| s.name.clone());

                active_stream = None;
                consumer = None;
                vb_out = None;
                mon_out = None;
                aux_slots.clear();

                let (new_inv, new_ins, new_outs, new_virts) = scan_wasapi_devices();
                inv = new_inv;
                input_devices = new_ins;
                output_devices = new_outs;
                virtual_devices = new_virts;
                rev += 1;
                if let Ok(mut g) = inventory_shared.lock() {
                    *g = inv.clone();
                }

                let in_idx = inv
                    .inputs
                    .iter()
                    .position(|n| *n == prev_in)
                    .or(inv.default_input_idx);
                if let Some(idx) = in_idx {
                    if let Some(dev) = input_devices.get(idx) {
                        let rb = HeapRb::<f32>::new(16_384);
                        let (prod, cons) = rb.split();
                        match open_input_stream(dev, prod) {
                            Ok((stream, sr, ch)) => {
                                active_stream = Some(stream);
                                consumer = Some(cons);
                                active_sr = sr;
                                active_ch = ch;
                                active_idx = Some(idx);
                                active_name = inv.inputs[idx].clone();
                                denoiser.set_sample_rate(active_sr);
                                mic_dsp.set_sample_rate(active_sr);
                                voice_fx.set_sample_rate(active_sr);
                                out_dsp.set_sample_rate(active_sr);
                                last_error = None;
                            }
                            Err(e) => last_error = Some(e),
                        }
                    }
                }

                let vb_idx = prev_vb
                    .as_deref()
                    .and_then(|pn| inv.virtual_outputs.iter().position(|n| n == pn))
                    .or(if inv.virtual_outputs.is_empty() {
                        None
                    } else {
                        Some(0)
                    });
                if let Some(idx) = vb_idx {
                    if let (Some(dev), Some(name)) =
                        (virtual_devices.get(idx), inv.virtual_outputs.get(idx))
                    {
                        if let Ok(slot) = open_output_slot(dev, name.clone()) {
                            vb_out = Some(slot);
                        }
                    }
                }

                let mon_idx = prev_mon
                    .as_deref()
                    .and_then(|pn| inv.outputs.iter().position(|n| n == pn))
                    .or(inv.default_output_idx);
                if let Some(idx) = mon_idx {
                    if let (Some(dev), Some(name)) =
                        (output_devices.get(idx), inv.outputs.get(idx))
                    {
                        if let Ok(slot) = open_output_slot(dev, name.clone()) {
                            mon_out = Some(slot);
                        }
                    }
                }
            }
            Ok(AudioCommand::LooperToggleRecord) => match looper_mode {
                LooperMode::Recording => {
                    if looper_buf.len() >= (active_sr as usize / 4).max(512) {
                        apply_loop_edge_fades(&mut looper_buf);
                        looper_play_pos = 0;
                        looper_mode = LooperMode::Playing;
                    } else {
                        looper_buf.clear();
                        looper_mode = LooperMode::Idle;
                    }
                }
                _ => {
                    looper_buf.clear();
                    looper_buf.reserve((active_sr as usize) * (MAX_LOOPER_SECONDS as usize));
                    looper_play_pos = 0;
                    looper_mode = LooperMode::Recording;
                }
            },
            Ok(AudioCommand::LooperTogglePlay) => match looper_mode {
                LooperMode::Playing => {
                    looper_mode = LooperMode::Idle;
                }
                LooperMode::Recording => {
                    if looper_buf.len() >= (active_sr as usize / 4).max(512) {
                        apply_loop_edge_fades(&mut looper_buf);
                        looper_play_pos = 0;
                        looper_mode = LooperMode::Playing;
                    } else {
                        looper_mode = LooperMode::Idle;
                    }
                }
                LooperMode::Idle => {
                    if !looper_buf.is_empty() {
                        looper_play_pos = 0;
                        looper_mode = LooperMode::Playing;
                    }
                }
            },
            Ok(AudioCommand::LooperStop) => {
                looper_mode = LooperMode::Idle;
                looper_play_pos = 0;
            }
            Ok(AudioCommand::SoundpadTrigger(idx)) => {
                let cut_self = params_shared
                    .lock()
                    .map(|g| g.soundpad.cut_self)
                    .unwrap_or(true);
                soundpad.trigger(idx, cut_self);
            }
            Ok(AudioCommand::SoundpadStopAll) => {
                soundpad.stop_all();
            }
            Ok(AudioCommand::SoundpadLoad(idx, sample)) => {
                soundpad.load_sample(idx, sample);
            }
            Ok(AudioCommand::SoundpadClear(idx)) => {
                soundpad.clear_slot(idx);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        let params = params_shared.lock().map(|g| *g).unwrap_or_default();
        let aux_active_slice = &params.aux[..params.aux_count.min(MAX_AUX_CHANNELS)];

        // Динамическая синхронизация реальных WASAPI AUX-потоков
        aux_slots.retain(|s| aux_active_slice.iter().any(|c| c.id == s.id));
        for cfg in aux_active_slice {
            if let Some(pos) = aux_slots.iter().position(|s| s.id == cfg.id) {
                if aux_slots[pos].device_idx != cfg.device_idx {
                    aux_slots[pos] =
                        AuxRuntimeSlot::open(cfg.id, cfg.device_idx, &input_devices, active_sr);
                }
            } else {
                aux_slots.push(AuxRuntimeSlot::open(
                    cfg.id,
                    cfg.device_idx,
                    &input_devices,
                    active_sr,
                ));
            }
        }

        // Подготовка независимых DSP/FX настроек на каждый AUX-канал
        let mut aux_dsp_cfgs = [MicDspSettings::default(); MAX_AUX_CHANNELS];
        let mut aux_vfx_cfgs = [VoiceFxSettings::default(); MAX_AUX_CHANNELS];
        let mut aux_pans = [0.0_f32; MAX_AUX_CHANNELS];

        for (slot_i, slot) in aux_slots.iter_mut().enumerate().take(MAX_AUX_CHANNELS) {
            if let Some(cfg) = aux_active_slice.iter().find(|c| c.id == slot.id) {
                let mut d = params.mic_dsp;
                d.muted = cfg.muted;
                d.ch_eq_enabled = cfg.eq_enabled;
                d.ch_gate_enabled = cfg.gate_enabled;
                d.ch_comp_enabled = cfg.comp_enabled;
                d.master_gain_db = cfg.gain_db;
                d.bass_boost_db = if cfg.eq_enabled {
                    params.mic_dsp.bass_boost_db
                } else {
                    0.0_f32
                };

                let mut v = params.voice_fx;
                v.enabled = cfg.voice_fx_enabled;

                slot.dsp.sync_filters(&d);
                slot.vfx.sync_params(&v);
                slot.drain_excess();

                aux_dsp_cfgs[slot_i] = d;
                aux_vfx_cfgs[slot_i] = v;
                aux_pans[slot_i] = cfg.pan;
            }
        }

        mic_dsp.sync_filters(&params.mic_dsp);
        voice_fx.sync_params(&params.voice_fx);
        out_dsp.sync_filters(&params.output_dsp);

        raw_chunk.clear();
        if let Some(cons) = consumer.as_mut() {
            while let Some(s) = cons.try_pop() {
                raw_chunk.push(s);
            }
        }

        let now_clk = Instant::now();
        if active_stream.is_none() && (soundpad.any_playing() || !aux_slots.is_empty()) {
            let dt_s = now_clk
                .duration_since(last_clock_at)
                .as_secs_f32()
                .min(0.025_f32);
            let n = ((dt_s * (active_sr as f32)).round() as usize).clamp(64, 1200);
            raw_chunk.resize(n, 0.0_f32);
        }
        last_clock_at = now_clk;

        let max_loop_samples = ((active_sr as f32) * MAX_LOOPER_SECONDS) as usize;
        let should_monitor_mic = params.monitor_enabled || looper_mode == LooperMode::Playing;
        let denoise_active = params.ai_denoise && !params.mic_dsp.bypass && !params.mic_dsp.muted;
        let fx_bypassed = params.mic_dsp.bypass || params.mic_dsp.muted;

        let mut chunk_clipped = false;
        let mut got_samples = false;

        for &mic_s in &raw_chunk {
            got_samples = true;
            let src_s = match looper_mode {
                LooperMode::Recording => {
                    looper_buf.push(mic_s);
                    if looper_buf.len() >= max_loop_samples {
                        apply_loop_edge_fades(&mut looper_buf);
                        looper_play_pos = 0;
                        looper_mode = LooperMode::Playing;
                    }
                    mic_s
                }
                LooperMode::Playing => {
                    if !looper_buf.is_empty() {
                        let s = looper_buf[looper_play_pos];
                        looper_play_pos = (looper_play_pos + 1) % looper_buf.len();
                        s
                    } else {
                        looper_mode = LooperMode::Idle;
                        mic_s
                    }
                }
                LooperMode::Idle => mic_s,
            };

            // 1. Основной канал CH 01 (RNNoise -> DSP -> Voice FX)
            let clean_s = denoiser.process_sample(src_s, denoise_active);
            let dsp_out = mic_dsp.process_sample(clean_s, &params.mic_dsp);
            latest_det_db = dsp_out.det_db;
            last_gate_open = dsp_out.gate_open;
            if dsp_out.clipping {
                chunk_clipped = true;
            }
            let mic_final = if fx_bypassed {
                dsp_out.output
            } else {
                voice_fx.process_sample(dsp_out.output, dsp_out.gate_open, &params.voice_fx)
            };
            last_sample = mic_final;

            // 2. Все динамические AUX-каналы (CH 03..CH 08) со своими DSP/FX и панорамой
            let mut aux_sum_l = 0.0_f32;
            let mut aux_sum_r = 0.0_f32;
            for (slot_i, slot) in aux_slots.iter_mut().enumerate().take(MAX_AUX_CHANNELS) {
                let raw_aux = slot.pop_resampled(active_sr);
                let d_cfg = &aux_dsp_cfgs[slot_i];
                let v_cfg = &aux_vfx_cfgs[slot_i];
                let aux_dsp_out = slot.dsp.process_sample(raw_aux, d_cfg);
                let aux_s = if d_cfg.bypass || d_cfg.muted {
                    aux_dsp_out.output
                } else {
                    slot.vfx
                        .process_sample(aux_dsp_out.output, aux_dsp_out.gate_open, v_cfg)
                };

                let sq = aux_s * aux_s;
                let k = if sq > slot.rms_sq { 0.008_f32 } else { 0.0006_f32 };
                slot.rms_sq += (sq - slot.rms_sq) * k;

                let pan = aux_pans[slot_i].clamp(-1.0_f32, 1.0_f32);
                let pl = if pan > 0.0_f32 { 1.0_f32 - pan } else { 1.0_f32 };
                let pr = if pan < 0.0_f32 { 1.0_f32 + pan } else { 1.0_f32 };
                aux_sum_l += aux_s * pl;
                aux_sum_r += aux_s * pr;
            }

            // 3. Шина Саундпада (CH 02 // SOUNDPAD BUS)
            let [sp_l, sp_r] = soundpad.next_stereo(active_sr, &params.soundpad);
            let (sp_vb_l, sp_vb_r) = if params.soundpad.route_to_mixer {
                (sp_l, sp_r)
            } else {
                (0.0_f32, 0.0_f32)
            };

            // 4. Виртуальный выход VB-Cable (CH 01 + AUX-входы + Саундпад)
            if let Some(slot) = vb_out.as_mut() {
                let vb_l = (mic_final + aux_sum_l + sp_vb_l).clamp(-0.98_f32, 0.98_f32);
                let vb_r = (mic_final + aux_sum_r + sp_vb_r).clamp(-0.98_f32, 0.98_f32);
                slot.resampler
                    .push_stereo(vb_l, vb_r, active_sr, slot.sample_rate, &mut slot.prod);
            }

            // 5. Выходная шина наушников (Вкладка 05 · OUTPUT EQ)
            let pre_out_l = if should_monitor_mic {
                mic_final + aux_sum_l + sp_l
            } else {
                sp_l
            };
            let pre_out_r = if should_monitor_mic {
                mic_final + aux_sum_r + sp_r
            } else {
                sp_r
            };

            let (ml, mr) = if params.mic_dsp.bypass {
                (
                    pre_out_l.clamp(-0.98_f32, 0.98_f32),
                    pre_out_r.clamp(-0.98_f32, 0.98_f32),
                )
            } else {
                out_dsp.process_stereo(pre_out_l, pre_out_r, &params.output_dsp)
            };

            if let Some(slot) = mon_out.as_mut() {
                slot.resampler
                    .push_stereo(ml, mr, active_sr, slot.sample_rate, &mut slot.prod);
            }

            mic_fft_ring[ring_pos] = if dsp_out.gate_open {
                mic_final
            } else {
                dsp_out.fft_tap
            };
            out_fft_ring[ring_pos] = (ml + mr) * 0.5_f32;
            ring_pos = (ring_pos + 1) % FFT_SIZE;
        }

        if chunk_clipped {
            clip_hold_frames = 12;
        } else if clip_hold_frames > 0 {
            clip_hold_frames -= 1;
        }

        if got_samples {
            if latest_det_db >= peak_db {
                peak_db = latest_det_db;
            } else {
                peak_db = (peak_db - 0.14_f32).max(latest_det_db);
            }
        } else {
            latest_det_db = (latest_det_db - 0.35_f32).max(-60.0_f32);
            peak_db = (peak_db - 0.15_f32).max(latest_det_db);
            last_sample *= 0.90_f32;
        }

        if last_fft_at.elapsed() >= Duration::from_millis(14) {
            last_fft_at = Instant::now();

            update_10band_fft(
                &mic_fft_ring,
                ring_pos,
                &hann,
                fft.as_ref(),
                &mut fft_buf,
                active_sr,
                &mut smooth_spec,
            );
            update_10band_fft(
                &out_fft_ring,
                ring_pos,
                &hann,
                fft.as_ref(),
                &mut fft_buf,
                active_sr,
                &mut out_smooth_spec,
            );

            let sr_sec = active_sr.max(1) as f32;
            let loop_dur = (looper_buf.len() as f32) / sr_sec;
            let loop_elapsed = match looper_mode {
                LooperMode::Idle => 0.0_f32,
                LooperMode::Recording => loop_dur,
                LooperMode::Playing => (looper_play_pos as f32) / sr_sec,
            };
            let sp_tel = soundpad.telemetry();

            let mut aux_levels = [(0u32, 0.0_f32); MAX_AUX_CHANNELS];
            let aux_n = aux_slots.len().min(MAX_AUX_CHANNELS);
            for (i, slot) in aux_slots.iter().enumerate().take(aux_n) {
                aux_levels[i] = (slot.id, slot.vu_level());
            }

            if let Ok(mut g) = telemetry.lock() {
                g.live_active = active_stream.is_some();
                g.vb_out_active = vb_out.is_some();
                g.monitor_out_active = mon_out.is_some();
                g.active_input_idx = active_idx;
                g.active_input_name = active_name.clone();
                g.active_vb_name = vb_out
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| String::from("NONE"));
                g.active_monitor_name = mon_out
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| String::from("NONE"));
                g.sample_rate = active_sr;
                g.channels = active_ch;
                g.input_db = latest_det_db;
                g.peak_db = peak_db;
                g.gate_open = last_gate_open;
                g.hard_clipping = clip_hold_frames > 0;
                g.denoise_reduction_db = denoiser.reduction_db;
                g.vad_prob = denoiser.vad_prob;
                g.spectrum = smooth_spec;
                g.output_spectrum = out_smooth_spec;
                g.instant_sample = last_sample;
                g.looper_mode = looper_mode;
                g.looper_elapsed_sec = loop_elapsed;
                g.looper_duration_sec = loop_dur;
                g.looper_has_audio = !looper_buf.is_empty();
                g.soundpad = sp_tel;
                g.aux_count = aux_n;
                g.aux_levels = aux_levels;
                g.inventory_rev = rev;
                g.last_error = last_error.clone();
            }
        }
    }
}