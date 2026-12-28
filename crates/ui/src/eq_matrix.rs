use iced::alignment::{Horizontal, Vertical};
use iced::mouse;
use iced::widget::canvas::event::Status;
use iced::widget::canvas::{self, Event, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use monolith_dsp::DEFAULT_EQ_BANDS;

use crate::dither::draw_bayer_rect;
use crate::i18n::Lang;
use crate::theme::{Palette, UiFonts};

#[derive(Debug, Default)]
pub struct DotMatrixEqState {
    dragging: bool,
    active_band: Option<usize>,
}

pub struct DotMatrixEq<'a, Message> {
    pub gains_db: [f32; 10],
    pub spectrum: [f32; 10],
    pub gate_open: bool,
    pub overdrive: bool,
    pub bypass: bool,
    pub lang: Lang,
    pub palette: Palette,
    pub fonts: UiFonts,
    pub on_band_change: Box<dyn Fn(usize, f32) -> Message + 'a>,
}

impl<'a, Message> DotMatrixEq<'a, Message> {
    fn plot_rect(bounds: Rectangle) -> Rectangle {
        let pad_x = 12.0_f32;
        let top = 24.0_f32;
        let bottom = 36.0_f32;
        Rectangle::new(
            Point::new(pad_x, top),
            Size::new(
                (bounds.width - pad_x * 2.0_f32).max(100.0_f32),
                (bounds.height - top - bottom).max(80.0_f32),
            ),
        )
    }

    fn hit_band_and_gain(&self, bounds: Rectangle, cursor_pos: Point) -> (usize, f32) {
        let plot = Self::plot_rect(bounds);
        let local_x = (cursor_pos.x - bounds.x - plot.x).clamp(0.0_f32, plot.width - 0.01_f32);
        let band_w = plot.width / 10.0_f32;
        let band = ((local_x / band_w).floor() as usize).min(9);

        let local_y = cursor_pos.y - bounds.y;
        let cy = plot.y + plot.height * 0.5_f32;
        let half_h = (plot.height * 0.5_f32 - 8.0_f32).max(16.0_f32);

        let dist_norm = ((local_y - cy).abs() / half_h).clamp(0.0_f32, 1.0_f32);
        let gain_db = (dist_norm * 36.0_f32 - 18.0_f32).clamp(-18.0_f32, 18.0_f32);
        (band, gain_db)
    }
}

