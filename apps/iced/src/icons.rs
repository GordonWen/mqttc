//! Stroke icons for the frameless shell, drawn with the iced canvas renderer.
//!
//! The bundled system fonts have no dependable glyph set for caption and nav
//! symbols, and a canvas keeps the three window buttons optically identical.
//! Nothing here holds state: an `IconCanvas` is built per widget.

use iced::widget::canvas::{self, Canvas, LineCap, Path, Stroke};
use iced::{Length, Point, Rectangle, Size};

use crate::app::Msg;

/// Caption, navigation and title-strip glyphs.
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    /// Caption controls.
    Minus,
    Square,
    /// Two offset squares, shown while the window is maximized.
    Restore,
    Close,
    /// Sidebar navigation.
    Gear,
    Info,
    Plus,
    /// Title-strip sidebar toggle (panel outline with a divider).
    Panel,
    /// Title-strip always-on-top toggle (pushpin), diagonal when released.
    Pin,
    /// The same pushpin turned needle-down while the window stays on top; the
    /// changed silhouette reads at a glance next to the colour shift.
    PinDown,
}

pub(crate) struct IconCanvas {
    icon: Icon,
    color: iced::Color,
    /// Stroke width in logical pixels (scaled by the caller if needed).
    stroke: f32,
    /// Half-extent of the glyph box; the icon stays centred in its cell.
    radius: f32,
    /// Widget size / 15, so nav icons follow the text scale while caption
    /// icons keep their native chrome size.
    scale: f32,
}

impl IconCanvas {
    pub(crate) fn new(icon: Icon, color: iced::Color) -> Self {
        let (stroke, radius) = match icon {
            Icon::Minus | Icon::Square | Icon::Restore | Icon::Close => (1.0, 5.4),
            Icon::Gear | Icon::Info => (1.35, 6.0),
            Icon::Plus => (1.25, 6.0),
            Icon::Panel => (1.0, 6.2),
            Icon::Pin => (0.75, 7.1),
            // Rotated to point straight down, the diagonal glyph's tip would
            // reach past the cell, so the turned variant is drawn smaller.
            Icon::PinDown => (0.75, 6.15),
        };
        Self {
            icon,
            color,
            stroke,
            radius,
            scale: 1.0,
        }
    }

    pub(crate) fn widget<'a>(mut self, size: f32) -> iced::Element<'a, Msg> {
        self.scale = size / 15.0;
        Canvas::new(self)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }
}

