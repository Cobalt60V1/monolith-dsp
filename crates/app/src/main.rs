#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod embedded_fonts {
    include!(concat!(env!("OUT_DIR"), "/embedded_fonts.rs"));
}
mod hotkeys;
mod profiles;
mod tab_mixer;
mod tab_output_eq;
mod tab_soundpad;
mod tab_voice_fx;
mod tray;
mod updater;

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use hotkeys::{GlobalHotkeyPoller, HotkeyPollResult};
use iced::widget::{canvas, column, container, row, scrollable, stack, text, text_input, Space};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Size, Subscription, Task,
    Theme, Vector,
};
use monolith_audio_io::soundpad::{
    decode_audio_file, SoundpadAudioParams, SoundpadSample, PAD_COUNT,
};
use monolith_audio_io::{
    AudioEngineHandle, AudioStreamConfig, AuxChannelConfig, LiveAudioParams, LooperMode,
    MAX_AUX_CHANNELS,
};
use monolith_dsp::processor::{MicDspSettings, OutputDspSettings};
use monolith_dsp::voice_fx::VoiceFxSettings;
use monolith_dsp::{
    DriveMode, LooperState, MicParams, MockSignalGenerator, VoiceFxParams, VoiceFxPreset,
};
use monolith_mixer::{
    ChannelFxSlot, MixerState, OutputEqParams, OutputEqPreset, SoundpadState,
};
use monolith_ui::dither::{BayerSwatch, OledGrainBackground};
use monolith_ui::drive_curve::DriveCurveCanvas;
use monolith_ui::eq_matrix::DotMatrixEq;
use monolith_ui::i18n::Lang;
use monolith_ui::icons;
use monolith_ui::noise_gate_bar::NoiseGateBar;
use monolith_ui::shake::{shake, ShakeImpulse};
use monolith_ui::tension_slider::tension_slider_hint;
use monolith_ui::theme::{Palette, UiFonts};
use monolith_ui::widgets::{
    h_divider, hint, hint_label, mech_button, status_badge, tab_button, v_divider, BadgeKind,
    HintPos,
};
use profiles::ProfileData;
use tray::{SystemTray, TrayAction};
use updater::{UpdateInfo, UpdateStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    MicEq,
    VoiceFx,
    Mixer,
    Soundpad,
    OutputEq,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::MicEq,
        Self::VoiceFx,
        Self::Mixer,
        Self::Soundpad,
        Self::OutputEq,
    ];

    fn number(self) -> &'static str {
        match self {
            Self::MicEq => "01",
            Self::VoiceFx => "02",
            Self::Mixer => "03",
            Self::Soundpad => "04",
            Self::OutputEq => "05",
        }
    }

    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::MicEq => lang.pick("MIC / EQ", "МИКР / EQ"),
            Self::VoiceFx => lang.pick("VOICE FX", "ГОЛОС FX"),
            Self::Mixer => lang.pick("MIXER", "МИКШЕР"),
            Self::Soundpad => lang.pick("SOUNDPAD", "САУНДПАД"),
            Self::OutputEq => lang.pick("OUTPUT EQ", "ВЫХОД EQ"),
        }
    }

    fn icon(self) -> &'static [u8] {
        match self {
            Self::MicEq => icons::MIC_EQ,
            Self::VoiceFx => icons::VOICE_FX,
            Self::Mixer => icons::MIXER,
            Self::Soundpad => icons::SOUNDPAD,
            Self::OutputEq => icons::OUTPUT_EQ,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum EqQuickPreset {
    Flat,
    Broadcast,
    BassHeavy,
}

type PadLoadOutcome = Option<Result<(String, String, String, Arc<SoundpadSample>), String>>;

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Tick,
    WindowIdResolved(Option<iced::window::Id>),
    HideToTray,
    SelectTab(Tab),
    ToggleLanguage,
    ToggleProMode,
    ToggleLiveSource,
    AudioRefreshDevices,
    CheckUpdates,
    UpdateChecked(Result<Option<UpdateInfo>, String>),
    InstallUpdate,
    UpdateLaunchResult(Result<(), String>),
    // Profiles
    ProfileSelect(String),
    ProfileSaveCurrent,
    ProfileStartCreate,
    ProfileNameInput(String),
    ProfileCreateConfirm,
    ProfileCreateCancel,
    ProfileDeleteCurrent,
    // Mic / EQ / Dynamics
    SetDriveMode(DriveMode),
    ToggleOverdrive,
    ToggleBypass,
    ToggleGate,
    ToggleAiDenoise,
    EqBandChanged(usize, f32),
    ApplyEqPreset(EqQuickPreset),
    GateThresholdChanged(f32),
    GateAttackChanged(f32),
    GateHoldChanged(f32),
    GateReleaseChanged(f32),
    DeEsserChanged(f32),
    HighPassChanged(f32),
    MasterGainChanged(f32),
    BassBoostChanged(f32),
    DriveChanged(f32),
    LooperRecordToggle,
    LooperPlayToggle,
    LooperStop,
    // Voice FX
    VoicePitchChanged(f32),
    VoiceFormantChanged(f32),
    VoiceDryWetChanged(f32),
    VoiceApplyPreset(VoiceFxPreset),
    VoiceToggleRingMod,
    VoiceRingMixChanged(f32),
    VoiceRingHzChanged(f32),
    VoiceToggleVocoder,
    VoiceVocoderMixChanged(f32),
    VoiceVocoderBandsChanged(f32),
    VoiceToggleRadio,
    VoiceRadioDriveChanged(f32),
    VoiceRadioStaticChanged(f32),
    VoiceToggleAnonymizer,
    VoiceAnonDepthChanged(f32),
    VoiceAnonJitterChanged(f32),
    VoiceToggleBitcrush,
    VoiceBitcrushBitsChanged(f32),
    VoiceBitcrushDownsampleChanged(f32),
    // Mixer
    MixerAddChannel,
    MixerRemoveChannel(u32),
    MixerCycleDevice(u32),
    MixerGainChanged(u32, f32),
    MixerPanChanged(u32, f32),
    MixerToggleMute(u32),
    MixerToggleSolo(u32),
    MixerToggleFx(u32, ChannelFxSlot),
    MixerCycleVirtualOut,
    MixerToggleMonitor,
    // Soundpad
    SoundpadTrigger(usize),
    SoundpadStartBindCapture(usize),
    SoundpadClearBind(usize),
    SoundpadStopAll,
    SoundpadToggleRoute,
    SoundpadToggleCutSelf,
    SoundpadMasterVolumeChanged(f32),
    SoundpadPadVolumeChanged(usize, f32),
    SoundpadPadPitchChanged(usize, f32),
    SoundpadTogglePadLoop(usize),
    SoundpadPickFile(usize),
    SoundpadFileLoaded(usize, PadLoadOutcome),
    SoundpadClearPad(usize),
    // Output EQ
    OutputCycleDevice,
    OutputToggleEnabled,
    OutputEqBandChanged(usize, f32),
    OutputApplyPreset(OutputEqPreset),
    OutputMasterGainChanged(f32),
    OutputBassBoostChanged(f32),
    OutputBalanceChanged(f32),
    OutputToggleMono,
    OutputToggleComp,
    OutputCompThresholdChanged(f32),
    OutputCompRatioChanged(f32),
    OutputCompMakeupChanged(f32),
}

fn pick_soundpad_file(idx: usize) -> Task<Message> {
    Task::perform(
        async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("MONOLITH DSP // LOAD SOUNDPAD AUDIO")
                .add_filter("Audio (WAV, MP3, OGG)", &["wav", "mp3", "ogg"])
                .pick_file()
                .await;

            let Some(handle) = picked else {
                return None;
            };
            let path = handle.path().to_path_buf();
            let path_str = path.to_string_lossy().into_owned();
            let raw_stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("SAMPLE")
                .to_uppercase();
            let title: String = raw_stem.chars().take(18).collect();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("WAV")
                .to_uppercase();

            match decode_audio_file(&path) {
                Ok(sample) => Some(Ok((title, ext, path_str, Arc::new(sample)))),
                Err(err) => Some(Err(err)),
            }
        },
        move |outcome| Message::SoundpadFileLoaded(idx, outcome),
    )
}

struct App {
    active_tab: Tab,
    lang: Lang,
    pro_mode: bool,
    live_mic_mode: bool,
    live_stream_running: bool,
    vb_stream_running: bool,
    monitor_stream_running: bool,
    vad_prob: f32,
    active_mic_label: String,
    last_audio_err: Option<String>,
    synced_inv_rev: u64,
    audio_engine: AudioEngineHandle,
    tray: Option<SystemTray>,
    hotkeys: GlobalHotkeyPoller,
    capturing_bind_pad: Option<usize>,
    window_id: Option<iced::window::Id>,
    // Profiles
    profile_names: Vec<String>,
    active_profile: String,
    creating_profile: bool,
    new_profile_input: String,
    profile_notice: Option<(String, Instant)>,
    update_status: UpdateStatus,
    // Audio state
    drive_mode: DriveMode,
    bypass: bool,
    elapsed_sec: f32,
    mic: MicParams,
    voice_fx: VoiceFxParams,
    mixer: MixerState,
    soundpad: SoundpadState,
    output_eq: OutputEqParams,
    looper: LooperState,
    mock: MockSignalGenerator,
    red_bg_cached: bool,
    shake_impulse: ShakeImpulse,
    shake_offset: Vector,
    fonts: UiFonts,
    audio_cfg: AudioStreamConfig,
    bg_cache: canvas::Cache,
}

impl App {
    fn new(fonts: UiFonts) -> (Self, Task<Message>) {
        let audio_engine = AudioEngineHandle::start();
        let tray = SystemTray::try_new();
        let meta = profiles::load_meta();
        let lang = if meta.lang.eq_ignore_ascii_case("RU") {
            Lang::Ru
        } else {
            Lang::En
        };

        let mut pro_mode = false;
        let mut drive_mode = DriveMode::Clean;
        let mut mic = MicParams::default();
        let mut voice_fx = VoiceFxParams::default();
        let mut mixer = MixerState::default();
        let mut soundpad = SoundpadState::default();
        let mut output_eq = OutputEqParams::default();

        let mut profile_names = profiles::list_profiles();
        if profile_names.is_empty() {
            let def = ProfileData::capture(
                pro_mode,
                drive_mode,
                &mic,
                &voice_fx,
                &mixer,
                &soundpad,
                &output_eq,
            );
            let _ = profiles::save_profile("DEFAULT", &def);
            profile_names = vec![String::from("DEFAULT")];
        }

        let active_profile = if profile_names.iter().any(|n| n == &meta.active_profile) {
            meta.active_profile
        } else {
            profile_names[0].clone()
        };

        if let Ok(saved) = profiles::load_profile(&active_profile) {
            saved.apply(
                &mut pro_mode,
                &mut drive_mode,
                &mut mic,
                &mut voice_fx,
                &mut mixer,
                &mut soundpad,
                &mut output_eq,
                &audio_engine,
            );
        }

        (
            Self {
                active_tab: Tab::MicEq,
                lang,
                pro_mode,
                live_mic_mode: true,
                live_stream_running: false,
                vb_stream_running: false,
                monitor_stream_running: false,
                vad_prob: 0.0_f32,
                active_mic_label: String::from("WASAPI..."),
                last_audio_err: None,
                synced_inv_rev: 0,
                audio_engine,
                tray,
                hotkeys: GlobalHotkeyPoller::default(),
                capturing_bind_pad: None,
                window_id: None,
                profile_names,
                active_profile,
                creating_profile: false,
                new_profile_input: String::new(),
                profile_notice: None,
                update_status: UpdateStatus::Idle,
                drive_mode,
                bypass: false,
                elapsed_sec: 0.0_f32,
                mic,
                voice_fx,
                mixer,
                soundpad,
                output_eq,
                looper: LooperState::Idle,
                mock: MockSignalGenerator::default(),
                red_bg_cached: drive_mode.is_overdrive(),
                shake_impulse: ShakeImpulse::default(),
                shake_offset: Vector::ZERO,
                fonts,
                audio_cfg: AudioStreamConfig::default(),
                bg_cache: canvas::Cache::new(),
            },
            iced::window::get_oldest().map(Message::WindowIdResolved),
        )
    }