impl<'a, Message> canvas::Program<Message> for DotMatrixEq<'a, Message> {
    type State = DotMatrixEqState;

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
                        let (band, gain) = self.hit_band_and_gain(bounds, pos);
                        state.active_band = Some(band);
                        return (Status::Captured, Some((self.on_band_change)(band, gain)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(pos) = cursor.position() {
                    if bounds.contains(pos) {
                        let (band, _) = self.hit_band_and_gain(bounds, pos);
                        return (Status::Captured, Some((self.on_band_change)(band, 0.0_f32)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging {
                    if let Some(pos) = cursor.position() {
                        let (band, gain) = self.hit_band_and_gain(bounds, pos);
                        state.active_band = Some(band);
                        return (Status::Captured, Some((self.on_band_change)(band, gain)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    state.active_band = None;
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
        let plot = Self::plot_rect(bounds);
        let band_w = plot.width / 10.0_f32;
        let cy = plot.y + plot.height * 0.5_f32;
        let half_h = (plot.height * 0.5_f32 - 8.0_f32).max(16.0_f32);

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_base);
        draw_bayer_rect(
            &mut frame,
            plot,
            0.16_f32,
            6.0_f32,
            1.2_f32,
            self.palette.dither_dot,
        );

        let zones: [(&str, usize, usize); 5] = [
            (self.lang.pick("SUB", "СУББАС"), 0, 1),
            (self.lang.pick("PLOSIVES P/B", "ВЗРЫВНЫЕ П/Б"), 1, 3),
            (self.lang.pick("VOCAL MID", "ВОКАЛ"), 3, 7),
            (self.lang.pick("SIBILANCE S/SH", "ШИПЯЩИЕ С/Ш"), 7, 9),
            (self.lang.pick("AIR", "ВЕРХА"), 9, 10),
        ];
        for (label, start_b, end_b) in zones {
            let zx = plot.x + (start_b as f32 + end_b as f32) * 0.5_f32 * band_w;
            frame.fill_text(Text {
                content: String::from(label),
                position: Point::new(zx, 12.0_f32),
                color: self.palette.fg_muted,
                size: 10.0_f32.into(),
                font: self.fonts.mono_bold,
                horizontal_alignment: Horizontal::Center,
                vertical_alignment: Vertical::Center,
                ..Text::default()
            });
        }

        let hovered_band = cursor.position_in(bounds).and_then(|local| {
            if local.x >= plot.x
                && local.x <= plot.x + plot.width
                && local.y >= plot.y
                && local.y <= plot.y + plot.height
            {
                let idx = ((local.x - plot.x) / band_w).floor() as usize;
                Some(idx.min(9))
            } else {
                None
            }
        });

        let dot_w = 4.0_f32;
        let dot_h = 3.0_f32;
        let row_step = 6.0_f32;
        let max_rows = (half_h / row_step).floor().max(4.0_f32) as usize;

        let mut upper_pts = Vec::with_capacity(10);
        let mut lower_pts = Vec::with_capacity(10);

        for i in 0..10 {
            let bx = plot.x + (i as f32) * band_w;
            let bcx = bx + band_w * 0.5_f32;
            let is_focused = state.active_band == Some(i) || hovered_band == Some(i);

            if is_focused {
                frame.fill_rectangle(
                    Point::new(bx + 1.0_f32, plot.y),
                    Size::new((band_w - 2.0_f32).max(1.0_f32), plot.height),
                    Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.04_f32),
                );
            }

            if i > 0 {
                let div = Path::line(
                    Point::new(bx, plot.y),
                    Point::new(bx, plot.y + plot.height),
                );
                frame.stroke(
                    &div,
                    Stroke::default()
                        .with_color(Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.24_f32))
                        .with_width(1.0_f32),
                );
            }

            let energy = self.spectrum[i].clamp(0.0_f32, 1.25_f32);
            let sub_cols = 3usize;
            let sub_span = (band_w - 18.0_f32).max(12.0_f32);
            let sub_step = sub_span / (sub_cols as f32);

            for sc in 0..sub_cols {
                let shape = if sc == 1 { 1.0_f32 } else { 0.82_f32 };
                let col_energy = (energy * shape).clamp(0.0_f32, 1.25_f32);
                let active_rows = ((col_energy * (max_rows as f32)).round() as usize).min(max_rows);
                let cx = bcx + ((sc as f32) - 1.0_f32) * sub_step;

                for r in 0..max_rows {
                    let dy = (r as f32) * row_step + 3.0_f32;
                    let is_lit = r < active_rows;
                    let ratio = (r as f32) / (max_rows as f32);

                    let dot_color = if !is_lit {
                        if (r + sc + i) % 2 == 0 {
                            Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.06_f32)
                        } else {
                            continue;
                        }
                    } else if self.bypass {
                        Color::from_rgba(0.65_f32, 0.65_f32, 0.70_f32, 0.45_f32)
                    } else if !self.gate_open {
                        if (r + sc) % 2 == 0 {
                            Color::from_rgba(0.65_f32, 0.65_f32, 0.72_f32, 0.30_f32)
                        } else {
                            Color::from_rgba(0.45_f32, 0.45_f32, 0.50_f32, 0.16_f32)
                        }
                    } else if ratio > 0.80_f32 || (self.overdrive && ratio > 0.65_f32) {
                        self.palette.signal_red
                    } else {
                        Color::WHITE
                    };

                    frame.fill_rectangle(
                        Point::new(cx - dot_w * 0.5_f32, cy - dy - dot_h),
                        Size::new(dot_w, dot_h),
                        dot_color,
                    );
                    frame.fill_rectangle(
                        Point::new(cx - dot_w * 0.5_f32, cy + dy),
                        Size::new(dot_w, dot_h),
                        dot_color,
                    );
                }
            }

            let gain = self.gains_db[i].clamp(-18.0_f32, 18.0_f32);
            let level_t = ((gain + 18.0_f32) / 36.0_f32).clamp(0.0_f32, 1.0_f32);
            let offset = level_t * half_h;
            let y_up = cy - offset;
            let y_dn = cy + offset;
            upper_pts.push(Point::new(bcx, y_up));
            lower_pts.push(Point::new(bcx, y_dn));

            let bar_w = (band_w - 14.0_f32).max(16.0_f32);
            let bar_x = bcx - bar_w * 0.5_f32;
            let bar_color = if self.overdrive && gain > 8.0_f32 {
                self.palette.signal_red
            } else if is_focused {
                Color::WHITE
            } else {
                Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.88_f32)
            };

            let bar_h = if is_focused { 3.0_f32 } else { 2.0_f32 };
            frame.fill_rectangle(
                Point::new(bar_x, y_up - bar_h * 0.5_f32),
                Size::new(bar_w, bar_h),
                bar_color,
            );
            frame.fill_rectangle(
                Point::new(bar_x, y_dn - bar_h * 0.5_f32),
                Size::new(bar_w, bar_h),
                bar_color,
            );

            frame.fill_text(Text {
                content: String::from(DEFAULT_EQ_BANDS[i].label),
                position: Point::new(bcx, plot.y + plot.height + 11.0_f32),
                color: if is_focused {
                    Color::WHITE
                } else {
                    self.palette.fg_secondary
                },
                size: 11.0_f32.into(),
                font: self.fonts.mono_bold,
                horizontal_alignment: Horizontal::Center,
                vertical_alignment: Vertical::Center,
                ..Text::default()
            });

            let db_str = if gain.abs() < 0.05_f32 {
                String::from("0.0")
            } else {
                format!("{:+.1}", gain)
            };
            frame.fill_text(Text {
                content: db_str,
                position: Point::new(bcx, plot.y + plot.height + 25.0_f32),
                color: if gain > 8.0_f32 && self.overdrive {
                    self.palette.signal_red
                } else if gain.abs() > 0.1_f32 {
                    self.palette.fg_primary
                } else {
                    self.palette.fg_muted
                },
                size: 10.0_f32.into(),
                font: self.fonts.mono,
                horizontal_alignment: Horizontal::Center,
                vertical_alignment: Vertical::Center,
                ..Text::default()
            });
        }

        let upper_curve = Path::new(|b| {
            if let Some(first) = upper_pts.first() {
                b.move_to(*first);
                for p in &upper_pts[1..] {
                    b.line_to(*p);
                }
            }
        });
        let lower_curve = Path::new(|b| {
            if let Some(first) = lower_pts.first() {
                b.move_to(*first);
                for p in &lower_pts[1..] {
                    b.line_to(*p);
                }
            }
        });
        let curve_color = if self.overdrive {
            Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, 0.70_f32)
        } else {
            Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.45_f32)
        };
        frame.stroke(
            &upper_curve,
            Stroke::default().with_color(curve_color).with_width(1.2_f32),
        );
        frame.stroke(
            &lower_curve,
            Stroke::default()
                .with_color(Color::from_rgba(
                    curve_color.r,
                    curve_color.g,
                    curve_color.b,
                    0.30_f32,
                ))
                .with_width(1.0_f32),
        );

        let axis = Path::line(
            Point::new(plot.x, cy),
            Point::new(plot.x + plot.width, cy),
        );
        frame.stroke(
            &axis,
            Stroke::default()
                .with_color(Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.55_f32))
                .with_width(1.0_f32),
        );

        let border = Path::rectangle(
            Point::new(0.5_f32, 0.5_f32),
            Size::new(
                (bounds.width - 1.0_f32).max(1.0_f32),
                (bounds.height - 1.0_f32).max(1.0_f32),
            ),
        );
        frame.stroke(
            &border,
            Stroke::default()
                .with_color(if self.overdrive {
                    self.palette.signal_red
                } else {
                    self.palette.border_dim
                })
                .with_width(1.0_f32),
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
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}