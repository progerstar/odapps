use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, vec2};

pub const BLUE: Color32 = Color32::from_rgb(27, 96, 213);
pub const INK: Color32 = Color32::from_rgb(23, 42, 70);
pub const MUTED: Color32 = Color32::from_rgb(83, 105, 132);
pub const LINE: Color32 = Color32::from_rgb(219, 228, 239);
pub const PALE: Color32 = Color32::from_rgb(238, 245, 255);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Copy,
    Info,
    Open,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Copy => "Скопировать адрес",
            Self::Info => "Запросить информацию",
            Self::Open => "Открыть веб-интерфейс",
        }
    }

    pub fn draw(self, p: &Painter, c: Pos2, color: Color32) {
        let s = Stroke::new(1.7, color);
        let at = |x, y| c + vec2(x, y);
        match self {
            Self::Copy => {
                p.rect_stroke(
                    Rect::from_min_max(at(-3.5, -3.5), at(7.5, 8.0)),
                    2,
                    s,
                    StrokeKind::Middle,
                );
                p.add(Shape::line(
                    vec![
                        at(-6., 4.),
                        at(-8., 4.),
                        at(-8., -8.),
                        at(3., -8.),
                        at(3., -6.),
                    ],
                    s,
                ));
            }
            Self::Info => {
                p.circle_stroke(c, 8.3, s);
                p.circle_filled(at(0., -3.7), 1.15, color);
                p.line_segment([at(0., -1.), at(0., 4.7)], Stroke::new(2., color));
            }
            Self::Open => {
                p.add(Shape::line(
                    vec![
                        at(-1., -6.),
                        at(-7., -6.),
                        at(-7., 7.),
                        at(6., 7.),
                        at(6., 1.),
                    ],
                    s,
                ));
                p.add(Shape::line(vec![at(1., -8.), at(8., -8.), at(8., -1.)], s));
                p.line_segment([at(7.5, -7.5), at(-1., 1.)], s);
            }
        }
    }
}

pub fn refresh(p: &Painter, c: Pos2) {
    let line = Stroke::new(1.8, BLUE);
    let arc = (0..=32)
        .map(|i| c + Vec2::angled(0.35 + i as f32 * 0.163) * 7.)
        .collect();
    p.add(Shape::line(arc, line));
    p.add(Shape::line(
        vec![c + vec2(6., -10.), c + vec2(6., -4.), c + vec2(0., -4.)],
        line,
    ));
}

pub fn logo(p: &Painter, c: Pos2) {
    p.rect_filled(Rect::from_center_size(c, Vec2::splat(38.)), 10, BLUE);
    for point in [vec2(0., -9.), vec2(-9., 7.), vec2(9., 7.)] {
        p.line_segment([c, c + point], Stroke::new(2., Color32::WHITE));
        p.circle_filled(c + point, 3.4, Color32::WHITE);
    }
    p.circle_filled(c, 2.4, Color32::WHITE);
}

pub fn radar(p: &Painter, c: Pos2, angle: f32) {
    let ring = Color32::from_rgb(183, 210, 249);
    p.circle_filled(c, 48., PALE);
    for r in [14., 28., 42.] {
        p.circle_stroke(c, r, Stroke::new(1., ring));
    }
    for axis in [Vec2::X, Vec2::Y] {
        p.line_segment([c - axis * 42., c + axis * 42.], Stroke::new(1., ring));
    }
    for i in 0..36 {
        let start = angle - (36 - i) as f32 * 0.04;
        let points = vec![
            c,
            c + Vec2::angled(start) * 42.,
            c + Vec2::angled(start + 0.04) * 42.,
        ];
        p.add(Shape::convex_polygon(
            points,
            BLUE.gamma_multiply(i as f32 / 160.),
            Stroke::NONE,
        ));
    }
    p.line_segment([c, c + Vec2::angled(angle) * 42.], Stroke::new(1.8, BLUE));
    for v in [Vec2::ZERO, vec2(21., -18.), vec2(-18., 9.)] {
        p.circle(c + v, 4., BLUE, egui::Stroke::new(1.5, Color32::WHITE));
    }
}
