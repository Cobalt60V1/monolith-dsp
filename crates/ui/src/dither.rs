use iced::widget::canvas::{self, Cache, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use crate::theme::Palette;

const BAYER_4X4: [[u8; 4]; 4] = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
];

const BAYER_8X8: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

#[inline]
pub fn bayer4(x: u32, y: u32) -> f32 {
    let v = BAYER_4X4[(y & 3) as usize][(x & 3) as usize];
    (v as f32 + 0.5_f32) / 16.0_f32
}

#[inline]
pub fn bayer8(x: u32, y: u32) -> f32 {
    let v = BAYER_8X8[(y & 7) as usize][(x & 7) as usize];
    (v as f32 + 0.5_f32) / 64.0_f32
}

pub fn draw_bayer_rect(
    frame: &mut Frame,
    rect: Rectangle,
    density: f32,
    step: f32,
    dot_size: f32,
    color: Color,
) {
    let d = density.clamp(0.0_f32, 1.0_f32);
    if d <= 0.001_f32 || step < 2.0_f32 {
        return;
    }
    let cols = (rect.width / step).floor() as u32;
    let rows = (rect.height / step).floor() as u32;
    let size = Size::new(dot_size, dot_size);

    for gy in 0..rows {
        let py = rect.y + (gy as f32) * step;
        for gx in 0..cols {
            if d > bayer4(gx, gy) {
                let px = rect.x + (gx as f32) * step;
                frame.fill_rectangle(Point::new(px, py), size, color);
            }
        }
    }
}

pub fn draw_bayer_gradient(
    frame: &mut Frame,
    rect: Rectangle,
    start_density: f32,
    end_density: f32,
    horizontal: bool,
    step: f32,
    dot_size: f32,
    color: Color,
) {
    if step < 2.0_f32 || rect.width <= 0.0_f32 || rect.height <= 0.0_f32 {
        return;
    }
    let cols = (rect.width / step).floor().max(1.0_f32) as u32;
    let rows = (rect.height / step).floor().max(1.0_f32) as u32;
    let size = Size::new(dot_size, dot_size);

    for gy in 0..rows {
        let py = rect.y + (gy as f32) * step;
        for gx in 0..cols {
            let t = if horizontal {
                if cols > 1 {
                    (gx as f32) / ((cols - 1) as f32)
                } else {
                    0.0_f32
                }
            } else if rows > 1 {
                (gy as f32) / ((rows - 1) as f32)
            } else {
                0.0_f32
            };
            let local_density = (start_density + (end_density - start_density) * t)
                .clamp(0.0_f32, 1.0_f32);
            if local_density > bayer8(gx, gy) {
                let px = rect.x + (gx as f32) * step;
                frame.fill_rectangle(Point::new(px, py), size, color);
            }
        }
    }
}

#[inline]
fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

pub struct OledGrainBackground<'a> {
    pub cache: &'a Cache,
    pub palette: Palette,
    pub seed: u64,
}

