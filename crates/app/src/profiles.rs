use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use monolith_audio_io::soundpad::{decode_audio_file, synth_builtin_pad, PAD_COUNT};
use monolith_audio_io::AudioEngineHandle;
use monolith_dsp::{DriveMode, MicParams, VoiceFxParams, VoiceFxPreset};
use monolith_mixer::{KeyBind, MixerState, OutputEqParams, SoundpadState};
use monolith_ui::i18n::Lang;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppMeta {
    pub active_profile: String,
    pub lang: String,
}

impl Default for AppMeta {
    fn default() -> Self {
        Self {
            active_profile: String::from("DEFAULT"),
            lang: String::from("EN"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SavedKeyBind {
    pub vk: u16,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl From<KeyBind> for SavedKeyBind {
    fn from(b: KeyBind) -> Self {
        Self {
            vk: b.vk,
            ctrl: b.ctrl,
            alt: b.alt,
            shift: b.shift,
        }
    }
}

impl From<SavedKeyBind> for KeyBind {
    fn from(b: SavedKeyBind) -> Self {
        Self {
            vk: b.vk,
            ctrl: b.ctrl,
            alt: b.alt,
            shift: b.shift,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPad {
    pub id: usize,
    pub bind: Option<SavedKeyBind>,
    pub title: Option<String>,
    pub file_path: Option<String>,
    pub format: String,
    pub duration_sec: f32,
    pub volume_pct: f32,
    pub pitch_st: f32,
    pub loop_mode: bool,
}

impl Default for SavedPad {
    fn default() -> Self {
        Self {
            id: 0,
            bind: None,
            title: None,
            file_path: None,
            format: String::from("---"),
            duration_sec: 2.0_f32,
            volume_pct: 85.0_f32,
            pitch_st: 0.0_f32,
            loop_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileData {
    pub pro_mode: bool,
    pub overdrive: bool,
    // Mic / EQ / Gate / Dynamics
    pub eq_gains_db: [f32; 10],
    pub gate_enabled: bool,
    pub gate_threshold_db: f32,
    pub gate_attack_ms: f32,
    pub gate_hold_ms: f32,
    pub gate_release_ms: f32,
    pub deesser_amount: f32,
    pub highpass_hz: f32,
    pub master_gain_db: f32,
    pub bass_boost_db: f32,
    pub drive_amount: f32,
    pub ai_denoise: bool,
    // Voice FX
    pub pitch_semitones: f32,
    pub formant_shift: f32,
    pub dry_wet_pct: f32,
    pub ring_mod_enabled: bool,
    pub ring_mod_mix: f32,
    pub ring_mod_hz: f32,
    pub vocoder_enabled: bool,
    pub vocoder_mix: f32,
    pub vocoder_bands: f32,
    pub radio_enabled: bool,
    pub radio_drive: f32,
    pub radio_static: f32,
    pub anonymizer_enabled: bool,
    pub anonymizer_depth: f32,
    pub anonymizer_jitter: f32,
    pub bitcrush_enabled: bool,
    pub bitcrush_bits: f32,
    pub bitcrush_downsample: f32,
    pub voice_preset: Option<String>,
    // Mixer
    pub ch1_gain_db: f32,
    pub ch1_eq: bool,
    pub ch1_gate: bool,
    pub ch1_comp: bool,
    pub ch1_voice_fx: bool,
    pub ch2_gain_db: f32,
    pub ch2_pan: f32,
    pub ch2_comp: bool,
    pub monitor_to_headphones: bool,
    // Soundpad
    pub sp_master_volume_pct: f32,
    pub sp_cut_self: bool,
    pub sp_route_to_mixer: bool,
    pub sp_pads: Vec<SavedPad>,
    // Output EQ
    pub out_enabled: bool,
    pub out_eq_gains_db: [f32; 10],
    pub out_master_gain_db: f32,
    pub out_bass_boost_db: f32,
    pub out_balance: f32,
    pub out_compressor_enabled: bool,
    pub out_comp_threshold_db: f32,
    pub out_comp_ratio: f32,
    pub out_comp_makeup_db: f32,
    pub out_mono_sum: bool,
}

impl Default for ProfileData {
    fn default() -> Self {
        let mic = MicParams::default();
        let vfx = VoiceFxParams::default();
        let mixer = MixerState::default();
        let sp = SoundpadState::default();
        let out = OutputEqParams::default();
        Self::capture(false, DriveMode::Clean, &mic, &vfx, &mixer, &sp, &out)
    }
}

impl ProfileData {
    pub fn capture(
        pro_mode: bool,
        drive_mode: DriveMode,
        mic: &MicParams,
        vfx: &VoiceFxParams,
        mixer: &MixerState,
        sp: &SoundpadState,
        out: &OutputEqParams,
    ) -> Self {
        let ch1 = mixer.channels.iter().find(|c| c.id == 1);
        let ch2 = mixer.channels.iter().find(|c| c.is_soundpad_bus);

        let sp_pads = sp
            .pads
            .iter()
            .take(PAD_COUNT)
            .map(|p| SavedPad {
                id: p.id,
                bind: p.bind.map(SavedKeyBind::from),
                title: p.title.clone(),
                file_path: p.file_path.clone(),
                format: p.format.clone(),
                duration_sec: p.duration_sec,
                volume_pct: p.volume_pct,
                pitch_st: p.pitch_st,
                loop_mode: p.loop_mode,
            })
            .collect();

        Self {
            pro_mode,
            overdrive: drive_mode.is_overdrive(),
            eq_gains_db: mic.eq_gains_db,
            gate_enabled: mic.gate_enabled,
            gate_threshold_db: mic.gate_threshold_db,
            gate_attack_ms: mic.gate_attack_ms,
            gate_hold_ms: mic.gate_hold_ms,
            gate_release_ms: mic.gate_release_ms,
            deesser_amount: mic.deesser_amount,
            highpass_hz: mic.highpass_hz,
            master_gain_db: mic.master_gain_db,
            bass_boost_db: mic.bass_boost_db,
            drive_amount: mic.drive_amount,
            ai_denoise: mic.ai_denoise,
            pitch_semitones: vfx.pitch_semitones,
            formant_shift: vfx.formant_shift,
            dry_wet_pct: vfx.dry_wet_pct,
            ring_mod_enabled: vfx.ring_mod_enabled,
            ring_mod_mix: vfx.ring_mod_mix,
            ring_mod_hz: vfx.ring_mod_hz,
            vocoder_enabled: vfx.vocoder_enabled,
            vocoder_mix: vfx.vocoder_mix,
            vocoder_bands: vfx.vocoder_bands,
            radio_enabled: vfx.radio_enabled,
            radio_drive: vfx.radio_drive,
            radio_static: vfx.radio_static,
            anonymizer_enabled: vfx.anonymizer_enabled,
            anonymizer_depth: vfx.anonymizer_depth,
            anonymizer_jitter: vfx.anonymizer_jitter,
            bitcrush_enabled: vfx.bitcrush_enabled,
            bitcrush_bits: vfx.bitcrush_bits,
            bitcrush_downsample: vfx.bitcrush_downsample,
            voice_preset: vfx.active_preset.map(|p| String::from(preset_to_str(p))),
            ch1_gain_db: ch1.map(|c| c.gain_db).unwrap_or(0.0_f32),
            ch1_eq: ch1.map(|c| c.fx.eq).unwrap_or(true),
            ch1_gate: ch1.map(|c| c.fx.gate).unwrap_or(true),
            ch1_comp: ch1.map(|c| c.fx.comp).unwrap_or(true),
            ch1_voice_fx: ch1.map(|c| c.fx.voice_fx).unwrap_or(true),
            ch2_gain_db: ch2.map(|c| c.gain_db).unwrap_or(0.0_f32),
            ch2_pan: ch2.map(|c| c.pan).unwrap_or(0.0_f32),
            ch2_comp: ch2.map(|c| c.fx.comp).unwrap_or(true),
            monitor_to_headphones: mixer.monitor_to_headphones,
            sp_master_volume_pct: sp.master_volume_pct,
            sp_cut_self: sp.cut_self,
            sp_route_to_mixer: sp.route_to_mixer,
            sp_pads,
            out_enabled: out.enabled,
            out_eq_gains_db: out.eq_gains_db,
            out_master_gain_db: out.master_gain_db,
            out_bass_boost_db: out.bass_boost_db,
            out_balance: out.balance,
            out_compressor_enabled: out.compressor_enabled,
            out_comp_threshold_db: out.comp_threshold_db,
            out_comp_ratio: out.comp_ratio,
            out_comp_makeup_db: out.comp_makeup_db,
            out_mono_sum: out.mono_sum,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &self,
        pro_mode: &mut bool,
        drive_mode: &mut DriveMode,
        mic: &mut MicParams,
        vfx: &mut VoiceFxParams,
        mixer: &mut MixerState,
        sp: &mut SoundpadState,
        out: &mut OutputEqParams,
        audio_engine: &AudioEngineHandle,
    ) {
        *pro_mode = self.pro_mode;
        *drive_mode = if self.overdrive {
            DriveMode::Overdrive
        } else {
            DriveMode::Clean
        };

        mic.eq_gains_db = self.eq_gains_db;
        mic.gate_enabled = self.gate_enabled;
        mic.gate_threshold_db = self.gate_threshold_db.clamp(-60.0_f32, -3.0_f32);
        mic.gate_attack_ms = self.gate_attack_ms.clamp(1.0_f32, 100.0_f32);
        mic.gate_hold_ms = self.gate_hold_ms.clamp(10.0_f32, 500.0_f32);
        mic.gate_release_ms = self.gate_release_ms.clamp(20.0_f32, 800.0_f32);
        mic.deesser_amount = self.deesser_amount.clamp(0.0_f32, 100.0_f32);
        mic.highpass_hz = self.highpass_hz.clamp(20.0_f32, 200.0_f32);
        let max_g = if self.overdrive { 60.0_f32 } else { 24.0_f32 };
        mic.master_gain_db = self.master_gain_db.clamp(-24.0_f32, max_g);
        mic.bass_boost_db = self.bass_boost_db.clamp(0.0_f32, 18.0_f32);
        mic.drive_amount = self.drive_amount.clamp(1.0_f32, 10.0_f32);
        mic.ai_denoise = self.ai_denoise;

        vfx.pitch_semitones = self.pitch_semitones.clamp(-12.0_f32, 12.0_f32);
        vfx.formant_shift = self.formant_shift.clamp(-12.0_f32, 12.0_f32);
        vfx.dry_wet_pct = self.dry_wet_pct.clamp(0.0_f32, 100.0_f32);
        vfx.ring_mod_enabled = self.ring_mod_enabled;
        vfx.ring_mod_mix = self.ring_mod_mix.clamp(0.0_f32, 100.0_f32);
        vfx.ring_mod_hz = self.ring_mod_hz.clamp(30.0_f32, 1200.0_f32);
        vfx.vocoder_enabled = self.vocoder_enabled;
        vfx.vocoder_mix = self.vocoder_mix.clamp(0.0_f32, 100.0_f32);
        vfx.vocoder_bands = self.vocoder_bands.clamp(8.0_f32, 32.0_f32);
        vfx.radio_enabled = self.radio_enabled;
        vfx.radio_drive = self.radio_drive.clamp(0.0_f32, 100.0_f32);
        vfx.radio_static = self.radio_static.clamp(0.0_f32, 100.0_f32);
        vfx.anonymizer_enabled = self.anonymizer_enabled;
        vfx.anonymizer_depth = self.anonymizer_depth.clamp(0.0_f32, 100.0_f32);
        vfx.anonymizer_jitter = self.anonymizer_jitter.clamp(0.0_f32, 100.0_f32);
        vfx.bitcrush_enabled = self.bitcrush_enabled;
        vfx.bitcrush_bits = self.bitcrush_bits.clamp(2.0_f32, 16.0_f32);
        vfx.bitcrush_downsample = self.bitcrush_downsample.clamp(1.0_f32, 16.0_f32);
        vfx.active_preset = self.voice_preset.as_deref().and_then(str_to_preset);

        if let Some(ch1) = mixer.channels.iter_mut().find(|c| c.id == 1) {
            ch1.gain_db = self.ch1_gain_db.clamp(-24.0_f32, 24.0_f32);
            ch1.fx.eq = self.ch1_eq;
            ch1.fx.gate = self.ch1_gate;
            ch1.fx.comp = self.ch1_comp;
            ch1.fx.voice_fx = self.ch1_voice_fx;
        }
        if let Some(ch2) = mixer.channels.iter_mut().find(|c| c.is_soundpad_bus) {
            ch2.gain_db = self.ch2_gain_db.clamp(-24.0_f32, 24.0_f32);
            ch2.pan = self.ch2_pan.clamp(-1.0_f32, 1.0_f32);
            ch2.fx.comp = self.ch2_comp;
        }
        mixer.monitor_to_headphones = self.monitor_to_headphones;

        audio_engine.soundpad_stop_all();
        sp.stop_all();
        sp.master_volume_pct = self.sp_master_volume_pct.clamp(0.0_f32, 150.0_f32);
        sp.cut_self = self.sp_cut_self;
        sp.route_to_mixer = self.sp_route_to_mixer;
        sp.last_error = None;

        for (i, saved) in self.sp_pads.iter().enumerate().take(PAD_COUNT) {
            let Some(slot) = sp.pads.get_mut(i) else {
                continue;
            };
            slot.bind = saved.bind.map(KeyBind::from);
            slot.volume_pct = saved.volume_pct.clamp(0.0_f32, 150.0_f32);
            slot.pitch_st = saved.pitch_st.clamp(-12.0_f32, 12.0_f32);
            slot.loop_mode = saved.loop_mode;
            slot.playing = false;
            slot.progress_sec = 0.0_f32;

            if let Some(path_str) = &saved.file_path {
                let p = Path::new(path_str);
                if p.exists() {
                    if let Ok(sample) = decode_audio_file(p) {
                        slot.title = saved.title.clone();
                        slot.file_path = Some(path_str.clone());
                        slot.format = saved.format.clone();
                        slot.duration_sec = sample.duration_sec;
                        audio_engine.soundpad_load(i, Arc::new(sample));
                        continue;
                    }
                }
            }

            if saved.title.is_some() && saved.file_path.is_none() {
                if let Some(sample) = synth_builtin_pad(i) {
                    slot.title = saved.title.clone();
                    slot.file_path = None;
                    slot.format = String::from("SYNTH");
                    slot.duration_sec = sample.duration_sec;
                    audio_engine.soundpad_load(i, Arc::new(sample));
                    continue;
                }
            }

            slot.title = None;
            slot.file_path = None;
            slot.format = String::from("---");
            audio_engine.soundpad_clear(i);
        }

        out.enabled = self.out_enabled;
        out.eq_gains_db = self.out_eq_gains_db;
        out.master_gain_db = self.out_master_gain_db.clamp(-24.0_f32, 12.0_f32);
        out.bass_boost_db = self.out_bass_boost_db.clamp(0.0_f32, 18.0_f32);
        out.balance = self.out_balance.clamp(-1.0_f32, 1.0_f32);
        out.compressor_enabled = self.out_compressor_enabled;
        out.comp_threshold_db = self.out_comp_threshold_db.clamp(-40.0_f32, 0.0_f32);
        out.comp_ratio = self.out_comp_ratio.clamp(1.0_f32, 12.0_f32);
        out.comp_makeup_db = self.out_comp_makeup_db.clamp(0.0_f32, 12.0_f32);
        out.mono_sum = self.out_mono_sum;
    }
}

fn preset_to_str(p: VoiceFxPreset) -> &'static str {
    match p {
        VoiceFxPreset::Raw => "RAW",
        VoiceFxPreset::Anon => "ANON",
        VoiceFxPreset::Broadcast => "BROADCAST",
        VoiceFxPreset::Bass => "BASS",
        VoiceFxPreset::Radio => "RADIO",
        VoiceFxPreset::Robot => "ROBOT",
    }
}

fn str_to_preset(s: &str) -> Option<VoiceFxPreset> {
    match s {
        "RAW" => Some(VoiceFxPreset::Raw),
        "ANON" => Some(VoiceFxPreset::Anon),
        "BROADCAST" => Some(VoiceFxPreset::Broadcast),
        "BASS" => Some(VoiceFxPreset::Bass),
        "RADIO" => Some(VoiceFxPreset::Radio),
        "ROBOT" => Some(VoiceFxPreset::Robot),
        _ => None,
    }
}

pub fn app_data_root() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("MonolithDSP");
        }
    }
    PathBuf::from(".monolith_dsp")
}

pub fn profiles_dir() -> PathBuf {
    app_data_root().join("profiles")
}

fn meta_path() -> PathBuf {
    app_data_root().join("state.json")
}

pub fn sanitize_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(18)
        .collect();
    cleaned.trim().to_uppercase()
}

fn profile_file(name: &str) -> PathBuf {
    profiles_dir().join(format!("{}.json", sanitize_name(name)))
}

pub fn ensure_dirs() {
    let _ = fs::create_dir_all(profiles_dir());
}

pub fn load_meta() -> AppMeta {
    ensure_dirs();
    fs::read_to_string(meta_path())
        .ok()
        .and_then(|s| serde_json::from_str::<AppMeta>(&s).ok())
        .unwrap_or_default()
}

pub fn save_meta(active_profile: &str, lang: Lang) {
    ensure_dirs();
    let meta = AppMeta {
        active_profile: sanitize_name(active_profile),
        lang: String::from(lang.code()),
    };
    if let Ok(json) = serde_json::to_string_pretty(&meta) {
        let _ = fs::write(meta_path(), json);
    }
}

pub fn list_profiles() -> Vec<String> {
    ensure_dirs();
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(profiles_dir()) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let clean = sanitize_name(stem);
                    if !clean.is_empty() {
                        names.push(clean);
                    }
                }
            }
        }
    }
    names.sort();
    names.dedup();
    if let Some(pos) = names.iter().position(|n| n == "DEFAULT") {
        let def = names.remove(pos);
        names.insert(0, def);
    }
    names
}

pub fn save_profile(name: &str, data: &ProfileData) -> Result<String, String> {
    ensure_dirs();
    let clean = sanitize_name(name);
    if clean.is_empty() {
        return Err(String::from("EMPTY PROFILE NAME"));
    }
    let json = serde_json::to_string_pretty(data).map_err(|e| format!("serialize: {e}"))?;
    fs::write(profile_file(&clean), json).map_err(|e| format!("write: {e}"))?;
    Ok(clean)
}

pub fn load_profile(name: &str) -> Result<ProfileData, String> {
    let text = fs::read_to_string(profile_file(name)).map_err(|e| format!("read: {e}"))?;
    serde_json::from_str::<ProfileData>(&text).map_err(|e| format!("parse: {e}"))
}

pub fn delete_profile(name: &str) -> Result<(), String> {
    let p = profile_file(name);
    if p.exists() {
        fs::remove_file(p).map_err(|e| format!("delete: {e}"))?;
    }
    Ok(())
}