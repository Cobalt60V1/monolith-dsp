use iced::widget::{canvas, column, container, row, text, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Shadow};
use monolith_mixer::{OutputEqParams, OutputEqPreset};
use monolith_ui::dither_knob::dither_knob;
use monolith_ui::eq_matrix::DotMatrixEq;
use monolith_ui::i18n::Lang;
use monolith_ui::icons;
use monolith_ui::tension_slider::tension_slider_hint;
use monolith_ui::theme::{Palette, UiFonts};
use monolith_ui::widgets::{h_divider, hint, hint_label, mech_button, status_badge, BadgeKind, HintPos};

use crate::Message;

pub fn view<'a>(
    out: &OutputEqParams,
    bypass: bool,
    pro_mode: bool,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    // 1. Симметричный растровый EQ выходной шины (наушники / колонки)
    let eq_header = row![
        text("05")
            .font(fonts.display)
            .size(26.0_f32)
            .color(palette.fg_muted)
            .wrapping(text::Wrapping::None),
        hint_label(
            lang.pick("OUTPUT BUS // HEADPHONES & SPEAKERS EQ", "ВЫХОДНАЯ ШИНА // EQ НАУШНИКОВ И КОЛОНОК"),
            22.0_f32,
            true,
            palette.fg_primary,
            lang.pick(
                "Independent EQ bus for what YOU hear in your headphones or speakers — does not affect your mic.",
                "Независимый эквалайзер для звука в твоих наушниках/колонках — никак не влияет на микрофон.",
            ),
            palette,
            fonts,
        ),
        Space::new(Length::Fill, Length::Shrink),
        hint(
            mech_button(
                out.device_name(),
                Some(icons::OUTPUT_EQ),
                false,
                false,
                palette,
                fonts,
                Message::OutputCycleDevice,
            ),
            lang.pick(
                "Click to cycle target headphones / speakers device.",
                "Нажми, чтобы переключить наушники или колонки.",
            ),
            HintPos::Top,
            palette,
            fonts,
        ),
        status_badge(
            if out.enabled {
                lang.pick("ACTIVE", "АКТИВЕН")
            } else {
                lang.pick("BYPASSED", "ВЫКЛ")
            },
            if out.enabled {
                BadgeKind::Active
            } else {
                BadgeKind::Muted
            },
            palette,
            fonts,
            Some(Message::OutputToggleEnabled),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let presets_bar = row![
        text(lang.pick(
            "LMB: DRAW PROFILE // RMB: ZERO BAND",
            "ЛКМ: РИСОВАТЬ ПРОФИЛЬ // ПКМ: СБРОС ПОЛОСЫ",
        ))
        .font(fonts.mono)
        .size(10.5_f32)
        .color(palette.fg_muted)
        .wrapping(text::Wrapping::None),
        Space::new(Length::Fill, Length::Shrink),
        mech_button(
            lang.pick("FLAT", "СБРОС"),
            Some(icons::RESET),
            false,
            false,
            palette,
            fonts,
            Message::OutputApplyPreset(OutputEqPreset::Flat),
        ),
        mech_button(
            lang.pick("GAMING / STEPS", "ИГРЫ / ШАГИ"),
            None,
            false,
            false,
            palette,
            fonts,
            Message::OutputApplyPreset(OutputEqPreset::Gaming),
        ),
        mech_button(
            lang.pick("BASS", "БАС"),
            None,
            false,
            false,
            palette,
            fonts,
            Message::OutputApplyPreset(OutputEqPreset::Bass),
        ),
        mech_button(
            lang.pick("STUDIO", "СТУДИЯ"),
            None,
            false,
            false,
            palette,
            fonts,
            Message::OutputApplyPreset(OutputEqPreset::Studio),
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let eq_canvas = canvas(DotMatrixEq {
        gains_db: out.eq_gains_db,
        spectrum: out.spectrum,
        gate_open: out.enabled,
        overdrive: false,
        bypass: bypass || !out.enabled,
        lang,
        palette,
        fonts,
        on_band_change: Box::new(Message::OutputEqBandChanged),
    })
    .width(Length::Fill)
    .height(Length::Fixed(255.0_f32));

    let eq_card = panel_box(
        column![eq_header, presets_bar, eq_canvas].spacing(10).into(),
        palette,
        false,
    );

    // 2. Нижняя дека: Master/Bass | Баланс L/R (круговая крутилка) | Компрессор + PRO MODE
    let level_card = panel_box(
        column![
            text(lang.pick("OUTPUT LEVEL & BASS", "ГРОМКОСТЬ И БАС ВЫХОДА"))
                .font(fonts.display)
                .size(20.0_f32)
                .color(palette.fg_primary)
                .wrapping(text::Wrapping::None),
            tension_slider_hint(
                lang.pick("MASTER OUTPUT", "МАСТЕР-ВЫХОД"),
                format!("{:+.1} dB", out.master_gain_db),
                out.master_gain_db,
                -24.0_f32,
                12.0_f32,
                out.master_gain_db > 6.0_f32,
                Some(lang.pick(
                    "Overall loudness trim for headphones / speakers.",
                    "Общая громкость выходной шины наушников и колонок.",
                )),
                palette,
                fonts,
                Message::OutputMasterGainChanged,
            ),
            tension_slider_hint(
                lang.pick("BASS BOOST", "УСИЛЕНИЕ БАСА"),
                format!("+{:.1} dB", out.bass_boost_db),
                out.bass_boost_db,
                0.0_f32,
                18.0_f32,
                out.bass_boost_db > 12.0_f32,
                Some(lang.pick(
                    "Boosts sub-bass and punch (32–125 Hz) in your headphones.",
                    "Добавляет глубокий бас (32–125 Гц) в наушники или колонки.",
                )),
                palette,
                fonts,
                Message::OutputBassBoostChanged,
            ),
        ]
        .spacing(12)
        .into(),
        palette,
        false,
    );

    let bal_str = if out.balance.abs() < 0.04_f32 {
        String::from(lang.pick("CENTER", "ЦЕНТР"))
    } else if out.balance < 0.0_f32 {
        format!("L {:.0}%", -out.balance * 100.0_f32)
    } else {
        format!("R {:.0}%", out.balance * 100.0_f32)
    };

    let balance_card = panel_box(
        column![
            row![
                text(lang.pick("STEREO BALANCE", "СТЕРЕО БАЛАНС"))
                    .font(fonts.display)
                    .size(20.0_f32)
                    .color(palette.fg_primary)
                    .wrapping(text::Wrapping::None),
                Space::new(Length::Fill, Length::Shrink),
                mech_button(
                    if out.mono_sum { "MONO" } else { "STEREO" },
                    None,
                    out.mono_sum,
                    false,
                    palette,
                    fonts,
                    Message::OutputToggleMono,
                ),
            ]
            .align_y(Alignment::Center),
            container(dither_knob(
                lang.pick("L / R BALANCE", "БАЛАНС Л / П"),
                bal_str,
                out.balance,
                -1.0_f32,
                1.0_f32,
                0.0_f32,
                true,
                false,
                Some(lang.pick(
                    "Rotate to shift stereo balance left or right. Right-click to center.",
                    "Крути для смещения баланса влево/вправо. ПКМ возвращает в центр.",
                )),
                palette,
                fonts,
                Message::OutputBalanceChanged,
            ))
            .width(Length::Fill)
            .align_x(Alignment::Center),
        ]
        .spacing(10)
        .into(),
        palette,
        false,
    );

    let mut comp_col = column![
        row![
            hint_label(
                lang.pick("OUTPUT COMPRESSOR", "КОМПРЕССОР ВЫХОДА"),
                20.0_f32,
                true,
                palette.fg_primary,
                lang.pick(
                    "Evens out loud explosions and quiet footsteps (night mode / ear protection).",
                    "Выравнивает громкие взрывы и тихие шаги — удобно для игр и защиты слуха ночью.",
                ),
                palette,
                fonts,
            ),
            Space::new(Length::Fill, Length::Shrink),
            mech_button(
                if out.compressor_enabled { "ON" } else { "OFF" },
                None,
                out.compressor_enabled,
                false,
                palette,
                fonts,
                Message::OutputToggleComp,
            ),
        ]
        .align_y(Alignment::Center),
        tension_slider_hint(
            lang.pick("THRESHOLD", "ПОРОГ СРАБАТЫВАНИЯ"),
            format!("{:.1} dB", out.comp_threshold_db),
            out.comp_threshold_db,
            -40.0_f32,
            0.0_f32,
            false,
            Some(lang.pick(
                "Sounds louder than this level get compressed down.",
                "Всё громче этого порога мягко прижимается компрессором.",
            )),
            palette,
            fonts,
            Message::OutputCompThresholdChanged,
        ),
    ]
    .spacing(10);

    if pro_mode {
        comp_col = comp_col
            .push(h_divider(palette.border_dim))
            .push(tension_slider_hint(
                lang.pick("RATIO", "СТЕПЕНЬ СЖАТИЯ"),
                format!("{:.1}:1", out.comp_ratio),
                out.comp_ratio,
                1.0_f32,
                12.0_f32,
                false,
                Some(lang.pick(
                    "How strongly loud peaks are compressed (10:1 acts like a limiter).",
                    "Насколько жёстко прижимаются пики (10:1 работает почти как лимитер).",
                )),
                palette,
                fonts,
                Message::OutputCompRatioChanged,
            ))
            .push(tension_slider_hint(
                lang.pick("MAKEUP GAIN", "КОМПЕНСАЦИЯ"),
                format!("+{:.1} dB", out.comp_makeup_db),
                out.comp_makeup_db,
                0.0_f32,
                12.0_f32,
                false,
                Some(lang.pick(
                    "Restores volume after compression.",
                    "Возвращает общую громкость после сжатия пиков.",
                )),
                palette,
                fonts,
                Message::OutputCompMakeupChanged,
            ));
    }

    let comp_card = panel_box(comp_col.into(), palette, false);

    let bottom_row = row![
        container(level_card).width(Length::FillPortion(4)),
        container(balance_card).width(Length::FillPortion(4)),
        container(comp_card).width(Length::FillPortion(4)),
    ]
    .spacing(14)
    .width(Length::Fill);

    container(column![eq_card, bottom_row].spacing(14).width(Length::Fill))
        .width(Length::Fill)
        .padding(Padding::new(18.0_f32))
        .into()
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