impl<'a, Message> canvas::Program<Message> for OledGrainBackground<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let geom = self.cache.draw(renderer, bounds.size(), |frame| {
            let full = Rectangle::new(Point::ORIGIN, bounds.size());
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_base);

            let area = bounds.width * bounds.height;
            let count = (area / 2600.0_f32).clamp(240.0_f32, 900.0_f32) as usize;
            let mut rng = self.seed ^ 0x9E37_79B9_7F4A_7C15;

            for i in 0..count {
                let rx = (xorshift64(&mut rng) % 10_000) as f32 / 10_000.0_f32;
                let ry = (xorshift64(&mut rng) % 10_000) as f32 / 10_000.0_f32;
                let ra = (xorshift64(&mut rng) % 100) as f32 / 100.0_f32;

                let px = (rx * bounds.width).floor();
                let py = (ry * bounds.height).floor();
                let alpha = 0.04_f32 + ra * 0.14_f32;
                let dot_color = if self.palette.overdrive && (i % 3 == 0) {
                    Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, alpha + 0.06_f32)
                } else {
                    Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, alpha)
                };
                let sz = if i % 9 == 0 { 1.5_f32 } else { 1.0_f32 };
                frame.fill_rectangle(Point::new(px, py), Size::new(sz, sz), dot_color);
            }

            let corner_color = if self.palette.overdrive {
                Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, 0.20_f32)
            } else {
                Color::from_rgba(1.0_f32, 1.0_f32, 1.0_f32, 0.10_f32)
            };
            draw_bayer_gradient(
                frame,
                Rectangle::new(Point::new(full.width - 180.0_f32, 0.0_f32), Size::new(180.0_f32, 48.0_f32)),
                0.0_f32,
                0.45_f32,
                true,
                5.0_f32,
                1.2_f32,
                corner_color,
            );
            draw_bayer_gradient(
                frame,
                Rectangle::new(Point::new(0.0_f32, full.height - 44.0_f32), Size::new(180.0_f32, 44.0_f32)),
                0.45_f32,
                0.0_f32,
                true,
                5.0_f32,
                1.2_f32,
                corner_color,
            );

            let mark_color = self.palette.border_dim;
            let stroke = Stroke::default().with_color(mark_color).with_width(1.0_f32);
            let pts = [
                Point::new(12.0_f32, 12.0_f32),
                Point::new(full.width - 12.0_f32, 12.0_f32),
                Point::new(12.0_f32, full.height - 12.0_f32),
                Point::new(full.width - 12.0_f32, full.height - 12.0_f32),
            ];
            for p in pts {
                let h_line = Path::line(Point::new(p.x - 4.0_f32, p.y), Point::new(p.x + 4.0_f32, p.y));
                let v_line = Path::line(Point::new(p.x, p.y - 4.0_f32), Point::new(p.x, p.y + 4.0_f32));
                frame.stroke(&h_line, stroke);
                frame.stroke(&v_line, stroke);
            }
        });

        vec![geom]
    }
}

pub struct BayerBanner {
    pub palette: Palette,
    pub start_density: f32,
    pub end_density: f32,
    pub horizontal: bool,
    pub highlight_red: bool,
}

impl<Message> canvas::Program<Message> for BayerBanner {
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
        let rect = Rectangle::new(Point::ORIGIN, bounds.size());

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_surface);

        let dot_color = if self.highlight_red || self.palette.overdrive {
            Color::from_rgba(1.0_f32, 0.07_f32, 0.10_f32, 0.34_f32)
        } else {
            self.palette.dither_dot
        };

        draw_bayer_gradient(
            &mut frame,
            Rectangle::new(
                Point::new(2.0_f32, 2.0_f32),
                Size::new((rect.width - 4.0_f32).max(0.0_f32), (rect.height - 4.0_f32).max(0.0_f32)),
            ),
            self.start_density,
            self.end_density,
            self.horizontal,
            5.0_f32,
            1.5_f32,
            dot_color,
        );

        let border_color = if self.highlight_red {
            self.palette.signal_red
        } else {
            self.palette.border_dim
        };
        let border = Path::rectangle(
            Point::new(0.5_f32, 0.5_f32),
            Size::new((rect.width - 1.0_f32).max(0.0_f32), (rect.height - 1.0_f32).max(0.0_f32)),
        );
        frame.stroke(
            &border,
            Stroke::default().with_color(border_color).with_width(1.0_f32),
        );

        vec![frame.into_geometry()]
    }
}

pub struct BayerSwatch {
    pub density: f32,
    pub bg: Color,
    pub dot: Color,
    pub border: Color,
}

impl<Message> canvas::Program<Message> for BayerSwatch {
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
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.bg);
        draw_bayer_rect(
            &mut frame,
            Rectangle::new(
                Point::new(2.0_f32, 2.0_f32),
                Size::new((bounds.width - 4.0_f32).max(0.0_f32), (bounds.height - 4.0_f32).max(0.0_f32)),
            ),
            self.density,
            4.0_f32,
            1.5_f32,
            self.dot,
        );
        let outline = Path::rectangle(
            Point::new(0.5_f32, 0.5_f32),
            Size::new((bounds.width - 1.0_f32).max(0.0_f32), (bounds.height - 1.0_f32).max(0.0_f32)),
        );
        frame.stroke(
            &outline,
            Stroke::default().with_color(self.border).with_width(1.0_f32),
        );
        vec![frame.into_geometry()]
    }
}