use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use monolith_dsp::{eval_waveshaper, DriveMode};

use crate::dither::draw_bayer_rect;
use crate::i18n::Lang;
use crate::theme::{Palette, UiFonts};

pub struct DriveCurveCanvas {
    pub drive: f32,
    pub mode: DriveMode,
    pub instant_sample: f32,
    pub lang: Lang,
    pub palette: Palette,
    pub fonts: UiFonts,
}

impl<Message> canvas::Program<Message> for DriveCurveCanvas {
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
        let pad = 10.0_f32;
        let plot = Rectangle::new(
            Point::new(pad, pad),
            Size::new(
                (bounds.width - pad * 2.0_f32).max(20.0_f32),
                (bounds.height - pad * 2.0_f32).max(20.0_f32),
            ),
        );

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_base);
        draw_bayer_rect(
            &mut frame,
            plot,
            if self.mode.is_overdrive() { 0.24_f32 } else { 0.14_f32 },
            5.0_f32,
            1.2_f32,
            self.palette.dither_dot,
        );

        let cx = plot.x + plot.width * 0.5_f32;
        let cy = plot.y + plot.height * 0.5_f32;
        let half_w = plot.width * 0.5_f32;
        let half_h = plot.height * 0.5_f32;

        let grid_stroke = Stroke::default()
            .with_color(self.palette.border_dim)
            .with_width(1.0_f32);
        frame.stroke(
            &Path::line(Point::new(plot.x, cy), Point::new(plot.x + plot.width, cy)),
            grid_stroke,
        );
        frame.stroke(
            &Path::line(Point::new(cx, plot.y), Point::new(cx, plot.y + plot.height)),
            grid_stroke,
        );
        frame.stroke(
            &Path::line(
                Point::new(plot.x, plot.y + plot.height),
                Point::new(plot.x + plot.width, plot.y),
            ),
            Stroke::default()
                .with_color(Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.16_f32))
                .with_width(1.0_f32),
        );

        let ceil_y_top = cy - 0.92_f32 * half_h;
        let ceil_y_bot = cy + 0.92_f32 * half_h;
        let ceil_color = if self.mode.is_overdrive() {
            Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, 0.45_f32)
        } else {
            Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.22_f32)
        };
        let ceil_stroke = Stroke::default().with_color(ceil_color).with_width(1.0_f32);
        frame.stroke(
            &Path::line(
                Point::new(plot.x, ceil_y_top),
                Point::new(plot.x + plot.width, ceil_y_top),
            ),
            ceil_stroke,
        );
        frame.stroke(
            &Path::line(
                Point::new(plot.x, ceil_y_bot),
                Point::new(plot.x + plot.width, ceil_y_bot),
            ),
            ceil_stroke,
        );

        let steps = 72usize;
        let curve = Path::new(|b| {
            for i in 0..=steps {
                let x = -1.0_f32 + 2.0_f32 * (i as f32 / steps as f32);
                let y = eval_waveshaper(x, self.drive, self.mode);
                let px = cx + x * half_w;
                let py = cy - y * half_h;
                if i == 0 {
                    b.move_to(Point::new(px, py));
                } else {
                    b.line_to(Point::new(px, py));
                }
            }
        });

        let curve_color = if self.mode.is_overdrive() {
            self.palette.signal_red
        } else {
            Color::WHITE
        };
        frame.stroke(
            &curve,
            Stroke::default().with_color(curve_color).with_width(2.0_f32),
        );

        let sx = self.instant_sample.clamp(-1.0_f32, 1.0_f32);
        let sy = eval_waveshaper(sx, self.drive, self.mode);
        let dot_pt = Point::new(cx + sx * half_w, cy - sy * half_h);
        let dot_color = if sy.abs() > 0.90_f32 || self.mode.is_overdrive() {
            self.palette.signal_red
        } else {
            Color::WHITE
        };
        frame.fill_rectangle(
            Point::new(dot_pt.x - 3.0_f32, dot_pt.y - 3.0_f32),
            Size::new(6.0_f32, 6.0_f32),
            dot_color,
        );
        frame.stroke(
            &Path::rectangle(
                Point::new(dot_pt.x - 5.0_f32, dot_pt.y - 5.0_f32),
                Size::new(10.0_f32, 10.0_f32),
            ),
            Stroke::default().with_color(Color::WHITE).with_width(1.0_f32),
        );

        frame.fill_text(Text {
            content: format!("{} {:.1}x", self.lang.pick("DRIVE", "ДРАЙВ"), self.drive),
            position: Point::new(plot.x + 4.0_f32, plot.y + 8.0_f32),
            color: if self.mode.is_overdrive() {
                self.palette.signal_red
            } else {
                Color::WHITE
            },
            size: 11.0_f32.into(),
            font: self.fonts.mono_bold,
            horizontal_alignment: Horizontal::Left,
            vertical_alignment: Vertical::Center,
            ..Text::default()
        });

        frame.fill_text(Text {
            content: String::from(if self.mode.is_overdrive() {
                self.lang.pick("HARD CLIP", "ЖЁСТК. КЛИП")
            } else {
                self.lang.pick("SOFT LIMIT", "ЛИМИТЕР")
            }),
            position: Point::new(plot.x + plot.width - 4.0_f32, plot.y + plot.height - 8.0_f32),
            color: self.palette.fg_muted,
            size: 9.5_f32.into(),
            font: self.fonts.mono,
            horizontal_alignment: Horizontal::Right,
            vertical_alignment: Vertical::Center,
            ..Text::default()
        });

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
                .with_color(if self.mode.is_overdrive() {
                    self.palette.signal_red
                } else {
                    self.palette.border_dim
                })
                .with_width(1.0_f32),
        );

        vec![frame.into_geometry()]
    }
}