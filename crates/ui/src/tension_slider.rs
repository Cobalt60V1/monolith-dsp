use std::time::Instant;

use iced::mouse;
use iced::widget::canvas::event::Status;
use iced::widget::canvas::{self, Event, Frame, Geometry, Path, Stroke};
use iced::widget::{column, row, text, Space};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::dither::draw_bayer_rect;
use crate::theme::{Palette, UiFonts};
use crate::widgets::hint_label;

#[derive(Debug, Default)]
pub struct TensionSliderState {
    dragging: bool,
    pull: f32,
    release_pull: f32,
    release_at: Option<Instant>,
}

pub struct TensionSliderCanvas<'a, Message> {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub danger_accent: bool,
    pub compact: bool,
    pub palette: Palette,
    pub on_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message> TensionSliderCanvas<'a, Message> {
    fn pad_x(&self) -> f32 {
        if self.compact { 6.0_f32 } else { 12.0_f32 }
    }

    fn norm(&self) -> f32 {
        let span = (self.max - self.min).max(0.0001_f32);
        ((self.value - self.min) / span).clamp(0.0_f32, 1.0_f32)
    }

    fn map_cursor(&self, bounds: Rectangle, cursor_pos: Point) -> (f32, f32) {
        let pad_x = self.pad_x();
        let track_w = (bounds.width - pad_x * 2.0_f32).max(16.0_f32);
        let local_x = cursor_pos.x - bounds.x;
        let raw_t = (local_x - pad_x) / track_w;

        let pull = if raw_t < 0.0_f32 {
            let over = -raw_t;
            -(over / (0.35_f32 + over)).clamp(0.0_f32, 1.0_f32)
        } else if raw_t > 1.0_f32 {
            let over = raw_t - 1.0_f32;
            (over / (0.35_f32 + over)).clamp(0.0_f32, 1.0_f32)
        } else {
            0.0_f32
        };

        let clamped_t = raw_t.clamp(0.0_f32, 1.0_f32);
        let val = self.min + clamped_t * (self.max - self.min);
        (val, pull)
    }
}

impl<'a, Message> canvas::Program<Message> for TensionSliderCanvas<'a, Message> {
    type State = TensionSliderState;

