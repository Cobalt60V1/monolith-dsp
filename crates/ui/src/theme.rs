use iced::font::{Family, Stretch, Style, Weight};
use iced::{Color, Font, Theme};
use monolith_dsp::DriveMode;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub overdrive: bool,
    pub bg_base: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border_dim: Color,
    pub border_strong: Color,
    pub fg_primary: Color,
    pub fg_secondary: Color,
    pub fg_muted: Color,
    pub signal_red: Color,
    pub signal_red_dim: Color,
    pub dither_dot: Color,
}

impl Palette {
    pub fn from_mode(mode: DriveMode) -> Self {
        match mode {
            DriveMode::Clean => Self {
                overdrive: false,
                bg_base: Color::BLACK,
                bg_surface: Color::from_rgb8(0x0C, 0x0C, 0x0E),
                bg_elevated: Color::from_rgb8(0x14, 0x14, 0x16),
                border_dim: Color::from_rgb8(0x2A, 0x2A, 0x2E),
                border_strong: Color::WHITE,
                fg_primary: Color::WHITE,
                fg_secondary: Color::from_rgb8(0xB4, 0xB4, 0xBC),
                fg_muted: Color::from_rgb8(0x5E, 0x5E, 0x66),
                signal_red: Color::from_rgb8(0xFF, 0x12, 0x1A),
                signal_red_dim: Color::from_rgb8(0x7A, 0x0A, 0x0F),
                dither_dot: Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.20_f32),
            },
            DriveMode::Overdrive => Self {
                overdrive: true,
                bg_base: Color::from_rgb8(0x18, 0x00, 0x03),
                bg_surface: Color::from_rgb8(0x22, 0x00, 0x05),
                bg_elevated: Color::from_rgb8(0x2E, 0x04, 0x0A),
                border_dim: Color::from_rgb8(0x5C, 0x12, 0x1A),
                border_strong: Color::from_rgb8(0xFF, 0x12, 0x1A),
                fg_primary: Color::WHITE,
                fg_secondary: Color::from_rgb8(0xE8, 0xB8, 0xBC),
                fg_muted: Color::from_rgb8(0x8E, 0x3A, 0x42),
                signal_red: Color::from_rgb8(0xFF, 0x12, 0x1A),
                signal_red_dim: Color::from_rgb8(0x9C, 0x0C, 0x12),
                dither_dot: Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, 0.28_f32),
            },
        }
    }

    pub fn iced_theme(self) -> Theme {
        Theme::custom(
            String::from("MonolithOLED"),
            iced::theme::Palette {
                background: self.bg_base,
                text: self.fg_primary,
                primary: self.signal_red,
                success: self.fg_primary,
                danger: self.signal_red,
            },
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct UiFonts {
    pub display: Font,
    pub mono: Font,
    pub mono_bold: Font,
}

impl UiFonts {
    pub fn resolve(has_oswald: bool, has_jetbrains: bool) -> Self {
        let display = if has_oswald {
            Font {
                family: Family::Name("Oswald"),
                weight: Weight::Bold,
                stretch: Stretch::Normal,
                style: Style::Normal,
            }
        } else {
            Font {
                family: Family::Name("Impact"),
                weight: Weight::Normal,
                stretch: Stretch::Condensed,
                style: Style::Normal,
            }
        };

        let mono_family = if has_jetbrains {
            Family::Name("JetBrains Mono")
        } else {
            Family::Name("Consolas")
        };

        Self {
            display,
            mono: Font {
                family: mono_family,
                weight: Weight::Normal,
                stretch: Stretch::Normal,
                style: Style::Normal,
            },
            mono_bold: Font {
                family: mono_family,
                weight: Weight::Bold,
                stretch: Stretch::Normal,
                style: Style::Normal,
            },
        }
    }
}