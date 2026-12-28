use iced::widget::{canvas, column, container, row, text, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Shadow};
use monolith_dsp::DriveMode;
use monolith_mixer::{ChannelFxSlot, ChannelStrip, MixerState};
use monolith_ui::i18n::Lang;
use monolith_ui::icons;
use monolith_ui::tension_slider::tension_slider_hint;
use monolith_ui::theme::{Palette, UiFonts};
use monolith_ui::vu_meter::VuMeterCanvas;
use monolith_ui::widgets::{
    h_divider, hint, hint_label, mech_button, status_badge, BadgeKind, HintPos,
};

use crate::Message;

pub fn view<'a>(
    mixer: &'a MixerState,
    drive_mode: DriveMode,
    pro_mode: bool,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let header_bar = panel_box(
        row![
            text("03")
                .font(fonts.display)
                .size(26.0_f32)
                .color(palette.fg_muted)
                .wrapping(text::Wrapping::None),
            hint_label(
                lang.pick("MULTI-INPUT WASAPI MIXER", "МНОГОКАНАЛЬНЫЙ МИКШЕР WASAPI"),
                22.0_f32,
                true,
                palette.fg_primary,
                lang.pick(
                    "Mixes real Windows microphones, soundpad and virtual inputs, each with its own independent FX chain.",
                    "Смешивает реальные микрофоны Windows, саундпад и виртуальные входы — у каждого своя цепочка FX.",
                ),
                palette,
                fonts,
            ),
            Space::new(Length::Fill, Length::Shrink),
            text(format!(
                "{}: {}",
                lang.pick("CHANNELS", "КАНАЛОВ"),
                mixer.channels.len()
            ))
            .font(fonts.mono_bold)
            .size(11.5_f32)
            .color(palette.fg_secondary)
            .wrapping(text::Wrapping::None),
            mech_button(
                lang.pick("SCAN WASAPI", "СКАН WASAPI"),
                Some(icons::RESET),
                false,
                false,
                palette,
                fonts,
                Message::AudioRefreshDevices,
            ),
            mech_button(
                lang.pick("+ ADD INPUT", "+ ДОБАВИТЬ ВХОД"),
                Some(icons::MIXER),
                false,
                false,
                palette,
                fonts,
                Message::MixerAddChannel,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into(),
        palette,
        false,
    );

    let mut strips_col = column![].spacing(12).width(Length::Fill);
    for ch in &mixer.channels {
        let dev_name = mixer.channel_device_name(ch);
        strips_col = strips_col.push(channel_strip_card(
            ch,
            dev_name,
            drive_mode,
            pro_mode,
            lang,
            palette,
            fonts,
        ));
    }

    let vb_status_badge = status_badge(
        if mixer.vb_cable_installed {
            lang.pick("VB-CABLE DETECTED", "VB-CABLE НАЙДЕН")
        } else {
            lang.pick("VB-CABLE MISSING", "VB-CABLE НЕ НАЙДЕН")
        },
        if mixer.vb_cable_installed {
            BadgeKind::Active
        } else {
            BadgeKind::Overdrive
        },
        palette,
        fonts,
        Some(Message::AudioRefreshDevices),
    );

    let virtual_out_card = panel_box(
        column![
            row![
                hint_label(
                    lang.pick("VIRTUAL OUT // VB-CABLE ROUTING", "ВИРТУАЛЬНЫЙ ВЫХОД // VB-CABLE"),
                    20.0_f32,
                    true,
                    palette.fg_primary,
                    lang.pick(
                        "Detects VB-Audio Virtual Cable (CABLE Input) on your PC for routing into Discord / OBS / games.",
                        "Автоматически находит VB-Audio Virtual Cable (CABLE Input) на ПК для вывода в Discord / OBS / игры.",
                    ),
                    palette,
                    fonts,
                ),
                Space::new(Length::Fixed(10.0_f32), Length::Shrink),
                vb_status_badge,
                Space::new(Length::Fill, Length::Shrink),
                mech_button(
                    if mixer.monitor_to_headphones {
                        lang.pick("MONITOR: ON", "ПРОСЛУШКА: ВКЛ")
                    } else {
                        lang.pick("MONITOR: OFF", "ПРОСЛУШКА: ВЫКЛ")
                    },
                    Some(icons::OUTPUT_EQ),
                    mixer.monitor_to_headphones,
                    false,
                    palette,
                    fonts,
                    Message::MixerToggleMonitor,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            h_divider(palette.border_dim),
            row![
                hint(
                    mech_button(
                        mixer.virtual_out_name(),
                        Some(icons::MIXER),
                        false,
                        !mixer.vb_cable_installed,
                        palette,
                        fonts,
                        Message::MixerCycleVirtualOut,
                    ),
                    lang.pick(
                        "Click to switch detected virtual audio cable device.",
                        "Нажми для выбора найденного виртуального кабеля.",
                    ),
                    HintPos::Top,
                    palette,
                    fonts,
                ),
                Space::new(Length::Fixed(12.0_f32), Length::Shrink),
                column![
                    row![
                        text(lang.pick("MASTER VIRTUAL BUS VU", "МАСТЕР-УРОВЕНЬ ВИРТ. ШИНЫ"))
                            .font(fonts.mono_bold)
                            .size(10.5_f32)
                            .color(palette.fg_secondary)
                            .wrapping(text::Wrapping::None),
                        Space::new(Length::Fill, Length::Shrink),
                        text(format!(
                            "{:+.1} dB",
                            (mixer.master_out_level * 60.0_f32) - 60.0_f32
                        ))
                        .font(fonts.mono_bold)
                        .size(10.5_f32)
                        .color(palette.fg_primary)
                        .wrapping(text::Wrapping::None),
                    ],
                    canvas(VuMeterCanvas {
                        level: mixer.master_out_level,
                        peak: mixer.master_out_peak,
                        muted: !mixer.vb_cable_installed,
                        overdrive: drive_mode.is_overdrive(),
                        palette,
                    })
                    .width(Length::Fill)
                    .height(Length::Fixed(18.0_f32)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .into(),
        palette,
        !mixer.vb_cable_installed || drive_mode.is_overdrive(),
    );

    container(
        column![header_bar, strips_col, virtual_out_card]
            .spacing(14)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::new(18.0_f32))
    .into()
}

fn channel_strip_card<'a>(
    ch: &'a ChannelStrip,
    device_name: &'a str,
    drive_mode: DriveMode,
    pro_mode: bool,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let id = ch.id;

    let mut top_row = row![
        text(&ch.name)
            .font(fonts.display)
            .size(20.0_f32)
            .color(if ch.muted {
                palette.fg_muted
            } else {
                palette.fg_primary
            })
            .wrapping(text::Wrapping::None),
        Space::new(Length::Fixed(10.0_f32), Length::Shrink),
        hint(
            mech_button(
                device_name,
                None,
                false,
                false,
                palette,
                fonts,
                Message::MixerCycleDevice(id),
            ),
            lang.pick(
                "Click to cycle real Windows WASAPI microphones for this channel.",
                "Нажми для переключения реальных микрофонов Windows на этом канале.",
            ),
            HintPos::Top,
            palette,
            fonts,
        ),
        Space::new(Length::Fill, Length::Shrink),
        hint(
            mech_button(
                "M",
                None,
                ch.muted,
                true,
                palette,
                fonts,
                Message::MixerToggleMute(id),
            ),
            lang.pick("Mute this channel.", "Заглушить этот канал (Mute)."),
            HintPos::Top,
            palette,
            fonts,
        ),
        hint(
            mech_button(
                "S",
                None,
                ch.solo,
                false,
                palette,
                fonts,
                Message::MixerToggleSolo(id),
            ),
            lang.pick(
                "Solo: hear only soloed channels.",
                "Соло: оставить в эфире только выбранный канал.",
            ),
            HintPos::Top,
            palette,
            fonts,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if !ch.locked {
        top_row = top_row.push(mech_button(
            "X",
            None,
            false,
            true,
            palette,
            fonts,
            Message::MixerRemoveChannel(id),
        ));
    }

    let fx_row = row![
        hint_label(
            lang.pick("FX CHAIN", "ЦЕПОЧКА FX"),
            10.5_f32,
            false,
            palette.fg_muted,
            lang.pick(
                "Independent processing toggles for this channel only.",
                "Независимое включение модулей обработки именно для этого канала.",
            ),
            palette,
            fonts,
        ),
        mech_button(
            "EQ",
            None,
            ch.fx.eq,
            false,
            palette,
            fonts,
            Message::MixerToggleFx(id, ChannelFxSlot::Eq),
        ),
        mech_button(
            lang.pick("GATE", "ГЕЙТ"),
            None,
            ch.fx.gate,
            false,
            palette,
            fonts,
            Message::MixerToggleFx(id, ChannelFxSlot::Gate),
        ),
        mech_button(
            lang.pick("COMP", "КОМП"),
            None,
            ch.fx.comp,
            false,
            palette,
            fonts,
            Message::MixerToggleFx(id, ChannelFxSlot::Comp),
        ),
        mech_button(
            "VOICE FX",
            None,
            ch.fx.voice_fx,
            false,
            palette,
            fonts,
            Message::MixerToggleFx(id, ChannelFxSlot::VoiceFx),
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let meter_and_gain = row![
        column![
            row![
                text("VU")
                    .font(fonts.mono_bold)
                    .size(10.5_f32)
                    .color(palette.fg_muted)
                    .wrapping(text::Wrapping::None),
                Space::new(Length::Fill, Length::Shrink),
                text(format!("{:+.1} dB", (ch.level * 60.0_f32) - 60.0_f32))
                    .font(fonts.mono)
                    .size(10.5_f32)
                    .color(palette.fg_secondary)
                    .wrapping(text::Wrapping::None),
            ],
            canvas(VuMeterCanvas {
                level: ch.level,
                peak: ch.peak,
                muted: ch.muted,
                overdrive: drive_mode.is_overdrive() && ch.id == 1,
                palette,
            })
            .width(Length::Fill)
            .height(Length::Fixed(18.0_f32)),
        ]
        .spacing(4)
        .width(Length::FillPortion(5)),
        container(tension_slider_hint(
            lang.pick("CHANNEL GAIN", "ГРОМКОСТЬ КАНАЛА"),
            format!("{:+.1} dB", ch.gain_db),
            ch.gain_db,
            -24.0_f32,
            24.0_f32,
            ch.gain_db > 14.0_f32,
            None,
            palette,
            fonts,
            move |v| Message::MixerGainChanged(id, v),
        ))
        .width(Length::FillPortion(5)),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let mut col = column![top_row, meter_and_gain, fx_row].spacing(10);

    if pro_mode {
        let pan_label = if ch.pan.abs() < 0.04_f32 {
            String::from("C")
        } else if ch.pan < 0.0_f32 {
            format!("L {:.0}%", -ch.pan * 100.0_f32)
        } else {
            format!("R {:.0}%", ch.pan * 100.0_f32)
        };
        col = col.push(tension_slider_hint(
            lang.pick("STEREO PAN", "ПАНОРАМА L/R"),
            pan_label,
            ch.pan,
            -1.0_f32,
            1.0_f32,
            false,
            Some(lang.pick(
                "Shifts channel position between left and right stereo channels.",
                "Смещает звук канала в левое или правое ухо.",
            )),
            palette,
            fonts,
            move |v| Message::MixerPanChanged(id, v),
        ));
    }

    panel_box(col.into(), palette, ch.solo || (ch.muted && ch.id == 1))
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