    fn update(
        &self,
        state: &mut Self::State,
        event: Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (Status, Option<Message>) {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position() {
                    if bounds.contains(pos) {
                        state.dragging = true;
                        state.release_at = None;
                        let (val, pull) = self.map_cursor(bounds, pos);
                        state.pull = pull;
                        return (Status::Captured, Some((self.on_change)(val)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging {
                    if let Some(pos) = cursor.position() {
                        let (val, pull) = self.map_cursor(bounds, pos);
                        state.pull = pull;
                        return (Status::Captured, Some((self.on_change)(val)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    if state.pull.abs() > 0.01_f32 {
                        state.release_pull = state.pull;
                        state.release_at = Some(Instant::now());
                    }
                    state.pull = 0.0_f32;
                    return (Status::Captured, None);
                }
                (Status::Ignored, None)
            }
            _ => (Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pad_x = self.pad_x();
        let base_w = (bounds.width - pad_x * 2.0_f32).max(16.0_f32);
        let cy = bounds.height * 0.5_f32;

        let active_pull = if state.dragging {
            state.pull
        } else if let Some(t0) = state.release_at {
            let dt = t0.elapsed().as_secs_f32();
            if dt < 0.28_f32 {
                state.release_pull * (-16.0_f32 * dt).exp() * (38.0_f32 * dt).cos()
            } else {
                0.0_f32
            }
        } else {
            0.0_f32
        };

        let mag = active_pull.abs().min(1.0_f32);
        let stretch_px = active_pull * (if self.compact { 4.5_f32 } else { 9.0_f32 });
        let base_h = if self.compact { 4.0_f32 } else { 6.0_f32 };
        let track_h = base_h - (if self.compact { 1.5_f32 } else { 2.6_f32 }) * mag;

        let x_left = if stretch_px < 0.0_f32 {
            pad_x + stretch_px
        } else {
            pad_x
        };
        let x_right = if stretch_px > 0.0_f32 {
            pad_x + base_w + stretch_px
        } else {
            pad_x + base_w
        };
        let track_w = (x_right - x_left).max(8.0_f32);
        let track_y = cy - track_h * 0.5_f32;

        if !self.compact {
            let ticks = 10;
            let tick_stroke = Stroke::default()
                .with_color(self.palette.border_dim)
                .with_width(1.0_f32);
            for i in 0..=ticks {
                let tx = pad_x + (i as f32 / ticks as f32) * base_w;
                let th = if i == 0 || i == ticks || i == ticks / 2 {
                    4.0_f32
                } else {
                    2.0_f32
                };
                let line = Path::line(
                    Point::new(tx, cy + 10.0_f32),
                    Point::new(tx, cy + 10.0_f32 + th),
                );
                frame.stroke(&line, tick_stroke);
            }
        }

        let track_rect = Rectangle::new(Point::new(x_left, track_y), Size::new(track_w, track_h));
        frame.fill_rectangle(track_rect.position(), track_rect.size(), self.palette.bg_base);
        draw_bayer_rect(
            &mut frame,
            track_rect,
            0.35_f32,
            3.0_f32,
            1.2_f32,
            self.palette.dither_dot,
        );

        let accent = if self.danger_accent || self.palette.overdrive {
            self.palette.signal_red
        } else {
            self.palette.fg_primary
        };

        let norm = self.norm();
        let fill_w = (norm * track_w).max(0.0_f32);
        if fill_w > 0.5_f32 {
            frame.fill_rectangle(
                Point::new(x_left, track_y),
                Size::new(fill_w, track_h),
                accent,
            );
        }

        let track_border = Path::rectangle(track_rect.position(), track_rect.size());
        frame.stroke(
            &track_border,
            Stroke::default()
                .with_color(if mag > 0.08_f32 {
                    accent
                } else {
                    self.palette.border_dim
                })
                .with_width(1.0_f32),
        );

        if active_pull < -0.06_f32 {
            let flash_c = if self.danger_accent {
                self.palette.signal_red
            } else {
                Color::WHITE
            };
            frame.fill_rectangle(
                Point::new(1.0_f32, cy - 2.0_f32),
                Size::new(3.0_f32, 4.0_f32),
                flash_c,
            );
        } else if active_pull > 0.06_f32 {
            frame.fill_rectangle(
                Point::new(bounds.width - 4.0_f32, cy - 2.0_f32),
                Size::new(3.0_f32, 4.0_f32),
                self.palette.signal_red,
            );
        }

        let (thumb_w, thumb_h) = if self.compact {
            (6.0_f32, 12.0_f32)
        } else {
            (8.0_f32, 18.0_f32)
        };
        let thumb_cx = x_left + norm * track_w;
        let thumb_pos = Point::new(thumb_cx - thumb_w * 0.5_f32, cy - thumb_h * 0.5_f32);
        let hovered = cursor.is_over(bounds);

        let thumb_fill = if state.dragging { accent } else { Color::BLACK };
        let thumb_border_c = if state.dragging || hovered {
            Color::WHITE
        } else {
            accent
        };

        frame.fill_rectangle(thumb_pos, Size::new(thumb_w, thumb_h), thumb_fill);
        let thumb_outline = Path::rectangle(thumb_pos, Size::new(thumb_w, thumb_h));
        frame.stroke(
            &thumb_outline,
            Stroke::default()
                .with_color(thumb_border_c)
                .with_width(if self.compact { 1.2_f32 } else { 1.5_f32 }),
        );

        if !self.compact {
            let notch_c = if state.dragging { Color::BLACK } else { accent };
            let notch = Path::line(
                Point::new(thumb_cx, cy - 4.0_f32),
                Point::new(thumb_cx, cy + 4.0_f32),
            );
            frame.stroke(
                &notch,
                Stroke::default().with_color(notch_c).with_width(1.0_f32),
            );
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tension_slider<'a, Message: 'a>(
    label: &str,
    value_text: String,
    value: f32,
    min: f32,
    max: f32,
    danger_accent: bool,
    palette: Palette,
    fonts: UiFonts,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    tension_slider_hint(
        label,
        value_text,
        value,
        min,
        max,
        danger_accent,
        None,
        palette,
        fonts,
        on_change,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn tension_slider_hint<'a, Message: 'a>(
    label: &str,
    value_text: String,
    value: f32,
    min: f32,
    max: f32,
    danger_accent: bool,
    tip: Option<&'static str>,
    palette: Palette,
    fonts: UiFonts,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    let title_el: Element<'a, Message> = match tip {
        Some(t) => hint_label(label, 11.0_f32, false, palette.fg_secondary, t, palette, fonts),
        None => text(label.to_uppercase())
            .font(fonts.mono_bold)
            .size(11.0_f32)
            .color(palette.fg_secondary)
            .wrapping(text::Wrapping::None)
            .into(),
    };

    let header = row![
        title_el,
        Space::new(Length::Fill, Length::Shrink),
        text(value_text)
            .font(fonts.mono_bold)
            .size(12.0_f32)
            .color(if danger_accent {
                palette.signal_red
            } else {
                palette.fg_primary
            })
            .wrapping(text::Wrapping::None),
    ]
    .align_y(Alignment::Center);

    let track = iced::widget::canvas(TensionSliderCanvas {
        value,
        min,
        max,
        danger_accent,
        compact: false,
        palette,
        on_change: Box::new(on_change),
    })
    .width(Length::Fill)
    .height(Length::Fixed(30.0_f32));

    column![header, track]
        .spacing(2)
        .width(Length::Fill)
        .into()
}

#[allow(clippy::too_many_arguments)]
pub fn compact_tension_slider<'a, Message: 'a>(
    value_text: String,
    value: f32,
    min: f32,
    max: f32,
    danger_accent: bool,
    palette: Palette,
    fonts: UiFonts,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    let track = iced::widget::canvas(TensionSliderCanvas {
        value,
        min,
        max,
        danger_accent,
        compact: true,
        palette,
        on_change: Box::new(on_change),
    })
    .width(Length::Fill)
    .height(Length::Fixed(18.0_f32));

    row![
        text("VOL")
            .font(fonts.mono_bold)
            .size(9.5_f32)
            .color(palette.fg_muted)
            .wrapping(text::Wrapping::None),
        track,
        text(value_text)
            .font(fonts.mono_bold)
            .size(10.0_f32)
            .color(if danger_accent {
                palette.signal_red
            } else {
                palette.fg_secondary
            })
            .wrapping(text::Wrapping::None),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}