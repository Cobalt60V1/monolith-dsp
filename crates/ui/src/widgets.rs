use iced::widget::{button, column, container, row, text, tooltip, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};

use crate::icons;
use crate::theme::{Palette, UiFonts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Clean,
    Overdrive,
    Active,
    Muted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintPos {
    Top,
    Bottom,
}

pub fn hint<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    tip: &'static str,
    pos: HintPos,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, M> {
    let tip_box = container(
        row![
            text("//")
                .font(fonts.mono_bold)
                .size(11.0_f32)
                .color(palette.signal_red)
                .wrapping(text::Wrapping::None),
            text(tip)
                .font(fonts.mono)
                .size(11.0_f32)
                .color(palette.fg_primary),
        ]
        .spacing(6)
        .align_y(Alignment::Start),
    )
    .max_width(320.0_f32)
    .padding(Padding {
        top: 6.0_f32,
        right: 10.0_f32,
        bottom: 6.0_f32,
        left: 10.0_f32,
    })
    .style(move |_theme| container::Style {
        background: Some(Background::Color(Color::BLACK)),
        text_color: Some(palette.fg_primary),
        border: Border {
            color: if palette.overdrive {
                palette.signal_red
            } else {
                palette.fg_primary
            },
            width: 1.0_f32,
            radius: 0.0_f32.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0_f32, 0.0_f32, 0.0_f32, 0.92_f32),
            offset: Vector::new(3.0_f32, 3.0_f32),
            blur_radius: 0.0_f32,
        },
    });

    let (tt_pos, gap) = match pos {
        HintPos::Top => (tooltip::Position::Top, 8.0_f32),
        HintPos::Bottom => (tooltip::Position::Bottom, 10.0_f32),
    };

    tooltip(content, tip_box, tt_pos)
        .gap(gap)
        .snap_within_viewport(true)
        .into()
}

pub fn hint_label<'a, M: 'a>(
    label: &str,
    size: f32,
    use_display_font: bool,
    color: Color,
    tip: &'static str,
    palette: Palette,
    fonts: UiFonts,
) -> Element<'a, M> {
    let font = if use_display_font {
        fonts.display
    } else {
        fonts.mono_bold
    };
    let q_badge = container(
        text("?")
            .font(fonts.mono_bold)
            .size(9.5_f32)
            .color(palette.fg_muted)
            .wrapping(text::Wrapping::None),
    )
    .padding(Padding {
        top: 0.0_f32,
        right: 4.0_f32,
        bottom: 0.0_f32,
        left: 4.0_f32,
    })
    .style(move |_theme| container::Style {
        background: Some(Background::Color(palette.bg_base)),
        border: Border {
            color: palette.border_dim,
            width: 1.0_f32,
            radius: 0.0_f32.into(),
        },
        ..container::Style::default()
    });

    let trigger = row![
        text(label.to_uppercase())
            .font(font)
            .size(size)
            .color(color)
            .wrapping(text::Wrapping::None),
        q_badge,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    hint(trigger, tip, HintPos::Top, palette, fonts)
}

pub fn status_badge<'a, M: Clone + 'a>(
    label: &str,
    kind: BadgeKind,
    palette: Palette,
    fonts: UiFonts,
    on_press: Option<M>,
) -> Element<'a, M> {
    let formatted = format!("[ {}. ]", label.to_uppercase());
    let (bg, fg, border_c) = match kind {
        BadgeKind::Clean => (Color::BLACK, palette.fg_primary, palette.fg_primary),
        BadgeKind::Overdrive => (palette.signal_red, Color::BLACK, palette.signal_red),
        BadgeKind::Active => (palette.bg_elevated, palette.fg_primary, palette.fg_primary),
        BadgeKind::Muted => (palette.bg_surface, palette.fg_muted, palette.border_dim),
    };

    let txt = text(formatted)
        .font(fonts.mono_bold)
        .size(12.0_f32)
        .color(fg)
        .wrapping(text::Wrapping::None);

    if let Some(msg) = on_press {
        button(txt)
            .padding(Padding {
                top: 5.0_f32,
                right: 10.0_f32,
                bottom: 5.0_f32,
                left: 10.0_f32,
            })
            .on_press(msg)
            .style(move |_theme, status| match status {
                button::Status::Active => button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: fg,
                    border: Border {
                        color: border_c,
                        width: 1.0_f32,
                        radius: 0.0_f32.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(if kind == BadgeKind::Overdrive {
                        palette.signal_red
                    } else {
                        palette.bg_elevated
                    })),
                    text_color: if kind == BadgeKind::Overdrive {
                        Color::BLACK
                    } else {
                        palette.fg_primary
                    },
                    border: Border {
                        color: if kind == BadgeKind::Overdrive {
                            Color::WHITE
                        } else {
                            palette.fg_primary
                        },
                        width: 1.0_f32,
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
                        color: palette.fg_primary,
                        width: 1.0_f32,
                        radius: 0.0_f32.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(palette.bg_surface)),
                    text_color: palette.fg_muted,
                    border: Border {
                        color: palette.border_dim,
                        width: 1.0_f32,
                        radius: 0.0_f32.into(),
                    },
                    shadow: Shadow::default(),
                },
            })
            .into()
    } else {
        container(txt)
            .padding(Padding {
                top: 5.0_f32,
                right: 10.0_f32,
                bottom: 5.0_f32,
                left: 10.0_f32,
            })
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg)),
                text_color: Some(fg),
                border: Border {
                    color: border_c,
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            })
            .into()
    }
}

