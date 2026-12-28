use iced::widget::{button, canvas, column, container, row, stack, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use monolith_dsp::{DriveMode, VoiceFxParams, VoiceFxPreset};
use monolith_ui::dither::BayerBanner;
use monolith_ui::dither_knob::dither_knob;
use monolith_ui::i18n::Lang;
use monolith_ui::icons;
use monolith_ui::tension_slider::tension_slider_hint;
use monolith_ui::theme::{Palette, UiFonts};
use monolith_ui::widgets::{h_divider, hint_label, mech_button, status_badge, BadgeKind};

use crate::Message;

pub fn view<'a>(
    fx: &VoiceFxParams,
    drive_mode: DriveMode,
    pro_mode: bool,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let active_mods = fx.active_module_count();

    let knobs_header = column![
        row![
            text("02")
                .font(fonts.display)
                .size(26.0_f32)
                .color(palette.fg_muted)
                .wrapping(text::Wrapping::None),
            text(lang.pick("TIMBRE & ANONYMIZER", "ТЕМБР И АНОНИМАЙЗЕР"))
                .font(fonts.display)
                .size(22.0_f32)
                .color(palette.fg_primary)
                .wrapping(text::Wrapping::None),
            Space::new(Length::Fill, Length::Shrink),
            status_badge(
                if active_mods == 0 {
                    lang.pick("DRY", "БЕЗ FX")
                } else {
                    lang.pick("FX LIVE", "FX ВКЛ")
                },
                if active_mods == 0 {
                    BadgeKind::Muted
                } else if drive_mode.is_overdrive() {
                    BadgeKind::Overdrive
                } else {
                    BadgeKind::Active
                },
                palette,
                fonts,
                None,
            ),
            mech_button(
                lang.pick("RESET FX", "СБРОС FX"),
                Some(icons::RESET),
                false,
                false,
                palette,
                fonts,
                Message::VoiceApplyPreset(VoiceFxPreset::Raw),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(lang.pick(
            "ROTATE / WHEEL // RMB: RESET",
            "КРУТИ ПО КРУГУ / КОЛЕСО // ПКМ: СБРОС",
        ))
        .font(fonts.mono)
        .size(10.0_f32)
        .color(palette.fg_muted)
        .wrapping(text::Wrapping::None),
    ]
    .spacing(4);

    let knobs_row = row![
        container(dither_knob(
            lang.pick("PITCH SHIFT", "ТОН (PITCH)"),
            format!("{:+.1} st", fx.pitch_semitones),
            fx.pitch_semitones,
            -12.0_f32,
            12.0_f32,
            0.0_f32,
            true,
            fx.pitch_semitones.abs() > 7.5_f32,
            Some(lang.pick(
                "Shifts voice pitch up or down in semitones (higher = squeaky, lower = deep bass).",
                "Меняет высоту голоса в полутонах: ниже — грубее, выше — тоньше.",
            )),
            palette,
            fonts,
            Message::VoicePitchChanged,
        ))
        .width(Length::Fill)
        .align_x(Alignment::Center),
        container(dither_knob(
            lang.pick("FORMANT SHIFT", "ФОРМАНТЫ"),
            format!("{:+.1}", fx.formant_shift),
            fx.formant_shift,
            -12.0_f32,
            12.0_f32,
            0.0_f32,
            true,
            fx.formant_shift.abs() > 7.5_f32,
            Some(lang.pick(
                "Reshapes vocal tract resonance so your voice becomes unrecognizable without sounding robotic.",
                "Меняет тембр и «размер горла»: делает голос неузнаваемым без эффекта бурундука.",
            )),
            palette,
            fonts,
            Message::VoiceFormantChanged,
        ))
        .width(Length::Fill)
        .align_x(Alignment::Center),
        container(dither_knob(
            lang.pick("FX DRY / WET", "БАЛАНС FX"),
            format!("{:.0}%", fx.dry_wet_pct),
            fx.dry_wet_pct,
            0.0_f32,
            100.0_f32,
            100.0_f32,
            false,
            false,
            Some(lang.pick(
                "Blends original clean voice (0%) with fully processed effects (100%).",
                "Смешивает чистый голос (0%) с обработанным эффектами (100%).",
            )),
            palette,
            fonts,
            Message::VoiceDryWetChanged,
        ))
        .width(Length::Fill)
        .align_x(Alignment::Center),
    ]
    .spacing(12)
    .width(Length::Fill);

    let knobs_card = panel_box(
        column![knobs_header, h_divider(palette.border_dim), knobs_row]
            .spacing(10)
            .into(),
        palette,
        drive_mode.is_overdrive(),
    );

    let presets_header = row![
        hint_label(
            lang.pick("QUICK PRESET MATRIX", "МАТРИЦА ПРЕСЕТОВ"),
            20.0_f32,
            true,
            palette.fg_primary,
            lang.pick(
                "One-click voice presets configuring pitch, formants and modulation rack.",
                "Быстрые профили голоса: сразу выставляют тон, форманты и нужные модуляции.",
            ),
            palette,
            fonts,
        ),
        Space::new(Length::Fill, Length::Shrink),
        text(format!(
            "{}: {}",
            lang.pick("ACTIVE MODS", "МОДУЛЕЙ"),
            active_mods
        ))
        .font(fonts.mono_bold)
        .size(11.0_f32)
        .color(palette.fg_secondary)
        .wrapping(text::Wrapping::None),
    ]
    .align_y(Alignment::Center);

    let row1 = row![
        preset_tile(VoiceFxPreset::Raw, fx.active_preset, lang, palette, fonts),
        preset_tile(VoiceFxPreset::Anon, fx.active_preset, lang, palette, fonts),
        preset_tile(VoiceFxPreset::Broadcast, fx.active_preset, lang, palette, fonts),
    ]
    .spacing(10)
    .width(Length::Fill);

    let row2 = row![
        preset_tile(VoiceFxPreset::Bass, fx.active_preset, lang, palette, fonts),
        preset_tile(VoiceFxPreset::Radio, fx.active_preset, lang, palette, fonts),
        preset_tile(VoiceFxPreset::Robot, fx.active_preset, lang, palette, fonts),
    ]
    .spacing(10)
    .width(Length::Fill);

    let presets_card = panel_box(
        column![presets_header, row1, row2].spacing(10).into(),
        palette,
        false,
    );

    let top_row = row![
        container(knobs_card).width(Length::FillPortion(6)),
        container(presets_card).width(Length::FillPortion(6)),
    ]
    .spacing(14)
    .width(Length::Fill);

    let mod_ring = mod_card(
        lang.pick("ROBOT / RING MOD", "РОБОТ / RING MOD"),
        lang.pick(
            "Multiplies voice by a metallic sine carrier — gives classic sci-fi / cybernetic voice.",
            "Умножает голос на металлическую волну — даёт жёсткий голос робота/киборга.",
        ),
        fx.ring_mod_enabled,
        false,
        Message::VoiceToggleRingMod,
        column![
            tension_slider_hint(
                lang.pick("MOD MIX", "СИЛА ЭФФЕКТА"),
                format!("{:.0}%", fx.ring_mod_mix),
                fx.ring_mod_mix,
                0.0_f32,
                100.0_f32,
                false,
                None,
                palette,
                fonts,
                Message::VoiceRingMixChanged,
            ),
            if pro_mode {
                tension_slider_hint(
                    lang.pick("CARRIER FREQ", "ЧАСТОТА НЕСУЩЕЙ"),
                    format!("{:.0} Hz", fx.ring_mod_hz),
                    fx.ring_mod_hz,
                    30.0_f32,
                    1200.0_f32,
                    false,
                    Some(lang.pick(
                        "Frequency of the metallic modulator wave (lower = gritty, higher = bell-like).",
                        "Частота модуляции: низкая — хриплый робот, высокая — звенящий металл.",
                    )),
                    palette,
                    fonts,
                    Message::VoiceRingHzChanged,
                )
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            },
        ]
        .spacing(8)
        .into(),
        palette,
        fonts,
    );

    let mod_vocoder = mod_card(
        lang.pick("VOCODER", "ВОКОДЕР"),
        lang.pick(
            "Splits voice into narrow synth bands — robotic synth speech like Daft Punk.",
            "Режет голос на синтезаторные полосы — получается электронный синтетический голос.",
        ),
        fx.vocoder_enabled,
        false,
        Message::VoiceToggleVocoder,
        column![
            tension_slider_hint(
                lang.pick("SYNTH MIX", "ПОДМЕС СИНТА"),
                format!("{:.0}%", fx.vocoder_mix),
                fx.vocoder_mix,
                0.0_f32,
                100.0_f32,
                false,
                None,
                palette,
                fonts,
                Message::VoiceVocoderMixChanged,
            ),
            if pro_mode {
                tension_slider_hint(
                    lang.pick("FILTER BANDS", "ПОЛОС ФИЛЬТРА"),
                    format!("{:.0}", fx.vocoder_bands),
                    fx.vocoder_bands,
                    8.0_f32,
                    32.0_f32,
                    false,
                    Some(lang.pick(
                        "More bands = clearer speech intelligibility; fewer = rougher vintage robot.",
                        "Больше полос — разборчивее речь; меньше — грубее и «цифровее».",
                    )),
                    palette,
                    fonts,
                    Message::VoiceVocoderBandsChanged,
                )
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            },
        ]
        .spacing(8)
        .into(),
        palette,
        fonts,
    );

    let mod_radio = mod_card(
        lang.pick("RADIO / WALKIE", "РАЦИЯ / РАДИО"),
        lang.pick(
            "Cuts lows and highs into a narrow 300–3400 Hz bandpass with radio overdrive.",
            "Обрезает низы и верха под узкий канал рации 300–3400 Гц с лёгким хрипом.",
        ),
        fx.radio_enabled,
        false,
        Message::VoiceToggleRadio,
        column![
            tension_slider_hint(
                lang.pick("SQUELCH DRIVE", "ПЕРЕГРУЗ РАЦИИ"),
                format!("{:.0}%", fx.radio_drive),
                fx.radio_drive,
                0.0_f32,
                100.0_f32,
                false,
                None,
                palette,
                fonts,
                Message::VoiceRadioDriveChanged,
            ),
            if pro_mode {
                tension_slider_hint(
                    lang.pick("STATIC NOISE", "ШУМ ЭФИРА"),
                    format!("{:.0}%", fx.radio_static),
                    fx.radio_static,
                    0.0_f32,
                    100.0_f32,
                    false,
                    Some(lang.pick(
                        "Adds subtle analog radio hiss while speaking.",
                        "Добавляет фоновое шипение радиоэфира во время речи.",
                    )),
                    palette,
                    fonts,
                    Message::VoiceRadioStaticChanged,
                )
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            },
        ]
        .spacing(8)
        .into(),
        palette,
        fonts,
    );

    let mod_anon = mod_card(
        lang.pick("ANONYMIZER", "АНОНИМАЙЗЕР"),
        lang.pick(
            "Scrambles vocal fingerprints (formant + micro-pitch drift) to hide speaker identity.",
            "Ломает узнаваемый тембр голоса сдвигом формант и микро-плаванием тона.",
        ),
        fx.anonymizer_enabled,
        true,
        Message::VoiceToggleAnonymizer,
        column![
            tension_slider_hint(
                lang.pick("MASK DEPTH", "ГЛУБИНА МАСКИ"),
                format!("{:.0}%", fx.anonymizer_depth),
                fx.anonymizer_depth,
                0.0_f32,
                100.0_f32,
                fx.anonymizer_enabled && fx.anonymizer_depth > 70.0_f32,
                None,
                palette,
                fonts,
                Message::VoiceAnonDepthChanged,
            ),
            if pro_mode {
                tension_slider_hint(
                    lang.pick("PITCH JITTER", "ПЛАВАНИЕ ТОНА"),
                    format!("{:.0}%", fx.anonymizer_jitter),
                    fx.anonymizer_jitter,
                    0.0_f32,
                    100.0_f32,
                    false,
                    Some(lang.pick(
                        "Random micro-modulation preventing reverse pitch-shift unmasking.",
                        "Случайные микро-сдвиги тона — мешает вернуть голос обратно питч-шифтом.",
                    )),
                    palette,
                    fonts,
                    Message::VoiceAnonJitterChanged,
                )
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            },
        ]
        .spacing(8)
        .into(),
        palette,
        fonts,
    );

    let mod_bitcrush = mod_card(
        lang.pick("BITCRUSH / GLITCH", "БИТКРАШ / ГЛИТЧ"),
        lang.pick(
            "Lowers bit depth and sample rate for harsh 8-bit industrial distortion.",
            "Снижает разрядность и частоту дискретизации — даёт резкий 8-битный индустриальный хруст.",
        ),
        fx.bitcrush_enabled,
        true,
        Message::VoiceToggleBitcrush,
        column![
            tension_slider_hint(
                lang.pick("BIT DEPTH", "БИТНОСТЬ"),
                format!("{:.0} bit", fx.bitcrush_bits),
                fx.bitcrush_bits,
                2.0_f32,
                16.0_f32,
                fx.bitcrush_enabled && fx.bitcrush_bits <= 5.0_f32,
                Some(lang.pick(
                    "Fewer bits = harsher digital stair-step crunch.",
                    "Чем меньше бит — тем сильнее цифровой хруст и искажения.",
                )),
                palette,
                fonts,
                Message::VoiceBitcrushBitsChanged,
            ),
            if pro_mode {
                tension_slider_hint(
                    lang.pick("DOWNSAMPLE", "СНИЖЕНИЕ ЧАСТ."),
                    format!("{:.0}x", fx.bitcrush_downsample),
                    fx.bitcrush_downsample,
                    1.0_f32,
                    16.0_f32,
                    false,
                    Some(lang.pick(
                        "Drops effective sample rate to create metallic aliasing artifacts.",
                        "Уменьшает частоту дискретизации — добавляет металлический «пиксельный» звон.",
                    )),
                    palette,
                    fonts,
                    Message::VoiceBitcrushDownsampleChanged,
                )
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            },
        ]
        .spacing(8)
        .into(),
        palette,
        fonts,
    );

    let mods_row_1 = row![
        container(mod_ring).width(Length::FillPortion(4)),
        container(mod_vocoder).width(Length::FillPortion(4)),
        container(mod_radio).width(Length::FillPortion(4)),
    ]
    .spacing(14)
    .width(Length::Fill);

    let mods_row_2 = row![
        container(mod_anon).width(Length::FillPortion(6)),
        container(mod_bitcrush).width(Length::FillPortion(6)),
    ]
    .spacing(14)
    .width(Length::Fill);

    container(
        column![top_row, mods_row_1, mods_row_2]
            .spacing(14)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::new(18.0_f32))
    .into()
}

fn preset_tile<'a>(
    preset: VoiceFxPreset,
    active: Option<VoiceFxPreset>,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let selected = active == Some(preset);
    let is_red = matches!(preset, VoiceFxPreset::Anon | VoiceFxPreset::Robot) && selected;

    let subtitle = match preset {
        VoiceFxPreset::Raw => lang.pick("Clean dry voice", "Чистый без FX"),
        VoiceFxPreset::Anon => lang.pick("Deep masked ID", "Скрытие голоса"),
        VoiceFxPreset::Broadcast => lang.pick("Warm studio baritone", "Плотный эфир"),
        VoiceFxPreset::Bass => lang.pick("Heavy low voice", "Глубокий бас"),
        VoiceFxPreset::Radio => lang.pick("Tactical walkie", "Рация / эфир"),
        VoiceFxPreset::Robot => lang.pick("Ring + Vocoder", "Робот + синт"),
    };

    let bg = canvas(BayerBanner {
        palette,
        start_density: if selected { 0.45_f32 } else { 0.22_f32 },
        end_density: if selected { 0.14_f32 } else { 0.04_f32 },
        horizontal: false,
        highlight_red: is_red,
    })
    .width(Length::Fill)
    .height(Length::Fixed(64.0_f32));

    let border_c = if is_red {
        palette.signal_red
    } else if selected {
        palette.fg_primary
    } else {
        palette.border_dim
    };

    let content = column![
        row![
            text(preset.tag())
                .font(fonts.display)
                .size(20.0_f32)
                .color(if is_red {
                    palette.signal_red
                } else {
                    palette.fg_primary
                })
                .wrapping(text::Wrapping::None),
            Space::new(Length::Fill, Length::Shrink),
            text(if selected { "ON" } else { "--" })
                .font(fonts.mono_bold)
                .size(10.0_f32)
                .color(if is_red {
                    palette.signal_red
                } else if selected {
                    palette.fg_primary
                } else {
                    palette.fg_muted
                })
                .wrapping(text::Wrapping::None),
        ]
        .align_y(Alignment::Center),
        text(subtitle)
            .font(fonts.mono)
            .size(10.5_f32)
            .color(palette.fg_secondary)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(4)
    .width(Length::Fill);

    let btn = button(content)
        .width(Length::Fill)
        .height(Length::Fixed(64.0_f32))
        .padding(Padding {
            top: 8.0_f32,
            right: 12.0_f32,
            bottom: 8.0_f32,
            left: 12.0_f32,
        })
        .on_press(Message::VoiceApplyPreset(preset))
        .style(move |_theme, status| match status {
            button::Status::Active => button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    0.0_f32, 0.0_f32, 0.0_f32, 0.35_f32,
                ))),
                text_color: palette.fg_primary,
                border: Border {
                    color: border_c,
                    width: if selected { 1.5_f32 } else { 1.0_f32 },
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Hovered => button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    1.0_f32, 1.0_f32, 1.0_f32, 0.06_f32,
                ))),
                text_color: palette.fg_primary,
                border: Border {
                    color: if is_red {
                        palette.signal_red
                    } else {
                        Color::WHITE
                    },
                    width: 1.5_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow {
                    color: border_c,
                    offset: Vector::new(1.0_f32, 1.0_f32),
                    blur_radius: 0.0_f32,
                },
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(palette.fg_primary)),
                text_color: Color::BLACK,
                border: Border {
                    color: Color::WHITE,
                    width: 1.5_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Disabled => button::Style::default(),
        });

    stack![bg, btn]
        .width(Length::Fill)
        .height(Length::Fixed(64.0_f32))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn mod_card<'a>(
    title: &str,
    tip: &'static str,
    enabled: bool,
    danger: bool,
    on_toggle: Message,
    controls: Element<'a, Message>,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let toggle_btn = mech_button(
        if enabled { "ON" } else { "OFF" },
        None,
        enabled,
        danger,
        palette,
        fonts,
        on_toggle,
    );

    let head = row![
        hint_label(
            title,
            19.0_f32,
            true,
            if enabled {
                if danger {
                    palette.signal_red
                } else {
                    palette.fg_primary
                }
            } else {
                palette.fg_secondary
            },
            tip,
            palette,
            fonts,
        ),
        Space::new(Length::Fill, Length::Shrink),
        toggle_btn,
    ]
    .align_y(Alignment::Center);

    panel_box(
        column![head, h_divider(palette.border_dim), controls]
            .spacing(10)
            .into(),
        palette,
        enabled && danger,
    )
}

fn panel_box<'a>(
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