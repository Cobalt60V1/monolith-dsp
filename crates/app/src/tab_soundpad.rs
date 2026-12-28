use iced::widget::{button, canvas, column, container, row, stack, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use monolith_mixer::{SoundPadSlot, SoundpadState};
use monolith_ui::dither::BayerBanner;
use monolith_ui::i18n::Lang;
use monolith_ui::icons;
use monolith_ui::tension_slider::{compact_tension_slider, tension_slider_hint};
use monolith_ui::theme::{Palette, UiFonts};
use monolith_ui::widgets::{
    h_divider, hint, hint_label, mech_button, status_badge, BadgeKind, HintPos,
};

use crate::Message;

pub fn view<'a>(
    sp: &'a SoundpadState,
    capturing_bind: Option<usize>,
    blink_on: bool,
    pro_mode: bool,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let playing_now = sp.playing_count();

    let header_bar = panel_box(
        row![
            text("04")
                .font(fonts.display)
                .size(26.0_f32)
                .color(palette.fg_muted)
                .wrapping(text::Wrapping::None),
            hint_label(
                lang.pick("TRIGGER PAD SEQUENCER", "СЕКВЕНСОР ПЭДОВ"),
                22.0_f32,
                true,
                palette.fg_primary,
                lang.pick(
                    "Global hotkeys work even in games & System Tray. Click any pad's bind tag to assign a key/combo (ESC cancel, DEL clear).",
                    "Глобальные бинды работают даже в играх и в трее. Кликни по тегу клавиши на пэде чтобы задать бинд (ESC — отмена, DEL — убрать).",
                ),
                palette,
                fonts,
            ),
            Space::new(Length::Fixed(10.0_f32), Length::Shrink),
            status_badge(
                if capturing_bind.is_some() {
                    lang.pick("BINDING...", "ЗАПИСЬ БИНДА...")
                } else if playing_now > 0 {
                    lang.pick("PLAYING", "ИГРАЕТ")
                } else {
                    lang.pick("GLOBAL KEYS", "ГЛОБ. БИНДЫ")
                },
                if capturing_bind.is_some() || playing_now > 0 {
                    BadgeKind::Overdrive
                } else {
                    BadgeKind::Active
                },
                palette,
                fonts,
                None,
            ),
            Space::new(Length::Fill, Length::Shrink),
            hint(
                mech_button(
                    if sp.route_to_mixer {
                        lang.pick("VB-CABLE SEND: ON", "В VB-CABLE: ВКЛ")
                    } else {
                        lang.pick("LOCAL ONLY", "ТОЛЬКО В УШИ")
                    },
                    Some(icons::MIXER),
                    sp.route_to_mixer,
                    false,
                    palette,
                    fonts,
                    Message::SoundpadToggleRoute,
                ),
                lang.pick(
                    "ON: sends soundpad into VB-Cable (Discord/games) + headphones. OFF: local headphones preview only.",
                    "ВКЛ: звук идёт в VB-Cable (Discord/игры) и в уши. ВЫКЛ: слышишь только ты в наушниках.",
                ),
                HintPos::Top,
                palette,
                fonts,
            ),
            mech_button(
                lang.pick("STOP ALL.", "СТОП ВСЕ."),
                Some(icons::STOP),
                playing_now > 0,
                true,
                palette,
                fonts,
                Message::SoundpadStopAll,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into(),
        palette,
        playing_now > 0 || capturing_bind.is_some(),
    );

    // Сетка пэдов 4×3 (у каждого пэда своя кнопка бинда и свой ползунок громкости)
    let mut grid = column![].spacing(12).width(Length::Fill);
    for row_idx in 0..3 {
        let mut r = row![].spacing(12).width(Length::Fill);
        for col_idx in 0..4 {
            let idx = row_idx * 4 + col_idx;
            if let Some(pad) = sp.pads.get(idx) {
                r = r.push(pad_tile(
                    pad,
                    sp.selected_pad == idx,
                    capturing_bind == Some(idx),
                    blink_on,
                    lang,
                    palette,
                    fonts,
                ));
            }
        }
        grid = grid.push(r);
    }

    // Инспектор выбранного пэда + общие настройки
    let sel = &sp.pads[sp.selected_pad.min(sp.pads.len() - 1)];
    let sel_idx = sel.id;
    let sel_name = sel
        .title
        .as_deref()
        .unwrap_or(lang.pick("EMPTY SLOT", "ПУСТОЙ СЛОТ"));
    let sel_bind_str = sel
        .bind
        .map(|b| b.label())
        .unwrap_or_else(|| String::from("NONE"));
    let is_sel_capturing = capturing_bind == Some(sel_idx);

    let mut inspector_col = column![
        row![
            text(format!(
                "{} // {} [{}]",
                lang.pick("SELECTED PAD", "ВЫБРАННЫЙ ПЭД"),
                sel_name,
                sel_bind_str
            ))
            .font(fonts.display)
            .size(20.0_f32)
            .color(palette.fg_primary)
            .wrapping(text::Wrapping::None),
            Space::new(Length::Fill, Length::Shrink),
            mech_button(
                if is_sel_capturing {
                    lang.pick("PRESS KEY...", "НАЖМИ КЛАВ...")
                } else {
                    lang.pick("SET BIND", "ЗАДАТЬ БИНД")
                },
                None,
                is_sel_capturing,
                is_sel_capturing,
                palette,
                fonts,
                Message::SoundpadStartBindCapture(sel_idx),
            ),
            mech_button(
                lang.pick("UNBIND", "УБРАТЬ БИНД"),
                None,
                false,
                false,
                palette,
                fonts,
                Message::SoundpadClearBind(sel_idx),
            ),
            mech_button(
                if sel.loop_mode {
                    lang.pick("LOOP: ON", "ПОВТОР: ВКЛ")
                } else {
                    lang.pick("ONE-SHOT", "ОДИН РАЗ")
                },
                Some(icons::PLAY),
                sel.loop_mode,
                false,
                palette,
                fonts,
                Message::SoundpadTogglePadLoop(sel_idx),
            ),
            mech_button(
                lang.pick("LOAD FILE", "ФАЙЛ"),
                Some(icons::SOUNDPAD),
                false,
                false,
                palette,
                fonts,
                Message::SoundpadPickFile(sel_idx),
            ),
            mech_button(
                lang.pick("CLEAR", "ОЧИСТИТЬ"),
                Some(icons::RESET),
                false,
                true,
                palette,
                fonts,
                Message::SoundpadClearPad(sel_idx),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        h_divider(palette.border_dim),
        row![
            tension_slider_hint(
                lang.pick("PAD VOLUME", "ГРОМКОСТЬ ПЭДА"),
                format!("{:.0}%", sel.volume_pct),
                sel.volume_pct,
                0.0_f32,
                150.0_f32,
                sel.volume_pct > 110.0_f32,
                Some(lang.pick(
                    "Individual volume for the selected pad (also adjustable directly on each pad).",
                    "Индивидуальная громкость выбранного пэда (также крутится прямо на каждом пэде).",
                )),
                palette,
                fonts,
                move |v| Message::SoundpadPadVolumeChanged(sel_idx, v),
            ),
            tension_slider_hint(
                lang.pick("SOUNDPAD MASTER", "ОБЩАЯ ГРОМКОСТЬ"),
                format!("{:.0}%", sp.master_volume_pct),
                sp.master_volume_pct,
                0.0_f32,
                150.0_f32,
                sp.master_volume_pct > 110.0_f32,
                Some(lang.pick(
                    "Master send volume going into CH 02 // SOUNDPAD BUS in the Mixer.",
                    "Общая громкость всех пэдов, уходящая в канал CH 02 микшера.",
                )),
                palette,
                fonts,
                Message::SoundpadMasterVolumeChanged,
            ),
        ]
        .spacing(18)
        .width(Length::Fill),
    ]
    .spacing(12);

    if pro_mode {
        inspector_col = inspector_col.push(
            row![
                tension_slider_hint(
                    lang.pick("PAD PITCH / SPEED", "ТОН / СКОРОСТЬ ПЭДА"),
                    format!("{:+.1} st", sel.pitch_st),
                    sel.pitch_st,
                    -12.0_f32,
                    12.0_f32,
                    false,
                    Some(lang.pick(
                        "Real-time playback pitch & speed shift for the selected sound.",
                        "Сдвиг тона и скорости воспроизведения выбранного сэмпла в реальном времени.",
                    )),
                    palette,
                    fonts,
                    move |v| Message::SoundpadPadPitchChanged(sel_idx, v),
                ),
                container(mech_button(
                    if sp.cut_self {
                        lang.pick("CUT SELF: ON", "ПЕРЕБИВАТЬ: ВКЛ")
                    } else {
                        lang.pick("POLY OVERLAP", "НАЛОЖЕНИЕ: ВКЛ")
                    },
                    None,
                    sp.cut_self,
                    false,
                    palette,
                    fonts,
                    Message::SoundpadToggleCutSelf,
                ))
                .align_y(Alignment::End),
            ]
            .spacing(18)
            .align_y(Alignment::Center),
        );
    }

    if let Some(err) = &sp.last_error {
        inspector_col = inspector_col.push(
            text(format!("ERR // {err}"))
                .font(fonts.mono_bold)
                .size(11.0_f32)
                .color(palette.signal_red),
        );
    }

    let inspector_card = panel_box(inspector_col.into(), palette, sp.last_error.is_some());

    container(
        column![header_bar, grid, inspector_card]
            .spacing(14)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::new(18.0_f32))
    .into()
}

#[allow(clippy::too_many_arguments)]
fn pad_tile<'a>(
    pad: &'a SoundPadSlot,
    selected: bool,
    is_capturing: bool,
    blink_on: bool,
    lang: Lang,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, Message> {
    let idx = pad.id;
    let has_file = pad.title.is_some();
    let playing = pad.playing;
    let progress = if playing && pad.duration_sec > 0.01_f32 {
        (pad.progress_sec / pad.duration_sec).clamp(0.0_f32, 1.0_f32)
    } else {
        0.0_f32
    };

    const CARD_H: f32 = 138.0_f32;

    let bg = canvas(BayerBanner {
        palette,
        start_density: if playing || is_capturing {
            0.52_f32
        } else if has_file {
            0.22_f32
        } else {
            0.32_f32
        },
        end_density: if playing || is_capturing {
            0.18_f32
        } else if has_file {
            0.05_f32
        } else {
            0.14_f32
        },
        horizontal: false,
        highlight_red: playing || is_capturing,
    })
    .width(Length::Fill)
    .height(Length::Fixed(CARD_H));

    let border_c = if playing || is_capturing {
        palette.signal_red
    } else if selected {
        Color::WHITE
    } else if has_file {
        palette.fg_secondary
    } else {
        palette.border_dim
    };

    // Верхняя строка пэда: кнопка кастомного бинда + статус
    let bind_text = if is_capturing {
        if blink_on {
            String::from(lang.pick("PRESS KEY...", "ЖМИ КЛАВ..."))
        } else {
            String::from(lang.pick("ESC / DEL", "ESC / DEL"))
        }
    } else {
        pad.bind
            .map(|b| format!("[ {} ]", b.label()))
            .unwrap_or_else(|| String::from(lang.pick("[ + BIND ]", "[ + БИНД ]")))
    };

    let bind_btn = hint(
        button(
            text(bind_text)
                .font(fonts.mono_bold)
                .size(10.0_f32)
                .color(if is_capturing {
                    Color::BLACK
                } else if pad.bind.is_some() {
                    if playing {
                        palette.signal_red
                    } else {
                        palette.fg_primary
                    }
                } else {
                    palette.fg_muted
                })
                .wrapping(text::Wrapping::None),
        )
        .padding(Padding {
            top: 2.0_f32,
            right: 6.0_f32,
            bottom: 2.0_f32,
            left: 6.0_f32,
        })
        .on_press(Message::SoundpadStartBindCapture(idx))
        .style(move |_theme, status| match status {
            button::Status::Active => button::Style {
                background: Some(Background::Color(if is_capturing {
                    palette.signal_red
                } else {
                    Color::BLACK
                })),
                text_color: if is_capturing {
                    Color::BLACK
                } else {
                    palette.fg_primary
                },
                border: Border {
                    color: if is_capturing {
                        Color::WHITE
                    } else if pad.bind.is_some() {
                        palette.border_dim
                    } else {
                        palette.fg_muted
                    },
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Hovered => button::Style {
                background: Some(Background::Color(palette.bg_elevated)),
                text_color: Color::WHITE,
                border: Border {
                    color: Color::WHITE,
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow {
                    color: Color::WHITE,
                    offset: Vector::new(1.0_f32, 1.0_f32),
                    blur_radius: 0.0_f32,
                },
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(Color::WHITE)),
                text_color: Color::BLACK,
                border: Border {
                    color: Color::WHITE,
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Disabled => button::Style::default(),
        }),
        lang.pick(
            "Click then press any key or Ctrl/Alt/Shift combo (ESC cancel, DEL unbind).",
            "Нажми и задай любую клавишу или комбинацию Ctrl/Alt/Shift (ESC — отмена, DEL — убрать).",
        ),
        HintPos::Top,
        palette,
        fonts,
    );

    let top_row = row![
        bind_btn,
        Space::new(Length::Fill, Length::Shrink),
        text(if playing {
            "LIVE"
        } else if pad.loop_mode && has_file {
            "LOOP"
        } else if has_file {
            "READY"
        } else {
            "--"
        })
        .font(fonts.mono_bold)
        .size(10.0_f32)
        .color(if playing {
            palette.signal_red
        } else {
            palette.fg_muted
        })
        .wrapping(text::Wrapping::None),
    ]
    .align_y(Alignment::Center);

    // Центральная кликабельная зона запуска звука
    let title_str = pad
        .title
        .clone()
        .unwrap_or_else(|| String::from(lang.pick("[ EMPTY SLOT ]", "[ ПУСТОЙ СЛОТ ]")));

    let status_tag = if playing {
        format!("{:.1}s / {:.1}s", pad.progress_sec, pad.duration_sec)
    } else if has_file {
        format!("{} · {:.1}s", pad.format, pad.duration_sec)
    } else {
        String::from(lang.pick("CLICK TO LOAD FILE", "НАЖМИ ДЛЯ ФАЙЛА"))
    };

    let fill_pct = (progress * 100.0_f32).round() as u16;
    let rem_pct = 100u16.saturating_sub(fill_pct);
    let progress_bar = row![
        container(Space::new(Length::Fill, Length::Fixed(3.0_f32)))
            .width(Length::FillPortion(fill_pct.max(1)))
            .style(move |_theme| container::Style {
                background: Some(Background::Color(if playing {
                    palette.signal_red
                } else {
                    Color::TRANSPARENT
                })),
                ..container::Style::default()
            }),
        container(Space::new(Length::Fill, Length::Fixed(3.0_f32)))
            .width(Length::FillPortion(rem_pct.max(1)))
            .style(move |_theme| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                ..container::Style::default()
            }),
    ]
    .width(Length::Fill);

    let trigger_btn = button(
        column![
            text(title_str)
                .font(fonts.display)
                .size(20.0_f32)
                .color(if playing {
                    Color::WHITE
                } else if has_file {
                    palette.fg_primary
                } else {
                    palette.fg_muted
                })
                .wrapping(text::Wrapping::None),
            text(status_tag)
                .font(fonts.mono)
                .size(10.0_f32)
                .color(if playing {
                    palette.signal_red
                } else {
                    palette.fg_secondary
                })
                .wrapping(text::Wrapping::None),
            progress_bar,
        ]
        .spacing(3)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding {
        top: 6.0_f32,
        right: 4.0_f32,
        bottom: 4.0_f32,
        left: 4.0_f32,
    })
    .on_press(Message::SoundpadTrigger(idx))
    .style(move |_theme, status| match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: palette.fg_primary,
            border: Border::default(),
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(Color::from_rgba(
                1.0_f32, 1.0_f32, 1.0_f32, 0.06_f32,
            ))),
            text_color: Color::WHITE,
            border: Border::default(),
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(Color::from_rgba(
                1.0_f32,
                if playing { 0.07_f32 } else { 1.0_f32 },
                if playing { 0.10_f32 } else { 1.0_f32 },
                0.24_f32,
            ))),
            text_color: Color::WHITE,
            border: Border::default(),
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style::default(),
    });

    // Индивидуальный ползунок громкости прямо внизу каждого пэда
    let vol_bar = compact_tension_slider(
        format!("{:.0}%", pad.volume_pct),
        pad.volume_pct,
        0.0_f32,
        150.0_f32,
        pad.volume_pct > 110.0_f32,
        palette,
        fonts,
        move |v| Message::SoundpadPadVolumeChanged(idx, v),
    );

    let card = container(
        column![top_row, trigger_btn, vol_bar]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(CARD_H))
    .padding(Padding::new(8.0_f32))
    .style(move |_theme| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.0_f32,
            0.0_f32,
            0.0_f32,
            if playing { 0.25_f32 } else { 0.48_f32 },
        ))),
        text_color: Some(palette.fg_primary),
        border: Border {
            color: border_c,
            width: if playing || selected || is_capturing {
                1.5_f32
            } else {
                1.0_f32
            },
            radius: 0.0_f32.into(),
        },
        shadow: Shadow::default(),
    });

    stack![bg, card]
        .width(Length::Fill)
        .height(Length::Fixed(CARD_H))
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