    fn set_profile_notice(&mut self, msg: String) {
        self.profile_notice = Some((msg, Instant::now()));
    }

    fn capture_current_profile(&self) -> ProfileData {
        ProfileData::capture(
            self.pro_mode,
            self.drive_mode,
            &self.mic,
            &self.voice_fx,
            &self.mixer,
            &self.soundpad,
            &self.output_eq,
        )
    }

    fn load_profile_by_name(&mut self, name: &str) {
        match profiles::load_profile(name) {
            Ok(data) => {
                data.apply(
                    &mut self.pro_mode,
                    &mut self.drive_mode,
                    &mut self.mic,
                    &mut self.voice_fx,
                    &mut self.mixer,
                    &mut self.soundpad,
                    &mut self.output_eq,
                    &self.audio_engine,
                );
                self.active_profile = name.to_owned();
                self.red_bg_cached = self.effective_red_alert();
                self.bg_cache.clear();
                profiles::save_meta(&self.active_profile, self.lang);
                self.set_profile_notice(format!(
                    "{}: {}",
                    self.lang.pick("LOADED", "ЗАГРУЖЕН"),
                    self.active_profile
                ));
            }
            Err(e) => {
                self.set_profile_notice(format!("ERR: {e}"));
            }
        }
    }

    fn build_live_audio_params(&self) -> LiveAudioParams {
        let any_solo = self.mixer.channels.iter().any(|c| c.solo);

        let primary_ch = self.mixer.channels.iter().find(|c| c.id == 1);
        let (ch_muted, ch_gain, ch_eq, ch_gate, ch_comp, ch_voice_fx) = match primary_ch {
            Some(c) => (
                c.muted || (any_solo && !c.solo),
                c.gain_db,
                c.fx.eq,
                c.fx.gate,
                c.fx.comp,
                c.fx.voice_fx,
            ),
            None => (false, 0.0_f32, true, true, true, true),
        };

        let sp_ch = self.mixer.channels.iter().find(|c| c.is_soundpad_bus);
        let (sp_muted, sp_gain, sp_pan, sp_comp) = match sp_ch {
            Some(c) => (
                c.muted || (any_solo && !c.solo),
                c.gain_db,
                c.pan,
                c.fx.comp,
            ),
            None => (false, 0.0_f32, 0.0_f32, true),
        };

        let mut pad_volumes = [0.85_f32; PAD_COUNT];
        let mut pad_pitch_st = [0.0_f32; PAD_COUNT];
        let mut pad_loop = [false; PAD_COUNT];
        for (i, p) in self.soundpad.pads.iter().enumerate().take(PAD_COUNT) {
            pad_volumes[i] = p.volume_pct / 100.0_f32;
            pad_pitch_st[i] = p.pitch_st;
            pad_loop[i] = p.loop_mode;
        }

        let mut aux = [AuxChannelConfig::default(); MAX_AUX_CHANNELS];
        let mut aux_count = 0usize;
        for ch in &self.mixer.channels {
            if ch.id == 1 || ch.is_soundpad_bus {
                continue;
            }
            if aux_count >= MAX_AUX_CHANNELS {
                break;
            }
            aux[aux_count] = AuxChannelConfig {
                id: ch.id,
                device_idx: ch.device_idx,
                gain_db: ch.gain_db,
                pan: ch.pan,
                muted: ch.muted || (any_solo && !ch.solo),
                eq_enabled: ch.fx.eq,
                gate_enabled: ch.fx.gate,
                comp_enabled: ch.fx.comp,
                voice_fx_enabled: ch.fx.voice_fx,
            };
            aux_count += 1;
        }

        LiveAudioParams {
            ai_denoise: self.mic.ai_denoise,
            mic_dsp: MicDspSettings {
                bypass: self.bypass,
                muted: ch_muted,
                ch_eq_enabled: ch_eq,
                ch_gate_enabled: ch_gate,
                ch_comp_enabled: ch_comp,
                eq_gains_db: self.mic.eq_gains_db,
                gate_enabled: self.mic.gate_enabled,
                gate_threshold_db: self.mic.gate_threshold_db,
                gate_attack_ms: self.mic.gate_attack_ms,
                gate_hold_ms: self.mic.gate_hold_ms,
                gate_release_ms: self.mic.gate_release_ms,
                deesser_amount: self.mic.deesser_amount,
                highpass_hz: self.mic.highpass_hz,
                master_gain_db: self.mic.master_gain_db + ch_gain,
                bass_boost_db: self.mic.bass_boost_db,
                drive_mode: self.drive_mode,
                drive_amount: self.mic.drive_amount,
            },
            voice_fx: VoiceFxSettings {
                enabled: ch_voice_fx,
                pitch_semitones: self.voice_fx.pitch_semitones,
                formant_shift: self.voice_fx.formant_shift,
                dry_wet_pct: self.voice_fx.dry_wet_pct,
                ring_mod_enabled: self.voice_fx.ring_mod_enabled,
                ring_mod_mix: self.voice_fx.ring_mod_mix,
                ring_mod_hz: self.voice_fx.ring_mod_hz,
                vocoder_enabled: self.voice_fx.vocoder_enabled,
                vocoder_mix: self.voice_fx.vocoder_mix,
                vocoder_bands: self.voice_fx.vocoder_bands,
                radio_enabled: self.voice_fx.radio_enabled,
                radio_drive: self.voice_fx.radio_drive,
                radio_static: self.voice_fx.radio_static,
                anonymizer_enabled: self.voice_fx.anonymizer_enabled,
                anonymizer_depth: self.voice_fx.anonymizer_depth,
                anonymizer_jitter: self.voice_fx.anonymizer_jitter,
                bitcrush_enabled: self.voice_fx.bitcrush_enabled,
                bitcrush_bits: self.voice_fx.bitcrush_bits,
                bitcrush_downsample: self.voice_fx.bitcrush_downsample,
            },
            soundpad: SoundpadAudioParams {
                master_volume: self.soundpad.master_volume_pct / 100.0_f32,
                cut_self: self.soundpad.cut_self,
                route_to_mixer: self.soundpad.route_to_mixer,
                bus_muted: sp_muted,
                bus_gain_db: sp_gain,
                bus_pan: sp_pan,
                bus_comp: sp_comp,
                pad_volumes,
                pad_pitch_st,
                pad_loop,
            },
            output_dsp: OutputDspSettings {
                enabled: self.output_eq.enabled,
                eq_gains_db: self.output_eq.eq_gains_db,
                master_gain_db: self.output_eq.master_gain_db,
                bass_boost_db: self.output_eq.bass_boost_db,
                balance: self.output_eq.balance,
                mono_sum: self.output_eq.mono_sum,
                compressor_enabled: self.output_eq.compressor_enabled,
                comp_threshold_db: self.output_eq.comp_threshold_db,
                comp_ratio: self.output_eq.comp_ratio,
                comp_makeup_db: self.output_eq.comp_makeup_db,
            },
            monitor_enabled: self.mixer.monitor_to_headphones,
            aux_count,
            aux,
        }
    }

    fn effective_red_alert(&self) -> bool {
        self.drive_mode.is_overdrive() || self.mock.hard_clipping
    }

    fn active_palette(&self) -> Palette {
        let mode = if self.effective_red_alert() {
            DriveMode::Overdrive
        } else {
            DriveMode::Clean
        };
        Palette::from_mode(mode)
    }

    fn title(&self) -> String {
        let mode = if self.drive_mode.is_overdrive() {
            self.lang.pick("OVERDRIVE", "ПЕРЕГРУЗ")
        } else {
            self.lang.pick("CLEAN", "ЧИСТЫЙ")
        };
        format!(
            "MONOLITH DSP // {} · {} [{}]",
            self.active_tab.number(),
            self.active_tab.label(self.lang),
            mode
        )
    }