impl canvas::Program<Msg> for IconCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let r = self.radius * self.scale;
        let stroke = Stroke::default()
            .with_color(self.color)
            .with_width(self.stroke * self.scale);
        let round = stroke.with_line_cap(LineCap::Round);
        let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
            Path::line(Point::new(cx + x1, cy + y1), Point::new(cx + x2, cy + y2))
        };
        match self.icon {
            Icon::Minus => {
                frame.stroke(&line(-r, 0.0, r, 0.0), round);
            }
            Icon::Plus => {
                frame.stroke(&line(-r, 0.0, r, 0.0), round);
                frame.stroke(&line(0.0, -r, 0.0, r), round);
            }
            Icon::Square => {
                let side = r * 1.55;
                frame.stroke(
                    &Path::rectangle(
                        Point::new(cx - side / 2.0, cy - side / 2.0),
                        Size::new(side, side),
                    ),
                    stroke,
                );
            }
            Icon::Restore => {
                // Front square offset down-left, its twin up-right. The back
                // square is stroked as one open path (left stub, top, right,
                // bottom stub) so its hidden edges never cross the front box.
                let side = r * 1.3;
                let off = r * 0.4;
                let front = Point::new(cx - side / 2.0 - off, cy - side / 2.0 + off);
                frame.stroke(&Path::rectangle(front, Size::new(side, side)), stroke);
                let back = Point::new(cx - side / 2.0 + off, cy - side / 2.0 - off);
                frame.stroke(
                    &Path::new(|b| {
                        b.move_to(Point::new(back.x, front.y));
                        b.line_to(back);
                        b.line_to(Point::new(back.x + side, back.y));
                        b.line_to(Point::new(back.x + side, back.y + side));
                        b.line_to(Point::new(front.x + side, back.y + side));
                    }),
                    stroke,
                );
            }
            Icon::Close => {
                let d = r * 0.82;
                frame.stroke(&line(-d, -d, d, d), round);
                frame.stroke(&line(-d, d, d, -d), round);
            }
            Icon::Gear => {
                frame.stroke(&Path::circle(Point::new(cx, cy), r * 0.72), stroke);
                frame.stroke(&Path::circle(Point::new(cx, cy), r * 0.30), stroke);
                // Eight short teeth around the ring read as a cog.
                for i in 0..8 {
                    let a = std::f32::consts::TAU * i as f32 / 8.0;
                    let (s, c) = a.sin_cos();
                    frame.stroke(
                        &line(c * r * 0.70, s * r * 0.70, c * r * 0.98, s * r * 0.98),
                        stroke,
                    );
                }
            }
            Icon::Info => {
                frame.stroke(&Path::circle(Point::new(cx, cy), r * 0.92), stroke);
                frame.stroke(&line(0.0, -r * 0.45, 0.0, r * 0.45), round);
                let dot = self.stroke * self.scale;
                frame.fill_rectangle(
                    Point::new(cx - dot * 0.6, cy - r * 0.72),
                    Size::new(dot * 1.2, dot * 1.2),
                    self.color,
                );
            }
            Icon::Panel => {
                let side = Size::new(r * 2.0, r * 1.7);
                let top_left = Point::new(cx - side.width / 2.0, cy - side.height / 2.0);
                frame.stroke(
                    &Path::rounded_rectangle(top_left, side, (2.5 * self.scale).into()),
                    stroke,
                );
                let x = cx - side.width / 2.0 + side.width * 0.36;
                let inset = self.scale;
                frame.stroke(
                    &Path::line(
                        Point::new(x, top_left.y + inset),
                        Point::new(x, top_left.y + side.height - inset),
                    ),
                    stroke,
                );
            }
            Icon::Pin | Icon::PinDown => {
                // Diagonal pushpin taken from the 24×24 outline glyph the
                // user picked: outer silhouette plus an inner cut-out,
                // filled with the even-odd rule so the cap stays hollow.
                // Pinned turns the glyph 45° counter-clockwise so the needle
                // points straight down, drops the cut-out so the whole shape
                // reads as a solid block, and switches to the accent colour.
                let angle = if matches!(self.icon, Icon::PinDown) {
                    -std::f32::consts::FRAC_PI_4
                } else {
                    0.0
                };
                let (sin, cos) = angle.sin_cos();
                let k = r / 12.0;
                let p = |x: f32, y: f32| {
                    let dx = x - 12.147;
                    let dy = y - 11.7735;
                    Point::new(
                        cx + (dx * cos - dy * sin) * k,
                        cy + (dx * sin + dy * cos) * k,
                    )
                };
                let pin = Path::new(|b| {
                    b.move_to(p(17.1218, 1.87023));
                    b.bezier_curve_to(
                        p(15.7573, 0.505682),
                        p(13.4779, 0.76575),
                        p(12.4558, 2.40261),
                    );
                    b.line_to(p(9.61062, 6.95916));
                    b.bezier_curve_to(p(9.61033, 6.95965), p(9.60913, 6.96167), p(9.6038, 6.96549));
                    b.bezier_curve_to(p(9.59728, 6.97016), p(9.58336, 6.97822), p(9.56001, 6.9848));
                    b.bezier_curve_to(
                        p(9.50899, 6.99916),
                        p(9.44234, 6.99805),
                        p(9.38281, 6.97599),
                    );
                    b.bezier_curve_to(
                        p(8.41173, 6.61599),
                        p(6.74483, 6.22052),
                        p(5.01389, 6.87251),
                    );
                    b.bezier_curve_to(
                        p(4.08132, 7.22378),
                        p(3.61596, 8.03222),
                        p(3.56525, 8.85243),
                    );
                    b.bezier_curve_to(
                        p(3.51687, 9.63502),
                        p(3.83293, 10.4395),
                        p(4.41425, 11.0208),
                    );
                    b.line_to(p(7.94975, 14.5563));
                    b.line_to(p(1.26973, 21.2363));
                    b.bezier_curve_to(
                        p(0.879206, 21.6269),
                        p(0.879206, 22.26),
                        p(1.26973, 22.6506),
                    );
                    b.bezier_curve_to(
                        p(1.66025, 23.0411),
                        p(2.29342, 23.0411),
                        p(2.68394, 22.6506),
                    );
                    b.line_to(p(9.36397, 15.9705));
                    b.line_to(p(12.8995, 19.5061));
                    b.bezier_curve_to(
                        p(13.4808, 20.0874),
                        p(14.2853, 20.4035),
                        p(15.0679, 20.3551),
                    );
                    b.bezier_curve_to(p(15.8881, 20.3044), p(16.6966, 19.839), p(17.0478, 18.9065));
                    b.bezier_curve_to(
                        p(17.6998, 17.1755),
                        p(17.3043, 15.5086),
                        p(16.9444, 14.5375),
                    );
                    b.bezier_curve_to(p(16.9223, 14.478), p(16.9212, 14.4114), p(16.9355, 14.3603));
                    b.bezier_curve_to(p(16.9421, 14.337), p(16.9502, 14.3231), p(16.9549, 14.3165));
                    b.bezier_curve_to(p(16.9587, 14.3112), p(16.9606, 14.31), p(16.9611, 14.3098));
                    b.line_to(p(21.5177, 11.4645));
                    b.bezier_curve_to(
                        p(23.1546, 10.4424),
                        p(23.4147, 8.16307),
                        p(22.0501, 6.79853),
                    );
                    b.close();
                    // Only the released glyph keeps the cap cut-out. Pinned
                    // fills the outer contour alone, so at 16 px the turned
                    // pin reads as a solid block instead of a hollow outline.
                    if matches!(self.icon, Icon::Pin) {
                        b.move_to(p(14.1523, 3.46191));
                        b.bezier_curve_to(
                            p(14.493, 2.91629),
                            p(15.2528, 2.8296),
                            p(15.7076, 3.28445),
                        );
                        b.line_to(p(20.6359, 8.21274));
                        b.bezier_curve_to(
                            p(21.0907, 8.66759),
                            p(21.0041, 9.42737),
                            p(20.4584, 9.76806),
                        );
                        b.line_to(p(15.9019, 12.6133));
                        b.bezier_curve_to(
                            p(14.9572, 13.2032),
                            p(14.7469, 14.3637),
                            p(15.0691, 15.2327),
                        );
                        b.bezier_curve_to(
                            p(15.3549, 16.0037),
                            p(15.5829, 17.1217),
                            p(15.1762, 18.2015),
                        );
                        b.bezier_curve_to(
                            p(15.1484, 18.2752),
                            p(15.1175, 18.3018),
                            p(15.0985, 18.3149),
                        );
                        b.bezier_curve_to(
                            p(15.0743, 18.3316),
                            p(15.0266, 18.3538),
                            p(14.9445, 18.3589),
                        );
                        b.bezier_curve_to(
                            p(14.767, 18.3699),
                            p(14.5135, 18.2916),
                            p(14.3137, 18.0919),
                        );
                        b.line_to(p(5.82846, 9.6066));
                        b.bezier_curve_to(
                            p(5.62872, 9.40686),
                            p(5.55046, 9.15333),
                            p(5.56144, 8.97583),
                        );
                        b.bezier_curve_to(
                            p(5.56651, 8.8937),
                            p(5.58877, 8.84605),
                            p(5.60548, 8.82181),
                        );
                        b.bezier_curve_to(
                            p(5.61855, 8.80285),
                            p(5.64516, 8.7719),
                            p(5.71886, 8.74414),
                        );
                        b.bezier_curve_to(
                            p(6.79869, 8.33741),
                            p(7.91661, 8.56545),
                            p(8.68762, 8.85128),
                        );
                        b.bezier_curve_to(
                            p(9.55668, 9.17345),
                            p(10.7171, 8.96318),
                            p(11.3071, 8.01845),
                        );
                        b.line_to(p(14.1523, 3.46191));
                        b.close();
                    }
                });
                frame.fill(
                    &pin,
                    canvas::Fill {
                        style: canvas::Style::Solid(self.color),
                        rule: canvas::fill::Rule::EvenOdd,
                    },
                );
            }
        }
        vec![frame.into_geometry()]
    }
}
