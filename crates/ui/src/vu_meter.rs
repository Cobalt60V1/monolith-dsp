use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use crate::theme::Palette;

pub struct VuMeterCanvas {
    pub level: f32,
    pub peak: f32,
    pub muted: bool,
    pub overdrive: bool,
    pub palette: Palette,
}

impl<Message> canvas::Program<Message> for VuMeterCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_base);

        let pad = 3.0_f32;
        let inner = Rectangle::new(
            Point::new(pad, pad),
            Size::new(
                (bounds.width - pad * 2.0_f32).max(8.0_f32),
                (bounds.height - pad * 2.0_f32).max(6.0_f32),
            ),
        );

        let segs = 28usize;
        let gap = 2.0_f32;
        let seg_w = ((inner.width - gap * (segs as f32 - 1.0_f32)) / segs as f32).max(2.0_f32);
        let lvl = self.level.clamp(0.0_f32, 1.0_f32);
        let pk = self.peak.clamp(0.0_f32, 1.0_f32);

        for i in 0..segs {
            let t = (i as f32 + 0.5_f32) / (segs as f32);
            let x = inner.x + (i as f32) * (seg_w + gap);
            let lit = t <= lvl;

            let color = if !lit {
                if i % 2 == 0 {
                    Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.08_f32)
                } else {
                    Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.04_f32)
                }
            } else if self.muted {
                Color::from_rgba(0.55_f32, 0.55_f32, 0.62_f32, 0.35_f32)
            } else if t > 0.80_f32 || (self.overdrive && t > 0.62_f32) {
                self.palette.signal_red
            } else {
                Color::WHITE
            };

            frame.fill_rectangle(Point::new(x, inner.y), Size::new(seg_w, inner.height), color);
        }

        if pk > 0.02_f32 {
            let pk_x = inner.x + pk * (inner.width - 2.0_f32);
            let pk_color = if self.muted {
                self.palette.fg_muted
            } else if pk > 0.80_f32 || self.overdrive {
                self.palette.signal_red
            } else {
                Color::WHITE
            };
            frame.fill_rectangle(
                Point::new(pk_x, inner.y - 1.0_f32),
                Size::new(2.0_f32, inner.height + 2.0_f32),
                pk_color,
            );
        }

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
                .with_color(self.palette.border_dim)
                .with_width(1.0_f32),
        );

        vec![frame.into_geometry()]
    }
}