use std::f32::consts::{PI, TAU};

use iced::mouse;
use iced::widget::canvas::event::Status;
use iced::widget::canvas::{self, Event, Frame, Geometry, Path, Stroke};
use iced::widget::{column, text};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::dither::bayer4;
use crate::theme::{Palette, UiFonts};
use crate::widgets::hint_label;

#[derive(Debug, Default)]
pub struct DitherKnobState {
    dragging: bool,
    last_norm: f32,
    limit_hit: i8,
}

pub struct DitherKnobCanvas<'a, Message> {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub default_value: f32,
    pub bipolar: bool,
    pub danger_accent: bool,
    pub palette: Palette,
    pub on_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message> DitherKnobCanvas<'a, Message> {
    const START_ANGLE: f32 = 0.75_f32 * PI;
    const SWEEP_ANGLE: f32 = 1.5_f32 * PI;

    fn norm(&self) -> f32 {
        let span = (self.max - self.min).max(0.0001_f32);
        ((self.value - self.min) / span).clamp(0.0_f32, 1.0_f32)
    }

    fn angle_to_norm(bounds: Rectangle, pos: Point) -> Option<(f32, i8)> {
        let cx = bounds.x + bounds.width * 0.5_f32;
        let cy = bounds.y + bounds.height * 0.5_f32;
        let dx = pos.x - cx;
        let dy = pos.y - cy;

        // Игнорируем центр крутилки радиусом < 4 px, чтобы указатель не дёргался
        if dx * dx + dy * dy < 16.0_f32 {
            return None;
        }

        let ang = dy.atan2(dx);
        let rel = (ang - Self::START_ANGLE).rem_euclid(TAU);

        if rel <= Self::SWEEP_ANGLE {
            Some((rel / Self::SWEEP_ANGLE, 0))
        } else if rel < Self::SWEEP_ANGLE + 0.25_f32 * PI {
            Some((1.0_f32, 1))
        } else {
            Some((0.0_f32, -1))
        }
    }

    fn norm_to_value(&self, t: f32) -> f32 {
        self.min + t.clamp(0.0_f32, 1.0_f32) * (self.max - self.min)
    }
}