pub fn mech_button<'a, M: Clone + 'a>(
    label: &str,
    icon_bytes: Option<&'static [u8]>,
    active: bool,
    danger: bool,
    palette: Palette,
    fonts: UiFonts,
    on_press: M,
) -> Element<'a, M> {
    let accent = if danger {
        palette.signal_red
    } else {
        palette.fg_primary
    };

    let fg = if active {
        Color::BLACK
    } else if danger {
        palette.signal_red
    } else {
        palette.fg_primary
    };

    let bg = if active { accent } else { palette.bg_surface };
    let border_c = if active || danger {
        accent
    } else {
        palette.border_dim
    };

    let mut content = row![].spacing(8).align_y(Alignment::Center);
    if let Some(svg_data) = icon_bytes {
        content = content.push(icons::render(svg_data, 14.0_f32, fg));
    }
    content = content.push(
        text(label.to_uppercase())
            .font(fonts.mono_bold)
            .size(12.0_f32)
            .color(fg)
            .wrapping(text::Wrapping::None),
    );

    button(content)
        .padding(Padding {
            top: 8.0_f32,
            right: 14.0_f32,
            bottom: 8.0_f32,
            left: 14.0_f32,
        })
        .on_press(on_press)
        .style(move |_theme, status| match status {
            button::Status::Active => button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    color: border_c,
                    width: 1.0_f32,
                    radius: 1.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Hovered => button::Style {
                background: Some(Background::Color(if active {
                    accent
                } else {
                    palette.bg_elevated
                })),
                text_color: fg,
                border: Border {
                    color: accent,
                    width: 1.0_f32,
                    radius: 1.0_f32.into(),
                },
                shadow: Shadow {
                    color: accent,
                    offset: Vector::new(1.0_f32, 1.0_f32),
                    blur_radius: 0.0_f32,
                },
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(accent)),
                text_color: Color::BLACK,
                border: Border {
                    color: Color::WHITE,
                    width: 1.0_f32,
                    radius: 1.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Disabled => button::Style {
                background: Some(Background::Color(palette.bg_surface)),
                text_color: palette.fg_muted,
                border: Border {
                    color: palette.border_dim,
                    width: 1.0_f32,
                    radius: 1.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
        })
        .into()
}

pub fn tab_button<'a, M: Clone + 'a>(
    number: &str,
    title: &str,
    icon_bytes: &'static [u8],
    selected: bool,
    palette: Palette,
    fonts: UiFonts,
    on_press: M,
) -> Element<'a, M> {
    let accent = if palette.overdrive {
        palette.signal_red
    } else {
        palette.fg_primary
    };

    let num_color = if selected {
        if palette.overdrive {
            palette.signal_red
        } else {
            palette.fg_secondary
        }
    } else {
        palette.fg_muted
    };

    let title_color = if selected {
        palette.fg_primary
    } else {
        palette.fg_secondary
    };

    let icon_color = if selected { accent } else { palette.fg_muted };

    let indicator_bar = container(Space::new(Length::Fill, Length::Fixed(2.0_f32))).style(
        move |_theme| container::Style {
            background: Some(Background::Color(if selected {
                accent
            } else {
                Color::TRANSPARENT
            })),
            ..container::Style::default()
        },
    );

    let inner = column![
        row![
            text(number.to_owned())
                .font(fonts.display)
                .size(20.0_f32)
                .color(num_color)
                .wrapping(text::Wrapping::None),
            text("·")
                .font(fonts.mono_bold)
                .size(14.0_f32)
                .color(palette.fg_muted)
                .wrapping(text::Wrapping::None),
            icons::render(icon_bytes, 14.0_f32, icon_color),
            text(title.to_owned())
                .font(fonts.display)
                .size(18.0_f32)
                .color(title_color)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        indicator_bar,
    ]
    .spacing(6);

    button(inner)
        .padding(Padding {
            top: 10.0_f32,
            right: 16.0_f32,
            bottom: 6.0_f32,
            left: 16.0_f32,
        })
        .on_press(on_press)
        .style(move |_theme, status| match status {
            button::Status::Active => button::Style {
                background: Some(Background::Color(if selected {
                    palette.bg_elevated
                } else {
                    palette.bg_surface
                })),
                text_color: title_color,
                border: Border {
                    color: if selected { accent } else { palette.border_dim },
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Hovered => button::Style {
                background: Some(Background::Color(palette.bg_elevated)),
                text_color: palette.fg_primary,
                border: Border {
                    color: accent,
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow {
                    color: accent,
                    offset: Vector::new(1.0_f32, 1.0_f32),
                    blur_radius: 0.0_f32,
                },
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(Color::BLACK)),
                text_color: palette.fg_primary,
                border: Border {
                    color: Color::WHITE,
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
            button::Status::Disabled => button::Style {
                background: Some(Background::Color(palette.bg_surface)),
                text_color: palette.fg_muted,
                border: Border {
                    color: palette.border_dim,
                    width: 1.0_f32,
                    radius: 0.0_f32.into(),
                },
                shadow: Shadow::default(),
            },
        })
        .into()
}

pub fn h_divider<'a, M: 'a>(color: Color) -> Element<'a, M> {
    container(Space::new(Length::Fill, Length::Fixed(1.0_f32)))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(color)),
            ..container::Style::default()
        })
        .into()
}

pub fn v_divider<'a, M: 'a>(color: Color) -> Element<'a, M> {
    container(Space::new(Length::Fixed(1.0_f32), Length::Fill))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(color)),
            ..container::Style::default()
        })
        .into()
}