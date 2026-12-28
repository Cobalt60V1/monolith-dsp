use iced::alignment::{Horizontal, Vertical};
use iced::mouse;
use iced::widget::canvas::event::Status;
use iced::widget::canvas::{self, Event, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use crate::dither::draw_bayer_rect;
use crate::theme::{Palette, UiFonts};

#[derive(Debug, Default)]
pub struct NoiseGateBarState {
    dragging: bool,
}

pub struct NoiseGateBar<'a, Message> {
    pub threshold_db: f32,
    pub level_db: f32,
    pub peak_db: f32,
    pub enabled: bool,
    pub gate_open: bool,
    pub overdrive: bool,
    pub palette: Palette,
    pub fonts: UiFonts,
    pub on_threshold_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message> NoiseGateBar<'a, Message> {
    const MIN_DB: f32 = -60.0_f32;
    const MAX_DB: f32 = 0.0_f32;

    fn bar_rect(bounds: Rectangle) -> Rectangle {
        let pad_x = 10.0_f32;
        Rectangle::new(
            Point::new(pad_x, 8.0_f32),
            Size::new((bounds.width - pad_x * 2.0_f32).max(40.0_f32), (bounds.height - 26.0_f32).max(16.0_f32)),
        )
    }

    fn db_to_t(db: f32) -> f32 {
        ((db - Self::MIN_DB) / (Self::MAX_DB - Self::MIN_DB)).clamp(0.0_f32, 1.0_f32)
    }

    fn cursor_to_db(bounds: Rectangle, cursor_pos: Point) -> f32 {
        let bar = Self::bar_rect(bounds);
        let t = ((cursor_pos.x - bounds.x - bar.x) / bar.width).clamp(0.0_f32, 1.0_f32);
        (Self::MIN_DB + t * (Self::MAX_DB - Self::MIN_DB)).clamp(-60.0_f32, -3.0_f32)
    }
}

impl<'a, Message> canvas::Program<Message> for NoiseGateBar<'a, Message> {
    type State = NoiseGateBarState;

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
                        let db = Self::cursor_to_db(bounds, pos);
                        return (Status::Captured, Some((self.on_threshold_change)(db)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging {
                    if let Some(pos) = cursor.position() {
                        let db = Self::cursor_to_db(bounds, pos);
                        return (Status::Captured, Some((self.on_threshold_change)(db)));
                    }
                }
                (Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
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
        let bar = Self::bar_rect(bounds);

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_base);

        let thresh_t = Self::db_to_t(self.threshold_db);
        let level_t = Self::db_to_t(self.level_db);
        let peak_t = Self::db_to_t(self.peak_db);
        let thresh_x = bar.x + thresh_t * bar.width;

        // Левая отсечённая растрово-серая зона (до порога)
        if self.enabled && thresh_t > 0.005_f32 {
            let cut_rect = Rectangle::new(bar.position(), Size::new(thresh_t * bar.width, bar.height));
            draw_bayer_rect(
                &mut frame,
                cut_rect,
                0.38_f32,
                4.0_f32,
                1.4_f32,
                Color::from_rgba(0.55_f32, 0.55_f32, 0.62_f32, 0.35_f32),
            );
        }

        // Сегментная растровая шкала живого сигнала
        let seg_count = 64usize;
        let seg_gap = 2.0_f32;
        let seg_w = ((bar.width - seg_gap * (seg_count as f32 - 1.0_f32)) / seg_count as f32).max(2.0_f32);
        let seg_h = (bar.height - 6.0_f32).max(8.0_f32);
        let seg_y = bar.y + 3.0_f32;

        for i in 0..seg_count {
            let t0 = (i as f32) / (seg_count as f32);
            let sx = bar.x + (i as f32) * (seg_w + seg_gap);
            let is_lit = t0 <= level_t;
            let is_below_thresh = self.enabled && t0 < thresh_t;

            let color = if !is_lit {
                Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.06_f32)
            } else if is_below_thresh {
                // Сигнал внутри отсечённой зоны — тускло-серый
                Color::from_rgba(0.68_f32, 0.68_f32, 0.74_f32, 0.42_f32)
            } else if t0 > 0.86_f32 || (self.overdrive && t0 > 0.72_f32) {
                self.palette.signal_red
            } else {
                Color::WHITE
            };

            frame.fill_rectangle(Point::new(sx, seg_y), Size::new(seg_w, seg_h), color);
        }

        // Пик-маркер
        let peak_x = bar.x + peak_t * bar.width;
        let peak_color = if peak_t > 0.86_f32 || self.overdrive {
            self.palette.signal_red
        } else {
            Color::WHITE
        };
        frame.fill_rectangle(
            Point::new(peak_x - 1.0_f32, bar.y + 1.0_f32),
            Size::new(2.0_f32, bar.height - 2.0_f32),
            peak_color,
        );

        // Рамка шкалы
        let bar_border = Path::rectangle(bar.position(), bar.size());
        frame.stroke(
            &bar_border,
            Stroke::default()
                .with_color(if self.gate_open {
                    self.palette.border_strong
                } else {
                    self.palette.border_dim
                })
                .with_width(1.0_f32),
        );

        // Чёткий белый перетаскиваемый бегунок Threshold
        if self.enabled {
            let handle_w = 8.0_f32;
            let handle_h = bar.height + 8.0_f32;
            let hx = thresh_x - handle_w * 0.5_f32;
            let hy = bar.y - 4.0_f32;
            let hovered = cursor.is_over(bounds);

            frame.fill_rectangle(
                Point::new(hx, hy),
                Size::new(handle_w, handle_h),
                if state.dragging {
                    Color::WHITE
                } else {
                    Color::BLACK
                },
            );
            let h_border = Path::rectangle(Point::new(hx, hy), Size::new(handle_w, handle_h));
            frame.stroke(
                &h_border,
                Stroke::default()
                    .with_color(if state.dragging || hovered {
                        Color::WHITE
                    } else {
                        self.palette.fg_primary
                    })
                    .with_width(1.5_f32),
            );
            let center_tick = Path::line(
                Point::new(thresh_x, hy + 4.0_f32),
                Point::new(thresh_x, hy + handle_h - 4.0_f32),
            );
            frame.stroke(
                &center_tick,
                Stroke::default()
                    .with_color(if state.dragging {
                        Color::BLACK
                    } else {
                        self.palette.signal_red
                    })
                    .with_width(1.2_f32),
            );
        }

        // Разметка шкалы dB внизу
        let marks: [f32; 7] = [-60.0_f32, -50.0_f32, -40.0_f32, -30.0_f32, -20.0_f32, -10.0_f32, 0.0_f32];
        for db in marks {
            let mx = bar.x + Self::db_to_t(db) * bar.width;
            frame.fill_text(Text {
                content: format!("{}dB", db as i32),
                position: Point::new(mx, bar.y + bar.height + 10.0_f32),
                color: self.palette.fg_muted,
                size: 9.5_f32.into(),
                font: self.fonts.mono,
                horizontal_alignment: if db <= -59.0_f32 {
                    Horizontal::Left
                } else if db >= -1.0_f32 {
                    Horizontal::Right
                } else {
                    Horizontal::Center
                },
                vertical_alignment: Vertical::Center,
                ..Text::default()
            });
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
            mouse::Interaction::ResizingHorizontally
        } else {
            mouse::Interaction::default()
        }
    }
}