impl<'a, Message> canvas::Program<Message> for DitherKnobCanvas<'a, Message> {
    type State = DitherKnobState;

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
                        if let Some((t, lim)) = Self::angle_to_norm(bounds, pos) {
                            state.last_norm = t;
                            state.limit_hit = lim;
                            return (Status::Captured, Some((self.on_change)(self.norm_to_value(t))));
                        }
                        state.last_norm = self.norm();
                        state.limit_hit = 0;
                        return (Status::Captured, None);
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(pos) = cursor.position() {
                    if bounds.contains(pos) {
                        return (Status::Captured, Some((self.on_change)(self.default_value)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging {
                    if let Some(pos) = cursor.position() {
                        if let Some((raw_t, raw_lim)) = Self::angle_to_norm(bounds, pos) {
                            // Защита от перескока 100% <-> 0% через нижнюю мёртвую зону
                            let (t, lim) = if state.last_norm > 0.75_f32 && raw_t < 0.25_f32 {
                                (1.0_f32, 1)
                            } else if state.last_norm < 0.25_f32 && raw_t > 0.75_f32 {
                                (0.0_f32, -1)
                            } else {
                                (raw_t, raw_lim)
                            };
                            state.last_norm = t;
                            state.limit_hit = lim;
                            return (Status::Captured, Some((self.on_change)(self.norm_to_value(t))));
                        }
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    state.limit_hit = 0;
                    return (Status::Captured, None);
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) {
                    let dir = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y,
                        mouse::ScrollDelta::Pixels { y, .. } => y / 40.0_f32,
                    };
                    if dir.abs() > 0.001_f32 {
                        let next_t = (self.norm() + dir.signum() * 0.025_f32).clamp(0.0_f32, 1.0_f32);
                        state.last_norm = next_t;
                        return (Status::Captured, Some((self.on_change)(self.norm_to_value(next_t))));
                    }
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
        let cx = bounds.width * 0.5_f32;
        let cy = bounds.height * 0.5_f32;
        let center = Point::new(cx, cy);
        let r_max = (bounds.width.min(bounds.height) * 0.5_f32 - 3.0_f32).max(16.0_f32);
        let r_ticks = r_max - 2.0_f32;
        let r_body = (r_max - 11.0_f32).max(12.0_f32);

        let norm = self.norm();
        let accent = if self.danger_accent || self.palette.overdrive {
            self.palette.signal_red
        } else {
            self.palette.fg_primary
        };

        let tick_count = 25usize;
        for i in 0..tick_count {
            let t = (i as f32) / ((tick_count - 1) as f32);
            let angle = Self::START_ANGLE + t * Self::SWEEP_ANGLE;
            let px = cx + r_ticks * angle.cos();
            let py = cy + r_ticks * angle.sin();

            let is_lit = if self.bipolar {
                if norm >= 0.5_f32 {
                    t >= 0.5_f32 - 0.01_f32 && t <= norm + 0.01_f32
                } else {
                    t >= norm - 0.01_f32 && t <= 0.5_f32 + 0.01_f32
                }
            } else {
                t <= norm + 0.01_f32
            };

            let is_limit_flash = (i == 0 && state.limit_hit < 0)
                || (i == tick_count - 1 && state.limit_hit > 0);

            let (sz, color) = if is_limit_flash {
                (
                    4.0_f32,
                    if i == tick_count - 1 {
                        self.palette.signal_red
                    } else {
                        Color::WHITE
                    },
                )
            } else if is_lit {
                (2.6_f32, accent)
            } else if i == 0 || i == tick_count - 1 || (self.bipolar && i == tick_count / 2) {
                (2.2_f32, self.palette.fg_muted)
            } else {
                (1.8_f32, self.palette.border_dim)
            };

            frame.fill_rectangle(
                Point::new(px - sz * 0.5_f32, py - sz * 0.5_f32),
                Size::new(sz, sz),
                color,
            );
        }

        let body = Path::circle(center, r_body);
        frame.fill(&body, self.palette.bg_base);

        let step = 4.0_f32;
        let inner_r = (r_body - 3.0_f32).max(4.0_f32);
        let inner_r2 = inner_r * inner_r;
        let min_x = cx - inner_r;
        let min_y = cy - inner_r;
        let cells = ((inner_r * 2.0_f32) / step).ceil() as u32;
        let dot_color = if self.danger_accent || self.palette.overdrive {
            Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, 0.42_f32)
        } else {
            Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.30_f32)
        };

        for gy in 0..=cells {
            let py = min_y + (gy as f32) * step;
            let dy = py - cy;
            for gx in 0..=cells {
                let px = min_x + (gx as f32) * step;
                let dx = px - cx;
                if dx * dx + dy * dy <= inner_r2 {
                    let shade = (0.16_f32 + 0.36_f32 * norm - (dy / inner_r) * 0.14_f32)
                        .clamp(0.06_f32, 0.72_f32);
                    if shade > bayer4(gx, gy) {
                        frame.fill_rectangle(
                            Point::new(px - 0.7_f32, py - 0.7_f32),
                            Size::new(1.4_f32, 1.4_f32),
                            dot_color,
                        );
                    }
                }
            }
        }

        let hovered = cursor.is_over(bounds);
        let ring_color = if state.dragging {
            Color::WHITE
        } else if hovered {
            accent
        } else if self.danger_accent || self.palette.overdrive {
            self.palette.signal_red
        } else {
            self.palette.border_strong
        };
        frame.stroke(
            &body,
            Stroke::default()
                .with_color(ring_color)
                .with_width(if state.dragging || hovered { 2.0_f32 } else { 1.2_f32 }),
        );

        let cur_angle = Self::START_ANGLE + norm * Self::SWEEP_ANGLE;
        let p_in = Point::new(
            cx + (r_body * 0.25_f32) * cur_angle.cos(),
            cy + (r_body * 0.25_f32) * cur_angle.sin(),
        );
        let p_out = Point::new(
            cx + (r_body - 2.0_f32) * cur_angle.cos(),
            cy + (r_body - 2.0_f32) * cur_angle.sin(),
        );
        frame.stroke(
            &Path::line(p_in, p_out),
            Stroke::default().with_color(accent).with_width(2.6_f32),
        );

        frame.fill_rectangle(
            Point::new(cx - 3.0_f32, cy - 3.0_f32),
            Size::new(6.0_f32, 6.0_f32),
            if state.dragging { accent } else { Color::BLACK },
        );
        frame.stroke(
            &Path::rectangle(
                Point::new(cx - 3.0_f32, cy - 3.0_f32),
                Size::new(6.0_f32, 6.0_f32),
            ),
            Stroke::default().with_color(accent).with_width(1.0_f32),
        );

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
pub fn dither_knob<'a, Message: 'a>(
    label: &str,
    value_text: String,
    value: f32,
    min: f32,
    max: f32,
    default_value: f32,
    bipolar: bool,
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

    let dial = iced::widget::canvas(DitherKnobCanvas {
        value,
        min,
        max,
        default_value,
        bipolar,
        danger_accent,
        palette,
        on_change: Box::new(on_change),
    })
    .width(Length::Fixed(96.0_f32))
    .height(Length::Fixed(96.0_f32));

    column![
        title_el,
        dial,
        text(value_text)
            .font(fonts.mono_bold)
            .size(13.0_f32)
            .color(if danger_accent {
                palette.signal_red
            } else {
                palette.fg_primary
            })
            .wrapping(text::Wrapping::None),
    ]
    .spacing(6)
    .align_x(Alignment::Center)
    .into()
}