    fn theme(&self) -> Theme {
        self.active_palette().iced_theme()
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_millis(16)).map(|_| Message::Tick)
    }

    fn restore_window_task(&self) -> Task<Message> {
        if let Some(id) = self.window_id {
            Task::batch([
                iced::window::change_mode(id, iced::window::Mode::Windowed),
                iced::window::minimize(id, false),
                iced::window::gain_focus(id),
            ])
        } else {
            iced::window::get_oldest().then(|id| match id {
                Some(id) => Task::batch([
                    iced::window::change_mode(id, iced::window::Mode::Windowed),
                    iced::window::minimize(id, false),
                    iced::window::gain_focus(id),
                ]),
                None => Task::none(),
            })
        }
    }

    fn trigger_pad_playback(&mut self, idx: usize) {
        if idx < self.soundpad.pads.len() && self.soundpad.pads[idx].title.is_some() {
            self.soundpad.selected_pad = idx;
            if self.live_mic_mode && (self.live_stream_running || self.monitor_stream_running) {
                self.audio_engine.soundpad_trigger(idx);
            } else {
                self.soundpad.trigger_mock(idx);
            }
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                let dt = 0.016_f32;
                self.elapsed_sec += dt;

                if let Some((_, t0)) = &self.profile_notice {
                    if t0.elapsed() > Duration::from_secs(3) {
                        self.profile_notice = None;
                    }
                }

                // 1. Опрос системного трея Windows
                let mut tray_tasks: Vec<Task<Message>> = Vec::new();
                if let Some(tray) = &self.tray {
                    for act in tray.poll_actions() {
                        match act {
                            TrayAction::ShowWindow => {
                                tray_tasks.push(self.restore_window_task());
                            }
                            TrayAction::ToggleOverdrive => {
                                let next = self.drive_mode.toggle();
                                self.drive_mode = next;
                                if next.is_overdrive() {
                                    self.shake_impulse.trigger_forced();
                                } else if self.mic.master_gain_db > 24.0_f32 {
                                    self.mic.master_gain_db = 24.0_f32;
                                }
                                self.bg_cache.clear();
                            }
                            TrayAction::ToggleBypass => {
                                self.bypass = !self.bypass;
                            }
                            TrayAction::StopSoundpad => {
                                self.soundpad.stop_all();
                                self.audio_engine.soundpad_stop_all();
                            }
                            TrayAction::Exit => {
                                profiles::save_meta(&self.active_profile, self.lang);
                                return iced::exit();
                            }
                        }
                    }
                }

                // 2. Глобальные бинды (при вводе имени нового профиля приостановлены, чтобы не мешать печатать)
                if self.creating_profile {
                    let _ = self.hotkeys.poll(false, &[]);
                } else {
                    let mut binds = [None; PAD_COUNT];
                    for (i, p) in self.soundpad.pads.iter().enumerate().take(PAD_COUNT) {
                        binds[i] = p.bind;
                    }
                    match self.hotkeys.poll(self.capturing_bind_pad.is_some(), &binds) {
                        HotkeyPollResult::Captured(bind) => {
                            if let Some(idx) = self.capturing_bind_pad.take() {
                                self.soundpad.set_pad_bind(idx, Some(bind));
                            }
                        }
                        HotkeyPollResult::ClearBind => {
                            if let Some(idx) = self.capturing_bind_pad.take() {
                                self.soundpad.set_pad_bind(idx, None);
                            }
                        }
                        HotkeyPollResult::CancelCapture => {
                            self.capturing_bind_pad = None;
                        }
                        HotkeyPollResult::Triggers(indices) => {
                            for idx in indices {
                                self.trigger_pad_playback(idx);
                            }
                        }
                    }
                }

                self.audio_engine.set_params(self.build_live_audio_params());

                let snap = self.audio_engine.telemetry();
                self.live_stream_running = snap.live_active;
                self.vb_stream_running = snap.vb_out_active;
                self.monitor_stream_running = snap.monitor_out_active;
                self.vad_prob = snap.vad_prob;
                self.active_mic_label = snap.active_input_name;
                self.last_audio_err = snap.last_error;
                self.audio_cfg.sample_rate = snap.sample_rate;
                self.audio_cfg.channels = snap.channels;

                if snap.inventory_rev != self.synced_inv_rev {
                    let inv = self.audio_engine.inventory();
                    self.mixer.sync_wasapi_devices(
                        inv.inputs,
                        inv.default_input_idx,
                        inv.virtual_outputs,
                        inv.vb_cable_installed,
                    );
                    self.output_eq
                        .sync_wasapi_outputs(inv.outputs, inv.default_output_idx);
                    self.synced_inv_rev = snap.inventory_rev;
                }

                let live_engine =
                    self.live_mic_mode && (snap.live_active || snap.monitor_out_active);
                let sp_energy = if live_engine {
                    self.soundpad
                        .sync_live(&snap.soundpad.playing, &snap.soundpad.progress_sec);
                    snap.soundpad.bus_level
                } else {
                    self.soundpad.step_mock(dt, self.elapsed_sec)
                };

                if self.live_mic_mode && snap.live_active {
                    self.mock.step_live(
                        dt,
                        snap.input_db,
                        snap.peak_db,
                        &snap.spectrum,
                        snap.instant_sample,
                        snap.gate_open,
                        snap.hard_clipping,
                        snap.denoise_reduction_db,
                        &mut self.looper,
                    );
                    self.looper = match snap.looper_mode {
                        LooperMode::Idle => LooperState::Idle,
                        LooperMode::Recording => LooperState::Recording {
                            elapsed_sec: snap.looper_elapsed_sec,
                        },
                        LooperMode::Playing => LooperState::Playing {
                            elapsed_sec: snap.looper_elapsed_sec,
                            duration_sec: snap.looper_duration_sec.max(0.1_f32),
                        },
                    };
                    self.output_eq.spectrum = snap.output_spectrum;
                } else {
                    self.mock.step(
                        dt,
                        &self.mic,
                        &self.voice_fx,
                        self.drive_mode,
                        self.bypass,
                        &mut self.looper,
                    );
                    self.output_eq.step_mock_spectrum(self.elapsed_sec, self.bypass);
                }

                let mic_norm = ((self.mock.input_db + 60.0_f32) / 60.0_f32).clamp(0.0_f32, 1.0_f32);
                self.mixer.step_meters(
                    dt,
                    self.elapsed_sec,
                    if self.mock.gate_open {
                        mic_norm
                    } else {
                        mic_norm * 0.25_f32
                    },
                    sp_energy,
                    &snap.aux_levels[..snap.aux_count.min(MAX_AUX_CHANNELS)],
                    live_engine,
                    self.drive_mode.is_overdrive(),
                    self.bypass,
                );

                let red_now = self.effective_red_alert();
                if red_now != self.red_bg_cached {
                    if red_now {
                        self.shake_impulse.trigger_with_cooldown();
                    }
                    self.red_bg_cached = red_now;
                    self.bg_cache.clear();
                }
                self.shake_offset = self.shake_impulse.offset();

                if tray_tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tray_tasks)
                }
            }
            Message::WindowIdResolved(id) => {
                if id.is_some() {
                    self.window_id = id;
                }
                Task::none()
            }
            Message::HideToTray => {
                self.capturing_bind_pad = None;
                let has_tray = self.tray.is_some();
                if let Some(id) = self.window_id {
                    if has_tray {
                        iced::window::change_mode(id, iced::window::Mode::Hidden)
                    } else {
                        iced::window::minimize(id, true)
                    }
                } else {
                    iced::window::get_latest().then(move |id| match id {
                        Some(id) if has_tray => {
                            iced::window::change_mode(id, iced::window::Mode::Hidden)
                        }
                        Some(id) => iced::window::minimize(id, true),
                        None => Task::none(),
                    })
                }
            }
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                self.capturing_bind_pad = None;
                Task::none()
            }
            Message::ToggleLanguage => {
                self.lang = self.lang.toggle();
                profiles::save_meta(&self.active_profile, self.lang);
                Task::none()
            }
            Message::ToggleProMode => {
                self.pro_mode = !self.pro_mode;
                Task::none()
            }
            Message::ToggleLiveSource => {
                self.live_mic_mode = !self.live_mic_mode;
                Task::none()
            }
            Message::AudioRefreshDevices => {
                self.audio_engine.refresh_devices();
                Task::none()
            }
            Message::CheckUpdates => {
                if matches!(self.update_status, UpdateStatus::Checking | UpdateStatus::Downloading) {
                    return Task::none();
                }
                self.update_status = UpdateStatus::Checking;
                Task::perform(async { updater::check_for_update() }, Message::UpdateChecked)
            }
            Message::UpdateChecked(res) => {
                match res {
                    Ok(Some(info)) => {
                        self.set_profile_notice(format!(
                            "{}: {}",
                            self.lang.pick("UPDATE READY", "ДОСТУПНО ОБНОВЛ."),
                            info.version
                        ));
                        self.update_status = UpdateStatus::Available(info);
                    }
                    Ok(None) => {
                        self.set_profile_notice(String::from(
                            self.lang.pick("UP TO DATE", "ПОСЛЕДНЯЯ ВЕРСИЯ"),
                        ));
                        self.update_status = UpdateStatus::UpToDate;
                    }
                    Err(e) => {
                        self.set_profile_notice(format!("UPD: {e}"));
                        self.update_status = UpdateStatus::Error(e);
                    }
                }
                Task::none()
            }
            Message::InstallUpdate => {
                if let UpdateStatus::Available(info) = self.update_status.clone() {
                    self.update_status = UpdateStatus::Downloading;
                    self.set_profile_notice(String::from(
                        self.lang.pick("DOWNLOADING UPDATE...", "СКАЧИВАНИЕ ОБНОВЛЕНИЯ..."),
                    ));
                    return Task::perform(
                        async move {
                            updater::download_and_launch_installer(&info.download_url, &info.version)
                        },
                        Message::UpdateLaunchResult,
                    );
                }
                Task::none()
            }
            Message::UpdateLaunchResult(res) => match res {
                Ok(()) => {
                    profiles::save_meta(&self.active_profile, self.lang);
                    iced::exit()
                }
                Err(e) => {
                    self.set_profile_notice(format!("UPD: {e}"));
                    self.update_status = UpdateStatus::Error(e);
                    Task::none()
                }
            }
            // Profiles
            Message::ProfileSelect(name) => {
                self.creating_profile = false;
                self.capturing_bind_pad = None;
                if name != self.active_profile {
                    self.load_profile_by_name(&name);
                }
                Task::none()
            }
            Message::ProfileSaveCurrent => {
                let data = self.capture_current_profile();
                match profiles::save_profile(&self.active_profile, &data) {
                    Ok(saved_name) => {
                        self.active_profile = saved_name.clone();
                        self.profile_names = profiles::list_profiles();
                        profiles::save_meta(&self.active_profile, self.lang);
                        self.set_profile_notice(format!(
                            "{}: {}",
                            self.lang.pick("SAVED", "СОХРАНЁН"),
                            saved_name
                        ));
                    }
                    Err(e) => self.set_profile_notice(format!("ERR: {e}")),
                }
                Task::none()
            }
            Message::ProfileStartCreate => {
                self.capturing_bind_pad = None;
                self.creating_profile = true;
                self.new_profile_input.clear();
                Task::none()
            }
            Message::ProfileNameInput(s) => {
                self.new_profile_input = s.chars().take(18).collect();
                Task::none()
            }
            Message::ProfileCreateConfirm => {
                let clean = profiles::sanitize_name(&self.new_profile_input);
                if clean.is_empty() {
                    self.creating_profile = false;
                    return Task::none();
                }
                let data = self.capture_current_profile();
                match profiles::save_profile(&clean, &data) {
                    Ok(saved_name) => {
                        self.active_profile = saved_name.clone();
                        self.profile_names = profiles::list_profiles();
                        self.creating_profile = false;
                        self.new_profile_input.clear();
                        profiles::save_meta(&self.active_profile, self.lang);
                        self.set_profile_notice(format!(
                            "{}: {}",
                            self.lang.pick("CREATED", "СОЗДАН"),
                            saved_name
                        ));
                    }
                    Err(e) => self.set_profile_notice(format!("ERR: {e}")),
                }
                Task::none()
            }
            Message::ProfileCreateCancel => {
                self.creating_profile = false;
                self.new_profile_input.clear();
                Task::none()
            }
            Message::ProfileDeleteCurrent => {
                if self.profile_names.len() <= 1 || self.active_profile == "DEFAULT" {
                    self.set_profile_notice(String::from(self.lang.pick(
                        "DEFAULT PROFILE LOCKED",
                        "ПРОФИЛЬ DEFAULT ЗАЩИЩЁН",
                    )));
                    return Task::none();
                }
                let removed = self.active_profile.clone();
                if let Err(e) = profiles::delete_profile(&removed) {
                    self.set_profile_notice(format!("ERR: {e}"));
                    return Task::none();
                }
                self.profile_names = profiles::list_profiles();
                if let Some(next_name) = self.profile_names.first().cloned() {
                    self.load_profile_by_name(&next_name);
                    self.set_profile_notice(format!(
                        "{}: {}",
                        self.lang.pick("DELETED", "УДАЛЁН"),
                        removed
                    ));
                }
                Task::none()
            }
            // Mic / EQ / Dynamics
            Message::SetDriveMode(mode) => {
                let entering_red = mode.is_overdrive() && !self.drive_mode.is_overdrive();
                self.drive_mode = mode;
                if !mode.is_overdrive() && self.mic.master_gain_db > 24.0_f32 {
                    self.mic.master_gain_db = 24.0_f32;
                }
                if entering_red {
                    self.shake_impulse.trigger_forced();
                }
                self.red_bg_cached = self.effective_red_alert();
                self.bg_cache.clear();
                Task::none()
            }
            Message::ToggleOverdrive => {
                let next = self.drive_mode.toggle();
                self.drive_mode = next;
                if next.is_overdrive() {
                    self.shake_impulse.trigger_forced();
                } else if self.mic.master_gain_db > 24.0_f32 {
                    self.mic.master_gain_db = 24.0_f32;
                }
                self.red_bg_cached = self.effective_red_alert();
                self.bg_cache.clear();
                Task::none()
            }
            Message::ToggleBypass => {
                self.bypass = !self.bypass;
                Task::none()
            }
            Message::ToggleGate => {
                self.mic.gate_enabled = !self.mic.gate_enabled;
                Task::none()
            }
            Message::ToggleAiDenoise => {
                self.mic.ai_denoise = !self.mic.ai_denoise;
                Task::none()
            }
            Message::EqBandChanged(band, gain) => {
                if band < self.mic.eq_gains_db.len() {
                    self.mic.eq_gains_db[band] = gain.clamp(-18.0_f32, 18.0_f32);
                }
                Task::none()
            }
            Message::ApplyEqPreset(preset) => {
                self.mic.eq_gains_db = match preset {
                    EqQuickPreset::Flat => [0.0_f32; 10],
                    EqQuickPreset::Broadcast => [
                        -4.0_f32, 3.0_f32, 4.5_f32, -1.5_f32, -2.5_f32, 1.5_f32, 3.5_f32, 4.0_f32,
                        2.5_f32, 3.0_f32,
                    ],
                    EqQuickPreset::BassHeavy => [
                        12.0_f32, 11.0_f32, 8.0_f32, 2.0_f32, -3.0_f32, -2.0_f32, 1.0_f32, 2.5_f32,
                        3.0_f32, 1.5_f32,
                    ],
                };
                Task::none()
            }
            Message::GateThresholdChanged(db) => {
                self.mic.gate_threshold_db = db.clamp(-60.0_f32, -3.0_f32);
                Task::none()
            }
            Message::GateAttackChanged(ms) => {
                self.mic.gate_attack_ms = ms.clamp(1.0_f32, 100.0_f32);
                Task::none()
            }
            Message::GateHoldChanged(ms) => {
                self.mic.gate_hold_ms = ms.clamp(10.0_f32, 500.0_f32);
                Task::none()
            }
            Message::GateReleaseChanged(ms) => {
                self.mic.gate_release_ms = ms.clamp(20.0_f32, 800.0_f32);
                Task::none()
            }
            Message::DeEsserChanged(pct) => {
                self.mic.deesser_amount = pct.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::HighPassChanged(hz) => {
                self.mic.highpass_hz = hz.clamp(20.0_f32, 200.0_f32);
                Task::none()
            }
            Message::MasterGainChanged(db) => {
                let max_db = if self.drive_mode.is_overdrive() {
                    60.0_f32
                } else {
                    24.0_f32
                };
                self.mic.master_gain_db = db.clamp(-24.0_f32, max_db);
                Task::none()
            }
            Message::BassBoostChanged(db) => {
                self.mic.bass_boost_db = db.clamp(0.0_f32, 18.0_f32);
                Task::none()
            }
            Message::DriveChanged(drv) => {
                self.mic.drive_amount = drv.clamp(1.0_f32, 10.0_f32);
                Task::none()
            }
            Message::LooperRecordToggle => {
                if self.live_mic_mode && self.live_stream_running {
                    self.audio_engine.looper_record_toggle();
                } else {
                    self.looper = match self.looper {
                        LooperState::Recording { elapsed_sec } => {
                            let dur = elapsed_sec.clamp(1.0_f32, LooperState::MAX_SECONDS);
                            LooperState::Playing {
                                elapsed_sec: 0.0_f32,
                                duration_sec: dur,
                            }
                        }
                        _ => LooperState::Recording {
                            elapsed_sec: 0.0_f32,
                        },
                    };
                }
                Task::none()
            }
            Message::LooperPlayToggle => {
                if self.live_mic_mode && self.live_stream_running {
                    self.audio_engine.looper_play_toggle();
                } else {
                    self.looper = match self.looper {
                        LooperState::Playing { .. } => LooperState::Idle,
                        LooperState::Recording { elapsed_sec } => LooperState::Playing {
                            elapsed_sec: 0.0_f32,
                            duration_sec: elapsed_sec.max(2.0_f32),
                        },
                        LooperState::Idle => LooperState::Playing {
                            elapsed_sec: 0.0_f32,
                            duration_sec: 6.0_f32,
                        },
                    };
                }
                Task::none()
            }
            Message::LooperStop => {
                if self.live_mic_mode && self.live_stream_running {
                    self.audio_engine.looper_stop();
                }
                self.looper = LooperState::Idle;
                Task::none()
            }
            // Voice FX
            Message::VoicePitchChanged(v) => {
                self.voice_fx.pitch_semitones = v.clamp(-12.0_f32, 12.0_f32);
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceFormantChanged(v) => {
                self.voice_fx.formant_shift = v.clamp(-12.0_f32, 12.0_f32);
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceDryWetChanged(v) => {
                self.voice_fx.dry_wet_pct = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceApplyPreset(preset) => {
                self.voice_fx.apply_preset(preset);
                Task::none()
            }
            Message::VoiceToggleRingMod => {
                self.voice_fx.ring_mod_enabled = !self.voice_fx.ring_mod_enabled;
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceRingMixChanged(v) => {
                self.voice_fx.ring_mod_mix = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceRingHzChanged(v) => {
                self.voice_fx.ring_mod_hz = v.clamp(30.0_f32, 1200.0_f32);
                Task::none()
            }
            Message::VoiceToggleVocoder => {
                self.voice_fx.vocoder_enabled = !self.voice_fx.vocoder_enabled;
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceVocoderMixChanged(v) => {
                self.voice_fx.vocoder_mix = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceVocoderBandsChanged(v) => {
                self.voice_fx.vocoder_bands = v.clamp(8.0_f32, 32.0_f32);
                Task::none()
            }
            Message::VoiceToggleRadio => {
                self.voice_fx.radio_enabled = !self.voice_fx.radio_enabled;
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceRadioDriveChanged(v) => {
                self.voice_fx.radio_drive = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceRadioStaticChanged(v) => {
                self.voice_fx.radio_static = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceToggleAnonymizer => {
                self.voice_fx.anonymizer_enabled = !self.voice_fx.anonymizer_enabled;
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceAnonDepthChanged(v) => {
                self.voice_fx.anonymizer_depth = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceAnonJitterChanged(v) => {
                self.voice_fx.anonymizer_jitter = v.clamp(0.0_f32, 100.0_f32);
                Task::none()
            }
            Message::VoiceToggleBitcrush => {
                self.voice_fx.bitcrush_enabled = !self.voice_fx.bitcrush_enabled;
                self.voice_fx.active_preset = None;
                Task::none()
            }
            Message::VoiceBitcrushBitsChanged(v) => {
                self.voice_fx.bitcrush_bits = v.clamp(2.0_f32, 16.0_f32);
                Task::none()
            }
            Message::VoiceBitcrushDownsampleChanged(v) => {
                self.voice_fx.bitcrush_downsample = v.clamp(1.0_f32, 16.0_f32);
                Task::none()
            }
            // Mixer
            Message::MixerAddChannel => {
                self.mixer.add_channel();
                Task::none()
            }
            Message::MixerRemoveChannel(id) => {
                self.mixer.remove_channel(id);
                Task::none()
            }
            Message::MixerCycleDevice(id) => {
                if let Some(new_idx) = self.mixer.cycle_channel_device(id) {
                    if id == 1 {
                        self.audio_engine.select_input(new_idx);
                    }
                }
                Task::none()
            }
            Message::MixerGainChanged(id, db) => {
                if let Some(ch) = self.mixer.channels.iter_mut().find(|c| c.id == id) {
                    ch.gain_db = db.clamp(-24.0_f32, 24.0_f32);
                }
                Task::none()
            }
            Message::MixerPanChanged(id, pan) => {
                if let Some(ch) = self.mixer.channels.iter_mut().find(|c| c.id == id) {
                    ch.pan = pan.clamp(-1.0_f32, 1.0_f32);
                }
                Task::none()
            }
            Message::MixerToggleMute(id) => {
                if let Some(ch) = self.mixer.channels.iter_mut().find(|c| c.id == id) {
                    ch.muted = !ch.muted;
                }
                Task::none()
            }
            Message::MixerToggleSolo(id) => {
                if let Some(ch) = self.mixer.channels.iter_mut().find(|c| c.id == id) {
                    ch.solo = !ch.solo;
                }
                Task::none()
            }
            Message::MixerToggleFx(id, slot) => {
                if let Some(ch) = self.mixer.channels.iter_mut().find(|c| c.id == id) {
                    match slot {
                        ChannelFxSlot::Eq => ch.fx.eq = !ch.fx.eq,
                        ChannelFxSlot::Gate => ch.fx.gate = !ch.fx.gate,
                        ChannelFxSlot::Comp => ch.fx.comp = !ch.fx.comp,
                        ChannelFxSlot::VoiceFx => ch.fx.voice_fx = !ch.fx.voice_fx,
                    }
                }
                Task::none()
            }
            Message::MixerCycleVirtualOut => {
                self.mixer.cycle_virtual_out();
                self.audio_engine
                    .select_virtual_output(self.mixer.virtual_out_idx);
                Task::none()
            }
            Message::MixerToggleMonitor => {
                self.mixer.monitor_to_headphones = !self.mixer.monitor_to_headphones;
                Task::none()
            }
            // Soundpad
            Message::SoundpadTrigger(idx) => {
                self.capturing_bind_pad = None;
                if idx < self.soundpad.pads.len() {
                    self.soundpad.selected_pad = idx;
                    if self.soundpad.pads[idx].title.is_none() {
                        return pick_soundpad_file(idx);
                    }
                    self.trigger_pad_playback(idx);
                }
                Task::none()
            }
            Message::SoundpadStartBindCapture(idx) => {
                if idx < self.soundpad.pads.len() {
                    self.soundpad.selected_pad = idx;
                    if self.capturing_bind_pad == Some(idx) {
                        self.capturing_bind_pad = None;
                    } else {
                        self.capturing_bind_pad = Some(idx);
                    }
                }
                Task::none()
            }
            Message::SoundpadClearBind(idx) => {
                if self.capturing_bind_pad == Some(idx) {
                    self.capturing_bind_pad = None;
                }
                self.soundpad.set_pad_bind(idx, None);
                Task::none()
            }
            Message::SoundpadStopAll => {
                self.soundpad.stop_all();
                self.audio_engine.soundpad_stop_all();
                Task::none()
            }
            Message::SoundpadToggleRoute => {
                self.soundpad.route_to_mixer = !self.soundpad.route_to_mixer;
                Task::none()
            }
            Message::SoundpadToggleCutSelf => {
                self.soundpad.cut_self = !self.soundpad.cut_self;
                Task::none()
            }
            Message::SoundpadMasterVolumeChanged(v) => {
                self.soundpad.master_volume_pct = v.clamp(0.0_f32, 150.0_f32);
                Task::none()
            }
            Message::SoundpadPadVolumeChanged(idx, v) => {
                if let Some(p) = self.soundpad.pads.get_mut(idx) {
                    p.volume_pct = v.clamp(0.0_f32, 150.0_f32);
                    self.soundpad.selected_pad = idx;
                }
                Task::none()
            }
            Message::SoundpadPadPitchChanged(idx, v) => {
                if let Some(p) = self.soundpad.pads.get_mut(idx) {
                    p.pitch_st = v.clamp(-12.0_f32, 12.0_f32);
                }
                Task::none()
            }
            Message::SoundpadTogglePadLoop(idx) => {
                if let Some(p) = self.soundpad.pads.get_mut(idx) {
                    p.loop_mode = !p.loop_mode;
                }
                Task::none()
            }
            Message::SoundpadPickFile(idx) => {
                self.capturing_bind_pad = None;
                pick_soundpad_file(idx)
            }
            Message::SoundpadFileLoaded(idx, outcome) => {
                if let Some(res) = outcome {
                    match res {
                        Ok((title, ext, path_str, sample)) => {
                            let dur = sample.duration_sec;
                            self.audio_engine.soundpad_load(idx, sample);
                            self.soundpad
                                .set_loaded_sample(idx, title, ext, dur, Some(path_str));
                        }
                        Err(err) => {
                            self.soundpad.last_error = Some(err);
                        }
                    }
                }
                Task::none()
            }
            Message::SoundpadClearPad(idx) => {
                self.soundpad.clear_pad(idx);
                self.audio_engine.soundpad_clear(idx);
                Task::none()
            }
            // Output EQ
            Message::OutputCycleDevice => {
                self.output_eq.cycle_device();
                self.audio_engine.select_output(self.output_eq.device_idx);
                Task::none()
            }
            Message::OutputToggleEnabled => {
                self.output_eq.enabled = !self.output_eq.enabled;
                Task::none()
            }
            Message::OutputEqBandChanged(band, gain) => {
                if band < self.output_eq.eq_gains_db.len() {
                    self.output_eq.eq_gains_db[band] = gain.clamp(-18.0_f32, 18.0_f32);
                }
                Task::none()
            }
            Message::OutputApplyPreset(preset) => {
                self.output_eq.apply_preset(preset);
                Task::none()
            }
            Message::OutputMasterGainChanged(v) => {
                self.output_eq.master_gain_db = v.clamp(-24.0_f32, 12.0_f32);
                Task::none()
            }
            Message::OutputBassBoostChanged(v) => {
                self.output_eq.bass_boost_db = v.clamp(0.0_f32, 18.0_f32);
                Task::none()
            }
            Message::OutputBalanceChanged(v) => {
                self.output_eq.balance = v.clamp(-1.0_f32, 1.0_f32);
                Task::none()
            }
            Message::OutputToggleMono => {
                self.output_eq.mono_sum = !self.output_eq.mono_sum;
                Task::none()
            }
            Message::OutputToggleComp => {
                self.output_eq.compressor_enabled = !self.output_eq.compressor_enabled;
                Task::none()
            }
            Message::OutputCompThresholdChanged(v) => {
                self.output_eq.comp_threshold_db = v.clamp(-40.0_f32, 0.0_f32);
                Task::none()
            }
            Message::OutputCompRatioChanged(v) => {
                self.output_eq.comp_ratio = v.clamp(1.0_f32, 12.0_f32);
                Task::none()
            }
            Message::OutputCompMakeupChanged(v) => {
                self.output_eq.comp_makeup_db = v.clamp(0.0_f32, 12.0_f32);
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let palette = self.active_palette();

        let bg_layer = canvas(OledGrainBackground {
            cache: &self.bg_cache,
            palette,
            seed: 0x0027_C0BA_1727_2026,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        let body = match self.active_tab {
            Tab::MicEq => self.view_tab_mic_eq(palette),
            Tab::VoiceFx => tab_voice_fx::view(
                &self.voice_fx,
                self.drive_mode,
                self.pro_mode,
                self.lang,
                palette,
                self.fonts,
            ),
            Tab::Mixer => tab_mixer::view(
                &self.mixer,
                self.drive_mode,
                self.pro_mode,
                self.lang,
                palette,
                self.fonts,
            ),
            Tab::Soundpad => tab_soundpad::view(
                &self.soundpad,
                self.capturing_bind_pad,
                self.mock.blink_on,
                self.pro_mode,
                self.lang,
                palette,
                self.fonts,
            ),
            Tab::OutputEq => tab_output_eq::view(
                &self.output_eq,
                self.bypass,
                self.pro_mode,
                self.lang,
                palette,
                self.fonts,
            ),
        };

        let shell = column![
            self.view_top_bar(palette),
            h_divider(palette.border_dim),
            self.view_tab_bar(palette),
            h_divider(palette.border_dim),
            self.view_profile_bar(palette),
            h_divider(palette.border_dim),
            scrollable(body).width(Length::Fill).height(Length::Fill),
            h_divider(palette.border_dim),
            self.view_footer(palette),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let shaken_shell: Element<'_, Message> = shake(self.shake_offset, shell).into();

        stack![bg_layer, shaken_shell]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_top_bar(&self, palette: Palette) -> Element<'_, Message> {
        let l = self.lang;

        let brand_block = row![
            text("MONOLITH")
                .font(self.fonts.display)
                .size(28.0_f32)
                .color(palette.fg_primary)
                .wrapping(text::Wrapping::None),
            text("//")
                .font(self.fonts.mono_bold)
                .size(16.0_f32)
                .color(palette.signal_red)
                .wrapping(text::Wrapping::None),
            text("DSP")
                .font(self.fonts.display)
                .size(28.0_f32)
                .color(if palette.overdrive {
                    palette.signal_red
                } else {
                    palette.fg_secondary
                })
                .wrapping(text::Wrapping::None),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let drive_badge = hint(
            if self.drive_mode.is_overdrive() {
                status_badge(
                    l.pick("OVERDRIVE", "ПЕРЕГРУЗ"),
                    BadgeKind::Overdrive,
                    palette,
                    self.fonts,
                    Some(Message::ToggleOverdrive),
                )
            } else {
                status_badge(
                    l.pick("CLEAN", "ЧИСТЫЙ"),
                    BadgeKind::Clean,
                    palette,
                    self.fonts,
                    Some(Message::ToggleOverdrive),
                )
            },
            l.pick(
                "CLEAN: safe limiter & compressor. OVERDRIVE: disables limiter for extreme +60 dB distortion.",
                "ЧИСТЫЙ: защита от хрипа и лимитер. ПЕРЕГРУЗ: снимает лимитер и открывает буст до +60 дБ.",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let gate_badge = hint(
            status_badge(
                if !self.mic.gate_enabled {
                    l.pick("GATE OFF", "ГЕЙТ ВЫКЛ")
                } else if self.mock.gate_open {
                    l.pick("GATE", "ГЕЙТ")
                } else {
                    l.pick("GATED", "ОТСЕЧЁН")
                },
                if !self.mic.gate_enabled {
                    BadgeKind::Muted
                } else if self.mock.gate_open {
                    BadgeKind::Active
                } else {
                    BadgeKind::Muted
                },
                palette,
                self.fonts,
                Some(Message::ToggleGate),
            ),
            l.pick(
                "Noise Gate cuts quiet background noise (keyboard, fans) when you are not speaking.",
                "Шумоподавитель-гейт: глушит микрофон в паузах (клавиатуру, кулеры), пока ты молчишь.",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let bypass_badge = hint(
            status_badge(
                l.pick("BYPASS", "ОБХОД"),
                if self.bypass {
                    BadgeKind::Overdrive
                } else {
                    BadgeKind::Muted
                },
                palette,
                self.fonts,
                Some(Message::ToggleBypass),
            ),
            l.pick(
                "Temporarily disables all processing so you can compare raw vs processed sound.",
                "Временно отключает всю обработку — удобно сравнить сырой звук с обработанным.",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let source_badge = hint(
            status_badge(
                if self.live_mic_mode && self.live_stream_running {
                    l.pick("LIVE MIC", "ЖИВОЙ МИК")
                } else if self.live_mic_mode {
                    l.pick("NO MIC", "НЕТ МИК")
                } else {
                    l.pick("MOCK", "ТЕСТ")
                },
                if self.live_mic_mode && self.live_stream_running {
                    BadgeKind::Active
                } else if self.live_mic_mode {
                    BadgeKind::Overdrive
                } else {
                    BadgeKind::Muted
                },
                palette,
                self.fonts,
                Some(Message::ToggleLiveSource),
            ),
            l.pick(
                "Switch between live Windows WASAPI microphone and synthetic test signal.",
                "Переключение между живым микрофоном Windows (WASAPI) и тестовым сигналом.",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let mut left_row = row![
            brand_block,
            Space::new(Length::Fixed(14.0_f32), Length::Shrink),
            drive_badge,
            gate_badge,
            bypass_badge,
            source_badge,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if self.looper.is_recording() {
            left_row = left_row.push(status_badge(
                l.pick("REC", "ЗАП"),
                if self.mock.blink_on {
                    BadgeKind::Overdrive
                } else {
                    BadgeKind::Muted
                },
                palette,
                self.fonts,
                Some(Message::LooperRecordToggle),
            ));
        }

        let overdrive_btn = hint(
            mech_button(
                l.pick("OVERDRIVE", "ПЕРЕГРУЗ"),
                Some(icons::OVERDRIVE),
                self.drive_mode.is_overdrive(),
                true,
                palette,
                self.fonts,
                Message::ToggleOverdrive,
            ),
            l.pick(
                "Removes safety limiter, unlocks +60 dB gain and hard clipping.",
                "Отключает лимитер, открывает экстремальный буст до +60 дБ и жёсткий перегруз.",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let pro_btn = hint(
            mech_button(
                if self.pro_mode {
                    l.pick("PRO MODE: ON", "ПРО: ВКЛ")
                } else {
                    l.pick("PRO MODE", "ПРО-РЕЖИМ")
                },
                Some(icons::PRO_BOLT),
                self.pro_mode,
                false,
                palette,
                self.fonts,
                Message::ToggleProMode,
            ),
            l.pick(
                "Reveals advanced DSP controls: Attack/Hold/Release, De-Esser, High-Pass and FX fine-tuning.",
                "Открывает тонкие настройки: атака/спад гейта, деэссер, срез низа и скрытые параметры FX.",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let lang_btn = hint(
            mech_button(
                l.code(),
                Some(icons::LANG),
                false,
                false,
                palette,
                self.fonts,
                Message::ToggleLanguage,
            ),
            l.pick(
                "Switch interface language (EN / RU).",
                "Переключить язык интерфейса (EN / RU).",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let tray_btn = hint(
            mech_button(
                l.pick("TRAY", "ТРЕЙ"),
                Some(icons::TRAY),
                false,
                false,
                palette,
                self.fonts,
                Message::HideToTray,
            ),
            l.pick(
                "Hide window to Windows System Tray (audio & VB-Cable keep running in background).",
                "Свернуть в системный трей Windows (аудио и VB-Cable продолжат работать в фоне).",
            ),
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let (upd_label, upd_active, upd_danger, upd_msg, upd_tip) = match &self.update_status {
            UpdateStatus::Idle => (
                format!("v{}", updater::CURRENT_VERSION),
                false,
                false,
                Message::CheckUpdates,
                l.pick("Check for updates on GitHub Releases.", "Проверить обновления на GitHub Releases."),
            ),
            UpdateStatus::Checking => (
                String::from(l.pick("CHK...", "ПРОВ...")),
                false,
                false,
                Message::CheckUpdates,
                l.pick("Checking for updates...", "Проверка обновлений..."),
            ),
            UpdateStatus::UpToDate => (
                format!("v{} OK", updater::CURRENT_VERSION),
                false,
                false,
                Message::CheckUpdates,
                l.pick("You have the latest version.", "Установлена последняя версия."),
            ),
            UpdateStatus::Available(info) => (
                format!("UPD {}", info.version),
                true,
                true,
                Message::InstallUpdate,
                l.pick("New version ready! Click to download & install (profiles preserved).", "Вышла новая версия! Нажми для обновления (профили сохранятся)."),
            ),
            UpdateStatus::Downloading => (
                String::from(l.pick("DL...", "ЗАГР...")),
                true,
                true,
                Message::CheckUpdates,
                l.pick("Downloading installer...", "Скачивание установщика..."),
            ),
            UpdateStatus::Error(_) => (
                String::from(l.pick("UPD ERR", "ОШ. ОБН")),
                false,
                true,
                Message::CheckUpdates,
                l.pick("Update check failed (check repo in updater.rs or internet).", "Ошибка проверки (укажи репо в updater.rs или проверь сеть)."),
            ),
        };
        let upd_btn = hint(
            mech_button(&upd_label, None, upd_active, upd_danger, palette, self.fonts, upd_msg),
            upd_tip,
            HintPos::Bottom,
            palette,
            self.fonts,
        );

        let bar_row = row![
            left_row,
            Space::new(Length::Fill, Length::Shrink),
            overdrive_btn,
            pro_btn,
            upd_btn,
            lang_btn,
            tray_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        container(bar_row)
            .width(Length::Fill)
            .padding(Padding {
                top: 10.0_f32,
                right: 20.0_f32,
                bottom: 10.0_f32,
                left: 20.0_f32,
            })
            .style(move |_theme| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    palette.bg_surface.r,
                    palette.bg_surface.g,
                    palette.bg_surface.b,
                    0.88_f32,
                ))),
                ..container::Style::default()
            })
            .into()
    }

    fn view_tab_bar(&self, palette: Palette) -> Element<'_, Message> {
        let mut tabs_row = row![].spacing(8).align_y(Alignment::Center);

        for tab in Tab::ALL {
            tabs_row = tabs_row.push(tab_button(
                tab.number(),
                tab.label(self.lang),
                tab.icon(),
                self.active_tab == tab,
                palette,
                self.fonts,
                Message::SelectTab(tab),
            ));
        }

        container(tabs_row)
            .width(Length::Fill)
            .padding(Padding {
                top: 8.0_f32,
                right: 20.0_f32,
                bottom: 8.0_f32,
                left: 20.0_f32,
            })
            .into()
    }

    fn view_profile_bar(&self, palette: Palette) -> Element<'_, Message> {
        let l = self.lang;

        let mut list_row = row![
            hint_label(
                l.pick("PROFILES", "ПРОФИЛИ"),
                11.0_f32,
                false,
                palette.fg_muted,
                l.pick(
                    "Save & switch complete setups (EQ, Gate, Voice FX, Output EQ, Soundpad files & binds) stored in %APPDATA%\\MonolithDSP.",
                    "Сохранение и переключение полных профилей (EQ, Гейт, Голос FX, Выход EQ, файлы и бинды Саундпада) в %APPDATA%\\MonolithDSP.",
                ),
                palette,
                self.fonts,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        for name in &self.profile_names {
            let is_active = name == &self.active_profile;
            list_row = list_row.push(mech_button(
                name,
                None,
                is_active,
                false,
                palette,
                self.fonts,
                Message::ProfileSelect(name.clone()),
            ));
        }

        let mut right_row = row![].spacing(6).align_y(Alignment::Center);

        if let Some((notice, _)) = &self.profile_notice {
            right_row = right_row.push(
                text(notice)
                    .font(self.fonts.mono_bold)
                    .size(10.5_f32)
                    .color(if notice.starts_with("ERR") {
                        palette.signal_red
                    } else {
                        palette.fg_primary
                    })
                    .wrapping(text::Wrapping::None),
            );
        }

        if self.creating_profile {
            let input = text_input(
                l.pick("PROFILE NAME...", "ИМЯ ПРОФИЛЯ..."),
                &self.new_profile_input,
            )
            .font(self.fonts.mono_bold)
            .size(12.0_f32)
            .width(Length::Fixed(180.0_f32))
            .padding(Padding {
                top: 6.0_f32,
                right: 10.0_f32,
                bottom: 6.0_f32,
                left: 10.0_f32,
            })
            .on_input(Message::ProfileNameInput)
            .on_submit(Message::ProfileCreateConfirm)
            .style(move |_theme, status| {
                let border_c = match status {
                    text_input::Status::Focused => palette.signal_red,
                    text_input::Status::Hovered => palette.fg_primary,
                    _ => palette.border_dim,
                };
                text_input::Style {
                    background: Background::Color(Color::BLACK),
                    border: Border {
                        color: border_c,
                        width: 1.0_f32,
                        radius: 0.0_f32.into(),
                    },
                    icon: palette.fg_muted,
                    placeholder: palette.fg_muted,
                    value: palette.fg_primary,
                    selection: palette.signal_red_dim,
                }
            });

            right_row = right_row
                .push(input)
                .push(mech_button(
                    l.pick("OK", "ОК"),
                    None,
                    true,
                    false,
                    palette,
                    self.fonts,
                    Message::ProfileCreateConfirm,
                ))
                .push(mech_button(
                    "X",
                    None,
                    false,
                    true,
                    palette,
                    self.fonts,
                    Message::ProfileCreateCancel,
                ));
        } else {
            right_row = right_row
                .push(mech_button(
                    l.pick("SAVE", "СОХР."),
                    None,
                    false,
                    false,
                    palette,
                    self.fonts,
                    Message::ProfileSaveCurrent,
                ))
                .push(mech_button(
                    l.pick("+ NEW", "+ НОВЫЙ"),
                    None,
                    false,
                    false,
                    palette,
                    self.fonts,
                    Message::ProfileStartCreate,
                ));

            if self.profile_names.len() > 1 && self.active_profile != "DEFAULT" {
                right_row = right_row.push(mech_button(
                    l.pick("DEL", "УДАЛ."),
                    None,
                    false,
                    true,
                    palette,
                    self.fonts,
                    Message::ProfileDeleteCurrent,
                ));
            }
        }

        let bar = row![
            scrollable(list_row)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new()
                        .width(3.0_f32)
                        .scroller_width(3.0_f32),
                ))
                .width(Length::Fill),
            Space::new(Length::Fixed(10.0_f32), Length::Shrink),
            right_row,
        ]
        .align_y(Alignment::Center);

        container(bar)
            .width(Length::Fill)
            .padding(Padding {
                top: 6.0_f32,
                right: 20.0_f32,
                bottom: 6.0_f32,
                left: 20.0_f32,
            })
            .style(move |_theme| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    palette.bg_surface.r,
                    palette.bg_surface.g,
                    palette.bg_surface.b,
                    0.75_f32,
                ))),
                ..container::Style::default()
            })
            .into()
    }

    fn view_tab_mic_eq(&self, palette: Palette) -> Element<'_, Message> {
        let l = self.lang;

        let eq_header = row![
            text("01")
                .font(self.fonts.display)
                .size(26.0_f32)
                .color(palette.fg_muted)
                .wrapping(text::Wrapping::None),
            hint_label(
                l.pick("SYMMETRIC DOT-MATRIX EQ", "СИММЕТРИЧНЫЙ РАСТРОВЫЙ EQ"),
                22.0_f32,
                true,
                palette.fg_primary,
                l.pick(
                    "10-band equalizer: boosts or cuts specific frequencies from deep bass (32 Hz) to air (16 kHz).",
                    "10-полосный эквалайзер: усиливает или убавляет нужные частоты — от баса (32 Гц) до верхов (16 кГц).",
                ),
                palette,
                self.fonts,
            ),
            Space::new(Length::Fixed(10.0_f32), Length::Shrink),
            text(l.pick(
                "LMB: DRAW PROFILE // RMB: ZERO BAND",
                "ЛКМ: РИСОВАТЬ ПРОФИЛЬ // ПКМ: СБРОС ПОЛОСЫ",
            ))
            .font(self.fonts.mono)
            .size(10.5_f32)
            .color(palette.fg_muted)
            .wrapping(text::Wrapping::None),
            Space::new(Length::Fill, Length::Shrink),
            mech_button(
                l.pick("FLAT", "СБРОС"),
                Some(icons::RESET),
                false,
                false,
                palette,
                self.fonts,
                Message::ApplyEqPreset(EqQuickPreset::Flat),
            ),
            mech_button(
                l.pick("BROADCAST", "ЭФИР"),
                None,
                false,
                false,
                palette,
                self.fonts,
                Message::ApplyEqPreset(EqQuickPreset::Broadcast),
            ),
            mech_button(
                l.pick("BASS", "БАС"),
                None,
                false,
                self.drive_mode.is_overdrive(),
                palette,
                self.fonts,
                Message::ApplyEqPreset(EqQuickPreset::BassHeavy),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let eq_canvas = canvas(DotMatrixEq {
            gains_db: self.mic.eq_gains_db,
            spectrum: self.mock.spectrum,
            gate_open: self.mock.gate_open,
            overdrive: self.drive_mode.is_overdrive(),
            bypass: self.bypass,
            lang: l,
            palette,
            fonts: self.fonts,
            on_band_change: Box::new(Message::EqBandChanged),
        })
        .width(Length::Fill)
        .height(Length::Fixed(255.0_f32));

        let eq_card = self.panel_frame(
            column![eq_header, eq_canvas].spacing(10).into(),
            palette,
            self.drive_mode.is_overdrive(),
        );

        let gate_header = row![
            hint_label(
                l.pick(
                    "NOISE GATE // ACTIVATION THRESHOLD",
                    "ШУМОПОДАВИТЕЛЬ // ПОРОГ АКТИВАЦИИ",
                ),
                12.0_f32,
                false,
                palette.fg_primary,
                l.pick(
                    "Drag the white marker: any sound quieter than this line is muted automatically (3 dB hysteresis).",
                    "Двигай белый бегунок: всё тише отсекается (гистерезис 3 дБ, совпадает со шкалой 1:1).",
                ),
                palette,
                self.fonts,
            ),
            Space::new(Length::Fixed(12.0_f32), Length::Shrink),
            status_badge(
                if !self.mic.gate_enabled {
                    l.pick("OFF", "ВЫКЛ")
                } else if self.mock.gate_open {
                    l.pick("OPEN", "ОТКРЫТ")
                } else {
                    l.pick("CUT", "ОТСЕЧЁН")
                },
                if !self.mic.gate_enabled {
                    BadgeKind::Muted
                } else if self.mock.gate_open {
                    BadgeKind::Active
                } else {
                    BadgeKind::Muted
                },
                palette,
                self.fonts,
                Some(Message::ToggleGate),
            ),
            Space::new(Length::Fill, Length::Shrink),
            text(format!(
                "{} {:+.1} dB  //  {} {:.1} dB",
                l.pick("IN", "ВХОД"),
                self.mock.input_db,
                l.pick("THRESH", "ПОРОГ"),
                self.mic.gate_threshold_db
            ))
            .font(self.fonts.mono_bold)
            .size(11.5_f32)
            .color(if self.mock.gate_open {
                palette.fg_primary
            } else {
                palette.fg_muted
            })
            .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let gate_bar = canvas(NoiseGateBar {
            threshold_db: self.mic.gate_threshold_db,
            level_db: self.mock.input_db,
            peak_db: self.mock.peak_db,
            enabled: self.mic.gate_enabled,
            gate_open: self.mock.gate_open,
            overdrive: self.drive_mode.is_overdrive(),
            palette,
            fonts: self.fonts,
            on_threshold_change: Box::new(Message::GateThresholdChanged),
        })
        .width(Length::Fill)
        .height(Length::Fixed(56.0_f32));

        let mut gate_col = column![gate_header, gate_bar].spacing(8);

        if self.pro_mode {
            let ms_unit = l.pick("ms", "мс");
            let hz_unit = l.pick("Hz", "Гц");
            let pro_sliders = row![
                tension_slider_hint(
                    l.pick("ATTACK", "АТАКА"),
                    format!("{:.0} {}", self.mic.gate_attack_ms, ms_unit),
                    self.mic.gate_attack_ms,
                    1.0_f32,
                    100.0_f32,
                    false,
                    Some(l.pick(
                        "How fast the mic opens when you start talking (smaller = snappier).",
                        "Скорость открытия микрофона в начале слова (меньше — быстрее, не режет первые буквы).",
                    )),
                    palette,
                    self.fonts,
                    Message::GateAttackChanged,
                ),
                tension_slider_hint(
                    l.pick("HOLD", "УДЕРЖ."),
                    format!("{:.0} {}", self.mic.gate_hold_ms, ms_unit),
                    self.mic.gate_hold_ms,
                    10.0_f32,
                    500.0_f32,
                    false,
                    Some(l.pick(
                        "How long the mic stays open after your voice drops below threshold.",
                        "Сколько микрофон остаётся открытым после паузы, чтобы не обрывать концы фраз.",
                    )),
                    palette,
                    self.fonts,
                    Message::GateHoldChanged,
                ),
                tension_slider_hint(
                    l.pick("RELEASE", "СПАД"),
                    format!("{:.0} {}", self.mic.gate_release_ms, ms_unit),
                    self.mic.gate_release_ms,
                    20.0_f32,
                    800.0_f32,
                    false,
                    Some(l.pick(
                        "Fade-out time as the gate closes (higher = smoother silence transition).",
                        "Плавность затухания при закрытии гейта (выше — мягче переход в тишину).",
                    )),
                    palette,
                    self.fonts,
                    Message::GateReleaseChanged,
                ),
                tension_slider_hint(
                    l.pick("DE-ESSER S/SH", "ДЕЭССЕР С/Ш"),
                    format!("{:.0}%", self.mic.deesser_amount),
                    self.mic.deesser_amount,
                    0.0_f32,
                    100.0_f32,
                    false,
                    Some(l.pick(
                        "Tames harsh piercing 'S' and 'SH' hissing sounds around 5–8 kHz.",
                        "Смягчает резкие свистящие и шипящие «с/ш/щ» на 5–8 кГц.",
                    )),
                    palette,
                    self.fonts,
                    Message::DeEsserChanged,
                ),
                tension_slider_hint(
                    l.pick("HIGH-PASS P/B", "СРЕЗ НИЗА П/Б"),
                    format!("{:.0} {}", self.mic.highpass_hz, hz_unit),
                    self.mic.highpass_hz,
                    20.0_f32,
                    200.0_f32,
                    false,
                    Some(l.pick(
                        "Cuts low rumble, desk bumps and explosive 'P/B' pops BEFORE the gate detector.",
                        "Режет гул стола и взрывные «п/б» ДО детектора гейта — удары по столу реже открывают микрофон.",
                    )),
                    palette,
                    self.fonts,
                    Message::HighPassChanged,
                ),
            ]
            .spacing(16)
            .width(Length::Fill);

            gate_col = gate_col
                .push(h_divider(palette.border_dim))
                .push(pro_sliders);
        }

        let gate_card = self.panel_frame(gate_col.into(), palette, false);

        let max_gain = if self.drive_mode.is_overdrive() {
            60.0_f32
        } else {
            24.0_f32
        };

        let gain_card = self.panel_frame(
            column![
                row![
                    hint_label(
                        l.pick("GAIN & DYNAMICS", "УСИЛЕНИЕ И ДИНАМИКА"),
                        20.0_f32,
                        true,
                        palette.fg_primary,
                        l.pick(
                            "Controls overall volume, bass weight and whether the protective limiter is engaged.",
                            "Общая громкость, плотность баса и выбор между чистым лимитером и перегрузом.",
                        ),
                        palette,
                        self.fonts,
                    ),
                    Space::new(Length::Fill, Length::Shrink),
                    text(if self.drive_mode.is_overdrive() {
                        l.pick("LIMITER OFF", "ЛИМИТЕР ВЫКЛ")
                    } else {
                        l.pick("COMP + LIMITER", "КОМП + ЛИМИТЕР")
                    })
                    .font(self.fonts.mono_bold)
                    .size(10.5_f32)
                    .color(if self.drive_mode.is_overdrive() {
                        palette.signal_red
                    } else {
                        palette.fg_muted
                    })
                    .wrapping(text::Wrapping::None),
                ]
                .align_y(Alignment::Center),
                tension_slider_hint(
                    l.pick("MASTER GAIN", "ГЛАВНАЯ ГРОМКОСТЬ"),
                    format!("{:+.1} dB", self.mic.master_gain_db),
                    self.mic.master_gain_db,
                    -24.0_f32,
                    max_gain,
                    self.drive_mode.is_overdrive() && self.mic.master_gain_db > 24.0_f32,
                    Some(l.pick(
                        "Output volume boost: up to +24 dB in CLEAN, up to +60 dB in OVERDRIVE.",
                        "Усиление сигнала: до +24 дБ в чистом режиме, до +60 дБ в перегрузе.",
                    )),
                    palette,
                    self.fonts,
                    Message::MasterGainChanged,
                ),
                tension_slider_hint(
                    l.pick("BASS BOOST", "УСИЛЕНИЕ БАСА"),
                    format!("+{:.1} dB", self.mic.bass_boost_db),
                    self.mic.bass_boost_db,
                    0.0_f32,
                    18.0_f32,
                    self.drive_mode.is_overdrive() && self.mic.bass_boost_db > 10.0_f32,
                    Some(l.pick(
                        "Adds low-end warmth and punch (low-shelf 110 Hz) to make voice deeper.",
                        "Поднимает низкие частоты (шельф 110 Гц), делая голос глубже и плотнее.",
                    )),
                    palette,
                    self.fonts,
                    Message::BassBoostChanged,
                ),
                h_divider(palette.border_dim),
                row![
                    mech_button(
                        l.pick("[ CLEAN. ]", "[ ЧИСТЫЙ. ]"),
                        None,
                        !self.drive_mode.is_overdrive(),
                        false,
                        palette,
                        self.fonts,
                        Message::SetDriveMode(DriveMode::Clean),
                    ),
                    mech_button(
                        l.pick("[ OVERDRIVE. ]", "[ ПЕРЕГРУЗ. ]"),
                        Some(icons::OVERDRIVE),
                        self.drive_mode.is_overdrive(),
                        true,
                        palette,
                        self.fonts,
                        Message::SetDriveMode(DriveMode::Overdrive),
                    ),
                ]
                .spacing(10),
            ]
            .spacing(12)
            .into(),
            palette,
            self.drive_mode.is_overdrive(),
        );

        let drive_card = self.panel_frame(
            column![
                row![
                    hint_label(
                        l.pick("WAVESHAPER // DRIVE", "КРИВАЯ // ДРАЙВ"),
                        20.0_f32,
                        true,
                        palette.fg_primary,
                        l.pick(
                            "Shows how loud peaks are bent: gentle curve = warm saturation, flat top = harsh clipping.",
                            "Показывает искажение пиков: плавный изгиб — тёплое насыщение, плоский верх — жёсткий перегруз.",
                        ),
                        palette,
                        self.fonts,
                    ),
                    Space::new(Length::Fill, Length::Shrink),
                    text(format!("{} {:.1}x", l.pick("DRIVE", "ДРАЙВ"), self.mic.drive_amount))
                        .font(self.fonts.display)
                        .size(20.0_f32)
                        .color(if self.drive_mode.is_overdrive() {
                            palette.signal_red
                        } else {
                            palette.fg_primary
                        })
                        .wrapping(text::Wrapping::None),
                ]
                .align_y(Alignment::Center),
                canvas(DriveCurveCanvas {
                    drive: self.mic.drive_amount,
                    mode: self.drive_mode,
                    instant_sample: self.mock.instant_sample,
                    lang: l,
                    palette,
                    fonts: self.fonts,
                })
                .width(Length::Fill)
                .height(Length::Fixed(132.0_f32)),
                tension_slider_hint(
                    l.pick("SATURATION", "НАСЫЩЕНИЕ"),
                    format!("{:.1}x", self.mic.drive_amount),
                    self.mic.drive_amount,
                    1.0_f32,
                    10.0_f32,
                    self.drive_mode.is_overdrive(),
                    Some(l.pick(
                        "Pushes signal harder into the waveshaper curve for grit and harmonic crunch.",
                        "Степень насыщения сигнала: чем выше, тем плотнее гармоники и сильнее перегруз.",
                    )),
                    palette,
                    self.fonts,
                    Message::DriveChanged,
                ),
            ]
            .spacing(10)
            .into(),
            palette,
            self.drive_mode.is_overdrive(),
        );

        let denoise_density = if self.mic.ai_denoise && !self.bypass {
            (0.14_f32 + self.mock.denoise_reduction_db / 28.0_f32).clamp(0.14_f32, 0.94_f32)
        } else {
            0.06_f32
        };

        let denoise_meter = canvas(BayerSwatch {
            density: denoise_density,
            bg: palette.bg_base,
            dot: if self.mic.ai_denoise && !self.bypass {
                if self.vad_prob > 0.65_f32 {
                    Color::WHITE
                } else {
                    palette.fg_secondary
                }
            } else {
                palette.fg_muted
            },
            border: palette.border_dim,
        })
        .width(Length::Fill)
        .height(Length::Fixed(20.0_f32));

        let denoise_readout = if self.mic.ai_denoise && !self.bypass {
            if self.pro_mode {
                format!(
                    "-{:.1} dB // VAD {:.0}%",
                    self.mock.denoise_reduction_db,
                    self.vad_prob * 100.0_f32
                )
            } else {
                format!("-{:.1} dB", self.mock.denoise_reduction_db)
            }
        } else {
            String::from(l.pick("OFF", "ВЫКЛ"))
        };

        let sec_unit = l.pick("s", "с");
        let (looper_status, looper_time) = match self.looper {
            LooperState::Idle => (
                l.pick("READY", "ГОТОВ"),
                format!("00.0{u} / 10.0{u}", u = sec_unit),
            ),
            LooperState::Recording { elapsed_sec } => (
                l.pick("REC", "ЗАП"),
                format!("{:04.1}{u} / 10.0{u}", elapsed_sec, u = sec_unit),
            ),
            LooperState::Playing {
                elapsed_sec,
                duration_sec,
            } => (
                l.pick("LOOPING", "ПОВТОР"),
                format!("{:04.1}{u} / {:04.1}{u}", elapsed_sec, duration_sec, u = sec_unit),
            ),
        };

        let rec_badge_kind = if self.looper.is_recording() {
            if self.mock.blink_on {
                BadgeKind::Overdrive
            } else {
                BadgeKind::Muted
            }
        } else if self.looper.is_playing() {
            BadgeKind::Active
        } else {
            BadgeKind::Muted
        };

        let util_card = self.panel_frame(
            column![
                row![
                    hint_label(
                        l.pick("AI DENOISE (RNNOISE)", "ИИ-ШУМОДАВ (RNNOISE)"),
                        20.0_f32,
                        true,
                        palette.fg_primary,
                        l.pick(
                            "Live RNNoise neural suppressor + VAD gate: removes keyboard clicks, fan hum and desk knocks.",
                            "Живой нейросетевой шумодав RNNoise + VAD: убирает клики клавы, гул кулеров и стук в паузах.",
                        ),
                        palette,
                        self.fonts,
                    ),
                    Space::new(Length::Fill, Length::Shrink),
                    text(denoise_readout)
                        .font(self.fonts.mono_bold)
                        .size(11.0_f32)
                        .color(if self.mic.ai_denoise && !self.bypass {
                            palette.fg_primary
                        } else {
                            palette.fg_muted
                        })
                        .wrapping(text::Wrapping::None),
                ]
                .align_y(Alignment::Center),
                row![
                    mech_button(
                        if self.mic.ai_denoise {
                            l.pick("DENOISE: ON", "ШУМОДАВ: ВКЛ")
                        } else {
                            l.pick("DENOISE: OFF", "ШУМОДАВ: ВЫКЛ")
                        },
                        Some(icons::DENOISE),
                        self.mic.ai_denoise,
                        false,
                        palette,
                        self.fonts,
                        Message::ToggleAiDenoise,
                    ),
                    denoise_meter,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                h_divider(palette.border_dim),
                row![
                    hint_label(
                        l.pick("MIC LOOPER", "ЛУПЕР МИКР."),
                        20.0_f32,
                        true,
                        palette.fg_primary,
                        l.pick(
                            "Records raw mic audio up to 10 sec and loops it through RNNoise + DSP + Voice FX.",
                            "Пишет сырой микрофон до 10 сек и гоняет его через RNNoise + DSP + Голос FX.",
                        ),
                        palette,
                        self.fonts,
                    ),
                    Space::new(Length::Fixed(8.0_f32), Length::Shrink),
                    status_badge(looper_status, rec_badge_kind, palette, self.fonts, None),
                    Space::new(Length::Fill, Length::Shrink),
                    text(looper_time)
                        .font(self.fonts.mono_bold)
                        .size(11.0_f32)
                        .color(palette.fg_secondary)
                        .wrapping(text::Wrapping::None),
                ]
                .align_y(Alignment::Center),
                row![
                    mech_button(
                        if self.looper.is_recording() {
                            l.pick("STOP REC", "СТОП ЗАП")
                        } else {
                            l.pick("REC", "ЗАПИСЬ")
                        },
                        Some(icons::REC_DOT),
                        self.looper.is_recording(),
                        true,
                        palette,
                        self.fonts,
                        Message::LooperRecordToggle,
                    ),
                    mech_button(
                        if self.looper.is_playing() {
                            l.pick("PAUSE", "ПАУЗА")
                        } else {
                            l.pick("LOOP", "ПОВТОР")
                        },
                        Some(icons::PLAY),
                        self.looper.is_playing(),
                        false,
                        palette,
                        self.fonts,
                        Message::LooperPlayToggle,
                    ),
                    mech_button(
                        l.pick("STOP", "СТОП"),
                        Some(icons::STOP),
                        false,
                        false,
                        palette,
                        self.fonts,
                        Message::LooperStop,
                    ),
                    Space::new(Length::Fill, Length::Shrink),
                    hint(
                        mech_button(
                            if self.mixer.monitor_to_headphones {
                                l.pick("MON: ON", "СЛУХ: ВКЛ")
                            } else {
                                l.pick("MON: OFF", "СЛУХ: ВЫКЛ")
                            },
                            Some(icons::OUTPUT_EQ),
                            self.mixer.monitor_to_headphones,
                            false,
                            palette,
                            self.fonts,
                            Message::MixerToggleMonitor,
                        ),
                        l.pick(
                            "Live self-monitoring in headphones (Looper playback is always audible automatically).",
                            "Живая прослушка микрофона в наушниках (Лупер слышно автоматически и без этой кнопки).",
                        ),
                        HintPos::Top,
                        palette,
                        self.fonts,
                    ),
                ]
                .spacing(6),
            ]
            .spacing(10)
            .into(),
            palette,
            self.looper.is_recording(),
        );

        let bottom_deck = row![
            container(gain_card).width(Length::FillPortion(4)),
            container(drive_card).width(Length::FillPortion(4)),
            container(util_card).width(Length::FillPortion(4)),
        ]
        .spacing(14)
        .width(Length::Fill);

        container(
            column![eq_card, gate_card, bottom_deck]
                .spacing(14)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding(Padding::new(18.0_f32))
        .into()
    }

    fn panel_frame<'a>(
        &self,
        content: Element<'a, Message>,
        palette: Palette,
        accent_border: bool,
    ) -> Element<'a, Message> {
        container(content)
            .width(Length::Fill)
            .padding(Padding::new(14.0_f32))
            .style(move |_theme| container::Style {
                background: Some(Background::Color(palette.bg_surface)),
                border: Border {
                    color: if accent_border {
                        palette.signal_red
                    } else {
                        palette.border_dim
                    },
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(palette.fg_primary),
            })
            .into()
    }

    fn view_footer(&self, palette: Palette) -> Element<'_, Message> {
        let l = self.lang;
        let engine_mode = if self.live_mic_mode && self.live_stream_running {
            "WASAPI LIVE"
        } else {
            "MOCK"
        };
        let status_info = if let Some(err) = &self.last_audio_err {
            format!("ERR: {err}")
        } else if self.mock.hard_clipping {
            String::from(l.pick("CLIPPING!", "КЛИППИНГ!"))
        } else {
            format!("MIC: {}", self.active_mic_label)
        };

        let footer = row![
            text(format!(
                "{}: {} // {}HZ / {}CH",
                l.pick("ENGINE", "ДВИЖОК"),
                engine_mode,
                self.audio_cfg.sample_rate,
                self.audio_cfg.channels
            ))
            .font(self.fonts.mono)
            .size(11.0_f32)
            .color(palette.fg_muted)
            .wrapping(text::Wrapping::None),
            v_divider(palette.border_dim),
            text(format!(
                "VB-OUT: {}",
                if self.vb_stream_running { "LIVE" } else { "OFF" }
            ))
            .font(self.fonts.mono_bold)
            .size(11.0_f32)
            .color(if self.vb_stream_running {
                palette.fg_primary
            } else {
                palette.signal_red
            })
            .wrapping(text::Wrapping::None),
            v_divider(palette.border_dim),
            text(format!(
                "TRAY: {}",
                if self.tray.is_some() { "OK" } else { "OFF" }
            ))
            .font(self.fonts.mono)
            .size(11.0_f32)
            .color(palette.fg_secondary)
            .wrapping(text::Wrapping::None),
            v_divider(palette.border_dim),
            text(status_info)
                .font(self.fonts.mono_bold)
                .size(11.0_f32)
                .color(if self.mock.hard_clipping || self.last_audio_err.is_some() {
                    palette.signal_red
                } else {
                    palette.fg_secondary
                })
                .wrapping(text::Wrapping::None),
            Space::new(Length::Fill, Length::Shrink),
            text(format!("CFG: {}", self.active_profile))
                .font(self.fonts.mono_bold)
                .size(11.0_f32)
                .color(palette.fg_secondary)
                .wrapping(text::Wrapping::None),
            v_divider(palette.border_dim),
            text(if self.pro_mode {
                l.pick("MODE: PRO", "РЕЖИМ: ПРО")
            } else {
                l.pick("MODE: STANDARD", "РЕЖИМ: БАЗОВЫЙ")
            })
            .font(self.fonts.mono_bold)
            .size(11.0_f32)
            .color(if self.pro_mode {
                palette.fg_primary
            } else {
                palette.fg_muted
            })
            .wrapping(text::Wrapping::None),
        ]
        .spacing(14)
        .height(Length::Fixed(18.0_f32))
        .align_y(Alignment::Center);

        container(footer)
            .width(Length::Fill)
            .padding(Padding {
                top: 8.0_f32,
                right: 20.0_f32,
                bottom: 8.0_f32,
                left: 20.0_f32,
            })
            .style(move |_theme| container::Style {
                background: Some(Background::Color(palette.bg_surface)),
                ..container::Style::default()
            })
            .into()
    }
}

fn load_font_if_exists(rel_path: &str) -> Option<Vec<u8>> {
    let p = Path::new(rel_path);
    if p.exists() {
        std::fs::read(p).ok()
    } else {
        None
    }
}

fn main() -> iced::Result {
    let oswald_bytes: Option<Cow<'static, [u8]>> = embedded_fonts::OSWALD_BOLD
        .map(Cow::Borrowed)
        .or_else(|| load_font_if_exists("assets/fonts/Oswald-Bold.ttf").map(Cow::Owned));
    let jb_reg_bytes: Option<Cow<'static, [u8]>> = embedded_fonts::JB_REG
        .map(Cow::Borrowed)
        .or_else(|| load_font_if_exists("assets/fonts/JetBrainsMono-Regular.ttf").map(Cow::Owned));
    let jb_bold_bytes: Option<Cow<'static, [u8]>> = embedded_fonts::JB_BOLD
        .map(Cow::Borrowed)
        .or_else(|| load_font_if_exists("assets/fonts/JetBrainsMono-Bold.ttf").map(Cow::Owned));

    let fonts = UiFonts::resolve(oswald_bytes.is_some(), jb_reg_bytes.is_some());
    let win_icon = iced::window::icon::from_rgba(tray::build_oled_rgba(), 32, 32).ok();

    let mut app = iced::application(App::title, App::update, App::view)
        .subscription(App::subscription)
        .theme(App::theme)
        .window(iced::window::Settings {
            size: Size::new(1440.0_f32, 920.0_f32),
            min_size: Some(Size::new(1120.0_f32, 740.0_f32)),
            icon: win_icon,
            ..iced::window::Settings::default()
        });

    if let Some(bytes) = oswald_bytes {
        app = app.font(bytes);
    }
    if let Some(bytes) = jb_reg_bytes {
        app = app.font(bytes);
    }
    if let Some(bytes) = jb_bold_bytes {
        app = app.font(bytes);
    }

    app.run_with(move || App::new(fonts))
}