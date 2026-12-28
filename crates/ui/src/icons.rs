use iced::widget::svg;
use iced::{Color, Length};

pub const MIC_EQ: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" stroke-linejoin="miter"><rect x="9" y="3" width="6" height="11"/><path d="M5 11v2a7 7 0 0 0 14 0v-2"/><line x1="12" y1="20" x2="12" y2="22"/><line x1="8" y1="22" x2="16" y2="22"/></svg>"#;

pub const VOICE_FX: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><line x1="3" y1="12" x2="6" y2="12"/><line x1="6" y1="7" x2="6" y2="17"/><line x1="10" y1="4" x2="10" y2="20"/><line x1="14" y1="8" x2="14" y2="16"/><line x1="18" y1="6" x2="18" y2="18"/><line x1="18" y1="12" x2="21" y2="12"/></svg>"#;

pub const MIXER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><line x1="5" y1="3" x2="5" y2="21"/><rect x="3" y="7" width="4" height="4" fill="currentColor"/><line x1="12" y1="3" x2="12" y2="21"/><rect x="10" y="13" width="4" height="4" fill="currentColor"/><line x1="19" y1="3" x2="19" y2="21"/><rect x="17" y="5" width="4" height="4" fill="currentColor"/></svg>"#;

pub const SOUNDPAD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/><rect x="14" y="14" width="7" height="7" fill="currentColor"/></svg>"#;

pub const OUTPUT_EQ: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><path d="M4 14v-2a8 8 0 0 1 16 0v2"/><rect x="3" y="14" width="4" height="7"/><rect x="17" y="14" width="4" height="7"/></svg>"#;

pub const PRO_BOLT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><polygon points="13,2 4,14 11,14 10,22 20,10 13,10"/></svg>"#;

pub const OVERDRIVE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><polygon points="12,3 22,20 2,20"/><line x1="12" y1="9" x2="12" y2="14"/><rect x="11.2" y="16.2" width="1.6" height="1.6" fill="currentColor"/></svg>"#;

pub const BYPASS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><path d="M18 6a8 8 0 1 1-12 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>"#;

pub const TRAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><polyline points="4,15 4,20 20,20 20,15"/><line x1="12" y1="4" x2="12" y2="15"/><polyline points="8,11 12,15 16,11"/></svg>"#;

pub const LANG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><rect x="3" y="3" width="18" height="18"/><line x1="3" y1="12" x2="21" y2="12"/><line x1="12" y1="3" x2="12" y2="21"/><line x1="7" y1="3" x2="7" y2="21"/><line x1="17" y1="3" x2="17" y2="21"/></svg>"#;

pub const DENOISE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><polygon points="12,2 15,9 22,12 15,15 12,22 9,15 2,12 9,9"/></svg>"#;

pub const REC_DOT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="4" width="16" height="16"/><rect x="9" y="9" width="6" height="6" fill="currentColor"/></svg>"#;

pub const PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><polygon points="6,4 20,12 6,20"/></svg>"#;

pub const STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><rect x="5" y="5" width="14" height="14"/></svg>"#;

pub const RESET: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square"><polyline points="3,6 3,12 9,12"/><path d="M5,12a8,8 0 1,1 2,5.5"/></svg>"#;

pub fn render<'a>(bytes: &'static [u8], size: f32, color: Color) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}