const FALLBACK_INPUTS: [&str; 2] = [
    "NO WASAPI INPUT FOUND",
    "INTERNAL // SOUNDPAD BUS",
];

const FALLBACK_VIRTUAL_OUT: &str = "CABLE Input (VB-Audio NOT FOUND)";
const FALLBACK_OUTPUT: &str = "NO WASAPI OUTPUT FOUND";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBind {
    pub vk: u16,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyBind {
    pub const fn from_vk(vk: u16) -> Self {
        Self {
            vk,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    pub fn label(self) -> String {
        let mut out = String::new();
        if self.ctrl {
            out.push_str("C+");
        }
        if self.alt {
            out.push_str("A+");
        }
        if self.shift {
            out.push_str("S+");
        }
        out.push_str(vk_to_name(self.vk).unwrap_or("KEY"));
        out
    }
}

pub fn vk_to_name(vk: u16) -> Option<&'static str> {
    match vk {
        0x70 => Some("F1"),
        0x71 => Some("F2"),
        0x72 => Some("F3"),
        0x73 => Some("F4"),
        0x74 => Some("F5"),
        0x75 => Some("F6"),
        0x76 => Some("F7"),
        0x77 => Some("F8"),
        0x78 => Some("F9"),
        0x79 => Some("F10"),
        0x7A => Some("F11"),
        0x7B => Some("F12"),
        0x30 => Some("0"),
        0x31 => Some("1"),
        0x32 => Some("2"),
        0x33 => Some("3"),
        0x34 => Some("4"),
        0x35 => Some("5"),
        0x36 => Some("6"),
        0x37 => Some("7"),
        0x38 => Some("8"),
        0x39 => Some("9"),
        0x41 => Some("A"),
        0x42 => Some("B"),
        0x43 => Some("C"),
        0x44 => Some("D"),
        0x45 => Some("E"),
        0x46 => Some("F"),
        0x47 => Some("G"),
        0x48 => Some("H"),
        0x49 => Some("I"),
        0x4A => Some("J"),
        0x4B => Some("K"),
        0x4C => Some("L"),
        0x4D => Some("M"),
        0x4E => Some("N"),
        0x4F => Some("O"),
        0x50 => Some("P"),
        0x51 => Some("Q"),
        0x52 => Some("R"),
        0x53 => Some("S"),
        0x54 => Some("T"),
        0x55 => Some("U"),
        0x56 => Some("V"),
        0x57 => Some("W"),
        0x58 => Some("X"),
        0x59 => Some("Y"),
        0x5A => Some("Z"),
        0x60 => Some("NUM0"),
        0x61 => Some("NUM1"),
        0x62 => Some("NUM2"),
        0x63 => Some("NUM3"),
        0x64 => Some("NUM4"),
        0x65 => Some("NUM5"),
        0x66 => Some("NUM6"),
        0x67 => Some("NUM7"),
        0x68 => Some("NUM8"),
        0x69 => Some("NUM9"),
        0x6A => Some("NUM*"),
        0x6B => Some("NUM+"),
        0x6D => Some("NUM-"),
        0x6E => Some("NUM."),
        0x6F => Some("NUM/"),
        0x2D => Some("INS"),
        0x24 => Some("HOME"),
        0x21 => Some("PGUP"),
        0x22 => Some("PGDN"),
        0x23 => Some("END"),
        0xC0 => Some("~"),
        0xBD => Some("-"),
        0xBB => Some("="),
        0xDB => Some("["),
        0xDD => Some("]"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFxSlot {
    Eq,
    Gate,
    Comp,
    VoiceFx,
}

#[derive(Debug, Clone, Copy)]
pub struct ChannelFxChain {
    pub eq: bool,
    pub gate: bool,
    pub comp: bool,
    pub voice_fx: bool,
}

#[derive(Debug, Clone)]
pub struct ChannelStrip {
    pub id: u32,
    pub name: String,
    pub device_idx: usize,
    pub is_soundpad_bus: bool,
    pub locked: bool,
    pub gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub fx: ChannelFxChain,
    pub level: f32,
    pub peak: f32,
}

impl ChannelStrip {
    pub fn primary_mic() -> Self {
        Self {
            id: 1,
            name: String::from("CH 01 // PRIMARY MIC"),
            device_idx: 0,
            is_soundpad_bus: false,
            locked: true,
            gain_db: 0.0_f32,
            pan: 0.0_f32,
            muted: false,
            solo: false,
            fx: ChannelFxChain {
                eq: true,
                gate: true,
                comp: true,
                voice_fx: true,
            },
            level: 0.0_f32,
            peak: 0.0_f32,
        }
    }

    pub fn soundpad_bus() -> Self {
        Self {
            id: 2,
            name: String::from("CH 02 // SOUNDPAD BUS"),
            device_idx: 0,
            is_soundpad_bus: true,
            locked: true,
            gain_db: 0.0_f32,
            pan: 0.0_f32,
            muted: false,
            solo: false,
            fx: ChannelFxChain {
                eq: false,
                gate: false,
                comp: true,
                voice_fx: false,
            },
            level: 0.0_f32,
            peak: 0.0_f32,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MixerState {
    pub channels: Vec<ChannelStrip>,
    pub next_id: u32,
    pub available_inputs: Vec<String>,
    pub available_virtual_outs: Vec<String>,
    pub vb_cable_installed: bool,
    pub virtual_out_idx: usize,
    pub monitor_to_headphones: bool,
    pub master_out_level: f32,
    pub master_out_peak: f32,
}

impl Default for MixerState {
    fn default() -> Self {
        Self {
            channels: vec![ChannelStrip::primary_mic(), ChannelStrip::soundpad_bus()],
            next_id: 3,
            available_inputs: vec![String::from(FALLBACK_INPUTS[0])],
            available_virtual_outs: Vec::new(),
            vb_cable_installed: false,
            virtual_out_idx: 0,
            monitor_to_headphones: false,
            master_out_level: 0.0_f32,
            master_out_peak: 0.0_f32,
        }
    }
}

impl MixerState {
    pub fn sync_wasapi_devices(
        &mut self,
        inputs: Vec<String>,
        default_input_idx: Option<usize>,
        virtual_outs: Vec<String>,
        vb_installed: bool,
    ) {
        self.available_inputs = if inputs.is_empty() {
            vec![String::from(FALLBACK_INPUTS[0])]
        } else {
            inputs
        };
        self.available_virtual_outs = virtual_outs;
        self.vb_cable_installed = vb_installed;
        if self.virtual_out_idx >= self.available_virtual_outs.len() {
            self.virtual_out_idx = 0;
        }

        for ch in &mut self.channels {
            if ch.id == 1 {
                if let Some(def) = default_input_idx {
                    ch.device_idx = def.min(self.available_inputs.len() - 1);
                }
            } else if ch.device_idx >= self.available_inputs.len() {
                ch.device_idx = 0;
            }
        }
    }

    pub fn channel_device_name(&self, ch: &ChannelStrip) -> &str {
        if ch.is_soundpad_bus {
            return FALLBACK_INPUTS[1];
        }
        self.available_inputs
            .get(ch.device_idx)
            .map(String::as_str)
            .unwrap_or(FALLBACK_INPUTS[0])
    }

    pub fn cycle_channel_device(&mut self, id: u32) -> Option<usize> {
        let len = self.available_inputs.len().max(1);
        let ch = self.channels.iter_mut().find(|c| c.id == id)?;
        if ch.is_soundpad_bus {
            return None;
        }
        ch.device_idx = (ch.device_idx + 1) % len;
        Some(ch.device_idx)
    }

    pub fn virtual_out_name(&self) -> &str {
        self.available_virtual_outs
            .get(self.virtual_out_idx)
            .map(String::as_str)
            .unwrap_or(FALLBACK_VIRTUAL_OUT)
    }

    pub fn cycle_virtual_out(&mut self) {
        if !self.available_virtual_outs.is_empty() {
            self.virtual_out_idx = (self.virtual_out_idx + 1) % self.available_virtual_outs.len();
        }
    }

    pub fn add_channel(&mut self) {
        let aux_count = self
            .channels
            .iter()
            .filter(|c| c.id != 1 && !c.is_soundpad_bus)
            .count();
        if aux_count >= 6 {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let dev = (id as usize) % self.available_inputs.len().max(1);
        self.channels.push(ChannelStrip {
            id,
            name: format!("CH {:02} // AUX INPUT", id),
            device_idx: dev,
            is_soundpad_bus: false,
            locked: false,
            gain_db: 0.0_f32,
            pan: 0.0_f32,
            muted: false,
            solo: false,
            fx: ChannelFxChain {
                eq: true,
                gate: false,
                comp: false,
                voice_fx: false,
            },
            level: 0.0_f32,
            peak: 0.0_f32,
        });
    }

    pub fn remove_channel(&mut self, id: u32) {
        self.channels.retain(|c| c.id != id || c.locked);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step_meters(
        &mut self,
        dt: f32,
        t: f32,
        mic_level: f32,
        soundpad_level: f32,
        aux_levels: &[(u32, f32)],
        live_mode: bool,
        overdrive: bool,
        bypass: bool,
    ) {
        let any_solo = self.channels.iter().any(|c| c.solo);
        let mut bus_sum = 0.0_f32;

        for (idx, ch) in self.channels.iter_mut().enumerate() {
            let target = if ch.id == 1 {
                let gain_scale = 10.0_f32.powf(ch.gain_db / 28.0_f32);
                let boost = if overdrive && !bypass { 1.32_f32 } else { 1.0_f32 };
                (mic_level * gain_scale * boost).clamp(0.0_f32, 1.0_f32)
            } else if ch.is_soundpad_bus {
                soundpad_level.clamp(0.0_f32, 1.0_f32)
            } else if live_mode {
                aux_levels
                    .iter()
                    .find(|(id, _)| *id == ch.id)
                    .map(|(_, lvl)| *lvl)
                    .unwrap_or(0.0_f32)
                    .clamp(0.0_f32, 1.0_f32)
            } else {
                let phase = t * (2.1_f32 + idx as f32 * 0.7_f32) + idx as f32;
                let gain_scale = 10.0_f32.powf(ch.gain_db / 28.0_f32);
                ((0.08_f32 + 0.25_f32 * phase.sin().abs() * (t * 0.9_f32).cos().abs()) * gain_scale)
                    .clamp(0.0_f32, 1.0_f32)
            };

            let k = if target > ch.level { 0.45_f32 } else { 0.16_f32 };
            ch.level += (target - ch.level) * k;
            if ch.level >= ch.peak {
                ch.peak = ch.level;
            } else {
                ch.peak = (ch.peak - 0.35_f32 * dt).max(ch.level);
            }

            let audible = !ch.muted && (!any_solo || ch.solo);
            if audible {
                bus_sum = (bus_sum + ch.level * 0.85_f32).min(1.0_f32);
            }
        }

        let mk = if bus_sum > self.master_out_level {
            0.45_f32
        } else {
            0.16_f32
        };
        self.master_out_level += (bus_sum - self.master_out_level) * mk;
        if self.master_out_level >= self.master_out_peak {
            self.master_out_peak = self.master_out_level;
        } else {
            self.master_out_peak = (self.master_out_peak - 0.35_f32 * dt).max(self.master_out_level);
        }
    }
}

#[derive(Debug, Clone)]
pub struct SoundPadSlot {
    pub id: usize,
    pub bind: Option<KeyBind>,
    pub title: Option<String>,
    pub file_path: Option<String>,
    pub format: String,
    pub duration_sec: f32,
    pub volume_pct: f32,
    pub pitch_st: f32,
    pub loop_mode: bool,
    pub playing: bool,
    pub progress_sec: f32,
}

#[derive(Debug, Clone)]
pub struct SoundpadState {
    pub pads: Vec<SoundPadSlot>,
    pub selected_pad: usize,
    pub master_volume_pct: f32,
    pub cut_self: bool,
    pub route_to_mixer: bool,
    pub last_error: Option<String>,
}

impl Default for SoundpadState {
    fn default() -> Self {
        let defaults: [Option<(&str, &str, f32)>; 12] = [
            Some(("AIRHORN", "SYNTH", 1.6_f32)),
            Some(("VINE BOOM", "SYNTH", 1.4_f32)),
            Some(("GLITCH HIT", "SYNTH", 0.9_f32)),
            Some(("STATIC BURST", "SYNTH", 1.5_f32)),
            Some(("BASS DROP", "SYNTH", 2.2_f32)),
            Some(("CRICKETS", "SYNTH", 2.4_f32)),
            Some(("ALERT BEEP", "SYNTH", 1.1_f32)),
            Some(("METAL CLANG", "SYNTH", 1.6_f32)),
            None,
            None,
            None,
            None,
        ];

        let pads = (0..12)
            .map(|i| {
                let (title, format, duration_sec) = match defaults[i] {
                    Some((n, fmt, d)) => (Some(String::from(n)), String::from(fmt), d),
                    None => (None, String::from("---"), 2.0_f32),
                };
                SoundPadSlot {
                    id: i,
                    bind: Some(KeyBind::from_vk(0x70 + i as u16)),
                    title,
                    file_path: None,
                    format,
                    duration_sec,
                    volume_pct: 85.0_f32,
                    pitch_st: 0.0_f32,
                    loop_mode: false,
                    playing: false,
                    progress_sec: 0.0_f32,
                }
            })
            .collect();

        Self {
            pads,
            selected_pad: 0,
            master_volume_pct: 90.0_f32,
            cut_self: true,
            route_to_mixer: true,
            last_error: None,
        }
    }
}

impl SoundpadState {
    pub fn set_pad_bind(&mut self, idx: usize, bind: Option<KeyBind>) {
        if idx >= self.pads.len() {
            return;
        }
        // Снимаем дубликат бинда с другого пэда, чтобы не было конфликта
        if let Some(new_b) = bind {
            for (i, p) in self.pads.iter_mut().enumerate() {
                if i != idx && p.bind == Some(new_b) {
                    p.bind = None;
                }
            }
        }
        self.pads[idx].bind = bind;
    }

    pub fn set_loaded_sample(
        &mut self,
        idx: usize,
        title: String,
        format: String,
        duration_sec: f32,
        file_path: Option<String>,
    ) {
        if let Some(p) = self.pads.get_mut(idx) {
            p.title = Some(title);
            p.file_path = file_path;
            p.format = format;
            p.duration_sec = duration_sec.max(0.05_f32);
            p.playing = false;
            p.progress_sec = 0.0_f32;
            self.selected_pad = idx;
            self.last_error = None;
        }
    }

    pub fn sync_live(&mut self, playing: &[bool; 12], progress_sec: &[f32; 12]) {
        for (i, p) in self.pads.iter_mut().enumerate() {
            if i < 12 {
                p.playing = playing[i];
                p.progress_sec = progress_sec[i];
            }
        }
    }

    pub fn trigger_mock(&mut self, idx: usize) {
        if idx >= self.pads.len() {
            return;
        }
        self.selected_pad = idx;
        if self.pads[idx].title.is_none() {
            return;
        }
        if self.pads[idx].playing {
            self.pads[idx].playing = false;
            self.pads[idx].progress_sec = 0.0_f32;
            return;
        }
        if self.cut_self {
            self.stop_all();
        }
        self.pads[idx].playing = true;
        self.pads[idx].progress_sec = 0.0_f32;
    }

    pub fn clear_pad(&mut self, idx: usize) {
        if let Some(p) = self.pads.get_mut(idx) {
            p.title = None;
            p.file_path = None;
            p.format = String::from("---");
            p.playing = false;
            p.progress_sec = 0.0_f32;
        }
    }

    pub fn stop_all(&mut self) {
        for p in &mut self.pads {
            p.playing = false;
            p.progress_sec = 0.0_f32;
        }
    }

    pub fn playing_count(&self) -> usize {
        self.pads.iter().filter(|p| p.playing).count()
    }

    pub fn step_mock(&mut self, dt: f32, t: f32) -> f32 {
        let mut energy = 0.0_f32;
        for (i, p) in self.pads.iter_mut().enumerate() {
            if !p.playing {
                continue;
            }
            p.progress_sec += dt;
            if p.progress_sec >= p.duration_sec {
                if p.loop_mode {
                    p.progress_sec %= p.duration_sec.max(0.1_f32);
                } else {
                    p.playing = false;
                    p.progress_sec = 0.0_f32;
                    continue;
                }
            }
            let pulse = 0.55_f32 + 0.45_f32 * ((t * (7.0_f32 + i as f32)).sin().abs());
            energy += pulse * (p.volume_pct / 100.0_f32);
        }
        if self.route_to_mixer {
            (energy * (self.master_volume_pct / 100.0_f32)).clamp(0.0_f32, 1.0_f32)
        } else {
            0.0_f32
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OutputEqPreset {
    Flat,
    Gaming,
    Bass,
    Studio,
}

#[derive(Debug, Clone)]
pub struct OutputEqParams {
    pub available_outputs: Vec<String>,
    pub device_idx: usize,
    pub enabled: bool,
    pub eq_gains_db: [f32; 10],
    pub master_gain_db: f32,
    pub bass_boost_db: f32,
    pub balance: f32,
    pub compressor_enabled: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub comp_makeup_db: f32,
    pub mono_sum: bool,
    pub spectrum: [f32; 10],
}

impl Default for OutputEqParams {
    fn default() -> Self {
        Self {
            available_outputs: vec![String::from(FALLBACK_OUTPUT)],
            device_idx: 0,
            enabled: true,
            eq_gains_db: [0.0_f32; 10],
            master_gain_db: 0.0_f32,
            bass_boost_db: 2.0_f32,
            balance: 0.0_f32,
            compressor_enabled: true,
            comp_threshold_db: -16.0_f32,
            comp_ratio: 3.5_f32,
            comp_makeup_db: 2.0_f32,
            mono_sum: false,
            spectrum: [0.0_f32; 10],
        }
    }
}

impl OutputEqParams {
    pub fn sync_wasapi_outputs(&mut self, outputs: Vec<String>, default_idx: Option<usize>) {
        self.available_outputs = if outputs.is_empty() {
            vec![String::from(FALLBACK_OUTPUT)]
        } else {
            outputs
        };
        if let Some(def) = default_idx {
            self.device_idx = def.min(self.available_outputs.len() - 1);
        } else if self.device_idx >= self.available_outputs.len() {
            self.device_idx = 0;
        }
    }

    pub fn device_name(&self) -> &str {
        self.available_outputs
            .get(self.device_idx)
            .map(String::as_str)
            .unwrap_or(FALLBACK_OUTPUT)
    }

    pub fn cycle_device(&mut self) {
        if !self.available_outputs.is_empty() {
            self.device_idx = (self.device_idx + 1) % self.available_outputs.len();
        }
    }

    pub fn apply_preset(&mut self, preset: OutputEqPreset) {
        self.eq_gains_db = match preset {
            OutputEqPreset::Flat => [0.0_f32; 10],
            OutputEqPreset::Gaming => [
                -3.0_f32, -2.0_f32, 0.0_f32, 1.5_f32, 2.0_f32, 3.0_f32, 5.5_f32, 6.0_f32,
                4.0_f32, 2.5_f32,
            ],
            OutputEqPreset::Bass => [
                10.0_f32, 9.0_f32, 6.5_f32, 2.0_f32, -1.5_f32, -1.0_f32, 0.5_f32, 1.5_f32,
                2.0_f32, 1.0_f32,
            ],
            OutputEqPreset::Studio => [
                1.0_f32, 0.5_f32, 0.0_f32, -0.5_f32, 0.0_f32, 0.5_f32, 1.0_f32, 1.5_f32,
                1.0_f32, 1.5_f32,
            ],
        };
    }

    pub fn step_mock_spectrum(&mut self, t: f32, bypass: bool) {
        let music_profile: [f32; 10] = [
            0.78_f32, 0.85_f32, 0.72_f32, 0.62_f32, 0.66_f32, 0.70_f32, 0.65_f32, 0.58_f32,
            0.52_f32, 0.42_f32,
        ];
        let beat = 0.55_f32 + 0.45_f32 * ((t * 3.14_f32).sin().abs().powf(1.8_f32));
        let master_scale = 10.0_f32.powf(self.master_gain_db / 32.0_f32);

        for i in 0..10 {
            let fi = i as f32;
            let wave = 0.65_f32 + 0.35_f32 * ((t * (2.6_f32 + fi * 0.85_f32) + fi).sin().abs());
            let mut target = music_profile[i] * beat * wave;
            if self.enabled && !bypass {
                target *= master_scale * 10.0_f32.powf(self.eq_gains_db[i] / 26.0_f32);
                if i <= 2 {
                    target *= 1.0_f32
                        + (self.bass_boost_db / 18.0_f32) * (1.0_f32 - fi * 0.25_f32) * 0.7_f32;
                }
                if self.compressor_enabled && target > 0.85_f32 {
                    target = 0.85_f32 + (target - 0.85_f32) / self.comp_ratio.max(1.0_f32);
                }
            }
            let clamped = target.clamp(0.0_f32, 1.25_f32);
            let k = if clamped > self.spectrum[i] { 0.42_f32 } else { 0.16_f32 };
            self.spectrum[i] += (clamped - self.spectrum[i]) * k;
        }
    }
}