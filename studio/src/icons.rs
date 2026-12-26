//! Small vector controls drawn on a 16-point grid. No symbol font required.
use eframe::egui::*;

#[derive(Clone, Copy)]
pub enum Icon {
    AlignLayer(bool, crate::model::Placement),
    Brand,
    Text,
    Image,
    Shape,
    Draw,
    Card,
    Cards,
    Deck,
    Frame,
    Grip,
    Eye { hidden: bool },
    Padlock { locked: bool },
    Up,
    Down,
    LeftPanel,
    RightPanel,
    BottomPanel,
    Expand,
    Restore,
    Undo,
    Redo,
    Review,
    Table,
    Library,
    Plus,
    Copy,
    Trash,
    Upload,
    Hide,
    Layout,
    Search,
    Clear,
    File,
}

impl Icon {
    pub fn atom(self) -> Atom<'static> {
        let size = match self {
            Self::Brand => 26.,
            Self::Grip => 12.,
            _ => 16.,
        };
        Atom::paint(Vec2::splat(size), move |ui, a| {
            let p = ui.painter();
            let color = a.fallback_text_color;
            let stroke = Stroke::new(1.45, color);
            let point = |x: f32, y: f32| a.rect.center() + vec2(x - 8., y - 8.);
            let path = |pts: &[(i8, i8)]| {
                p.add(eframe::egui::Shape::line(
                    pts.iter()
                        .map(|&(x, y)| point(x as f32, y as f32))
                        .collect(),
                    stroke,
                ));
            };
            let rect = |x, y, w, h| {
                p.rect_stroke(
                    Rect::from_min_size(point(x, y), vec2(w, h)),
                    2.,
                    stroke,
                    StrokeKind::Middle,
                );
            };
            let line = |x, y, a, b| path(&[(x, y), (a, b)]);
            use Icon::*;
            match self {
                AlignLayer(vertical, place) => {
                    let draw = |x, y, a, b| {
                        if vertical {
                            line(y, x, b, a)
                        } else {
                            line(x, y, a, b)
                        }
                    };
                    let guide = 1 + (place.offset(14.) as i8);
                    draw(guide, 1, guide, 15);
                    for (y, len) in [(4, 11), (10, 7)] {
                        let start = 2 + place.offset((12 - len) as f32) as i8;
                        for dy in 0..3 {
                            draw(start, y + dy, start + len, y + dy);
                        }
                    }
                }
                Eye { hidden } => {
                    if hidden {
                        path(&[(1, 8), (4, 5), (6, 4)]);
                        path(&[(8, 4), (11, 4), (15, 8), (13, 10)]);
                        path(&[(11, 12), (8, 12), (5, 12), (1, 8)]);
                        line(2, 2, 14, 14);
                    } else {
                        path(&[
                            (1, 8),
                            (4, 5),
                            (6, 4),
                            (10, 4),
                            (12, 5),
                            (15, 8),
                            (12, 11),
                            (10, 12),
                            (6, 12),
                            (4, 11),
                            (1, 8),
                        ]);
                        p.circle_filled(point(8., 8.), 2.1, color);
                    }
                }
                Padlock { locked } => {
                    rect(3., 7., 10., 8.);
                    if locked {
                        path(&[(5, 7), (5, 4), (6, 2), (8, 1), (10, 2), (11, 4), (11, 7)]);
                    } else {
                        path(&[(10, 7), (10, 4), (11, 2), (13, 1), (15, 2), (16, 4)]);
                    }
                    line(8, 10, 8, 12);
                }
                Brand => {
                    p.rect_filled(a.rect, 7., Color32::from_rgb(117, 84, 219));
                    for (x, y, r) in [(7., 9., 7.), (14., 2., 3.)] {
                        let center = point(x, y);
                        for s in [-1., 1.] {
                            p.add(eframe::egui::Shape::convex_polygon(
                                vec![
                                    center + vec2(0., s * r),
                                    center + vec2(r * 0.28, s * r * 0.28),
                                    center,
                                    center - vec2(r * 0.28, -s * r * 0.28),
                                ],
                                Color32::WHITE,
                                Stroke::NONE,
                            ));
                            p.add(eframe::egui::Shape::convex_polygon(
                                vec![
                                    center + vec2(s * r, 0.),
                                    center + vec2(s * r * 0.28, r * 0.28),
                                    center,
                                    center + vec2(s * r * 0.28, -r * 0.28),
                                ],
                                Color32::WHITE,
                                Stroke::NONE,
                            ));
                        }
                    }
                }
                Text => {
                    path(&[(2, 5), (2, 2), (14, 2), (14, 5)]);
                    line(8, 2, 8, 14);
                    line(5, 14, 11, 14)
                }
                Image => {
                    rect(1., 2., 14., 12.);
                    path(&[(2, 12), (6, 8), (9, 11), (12, 8), (15, 11)]);
                    p.circle_filled(point(10., 5.), 1.3, color);
                }
                Shape => {
                    path(&[(2, 8), (2, 2), (11, 2), (11, 5)]);
                    line(2, 8, 5, 8);
                    p.circle_stroke(point(10., 10.), 4.5, stroke);
                }
                Draw => {
                    path(&[(2, 14), (3, 10), (12, 1), (15, 4), (6, 13), (2, 14)]);
                    line(10, 3, 13, 6)
                }
                Card => {
                    rect(3., 1., 10., 14.);
                    line(5, 5, 11, 5);
                    line(5, 8, 11, 8);
                    line(5, 11, 9, 11)
                }
                Cards => {
                    rect(6., 3., 9., 12.);
                    path(&[(4, 13), (1, 3), (8, 1)]);
                }
                Deck => {
                    path(&[(1, 5), (8, 1), (15, 5), (8, 9), (1, 5)]);
                    for y in [8, 11] {
                        path(&[(1, y), (8, y + 4), (15, y)])
                    }
                }
                Frame => {
                    rect(2., 1., 12., 14.);
                    rect(5., 4., 6., 8.)
                }
                Grip => {
                    for x in [6., 10.] {
                        for y in [4., 8., 12.] {
                            p.circle_filled(point(x, y), 1., color.gamma_multiply(0.7));
                        }
                    }
                }
                Up => path(&[(3, 10), (8, 5), (13, 10)]),
                Down => path(&[(3, 6), (8, 11), (13, 6)]),
                LeftPanel | RightPanel | BottomPanel => {
                    rect(1., 2., 14., 12.);
                    match self {
                        LeftPanel => line(6, 2, 6, 14),
                        RightPanel => line(10, 2, 10, 14),
                        _ => line(1, 9, 15, 9),
                    }
                }
                Expand | Restore => {
                    for dx in [-1, 1] {
                        for dy in [-1, 1] {
                            let (a, b) = if matches!(self, Expand) {
                                (6, 2)
                            } else {
                                (2, 6)
                            };
                            path(&[
                                (8 + a * dx, 8 + b * dy),
                                (8 + a * dx, 8 + a * dy),
                                (8 + b * dx, 8 + a * dy),
                            ])
                        }
                    }
                }
                Undo | Redo => {
                    let d = if matches!(self, Undo) { 1 } else { -1 };
                    path(&[(8 - 2 * d, 3), (8 - 6 * d, 7), (8 - 2 * d, 11)]);
                    path(&[
                        (8 - 6 * d, 7),
                        (8 + 2 * d, 7),
                        (8 + 5 * d, 9),
                        (8 + 6 * d, 13),
                    ])
                }
                Review => {
                    for x in [1., 9.] {
                        for y in [1., 9.] {
                            rect(x, y, 6., 6.)
                        }
                    }
                }
                Table => {
                    rect(1., 2., 14., 12.);
                    line(1, 6, 15, 6);
                    line(1, 10, 15, 10);
                    line(6, 2, 6, 14)
                }
                Library => {
                    rect(1., 1., 11., 11.);
                    path(&[(4, 15), (15, 15), (15, 4)]);
                    path(&[(2, 10), (6, 6), (11, 10)]);
                    p.circle_filled(point(9., 4.), 1., color);
                }
                Plus => {
                    line(2, 8, 14, 8);
                    line(8, 2, 8, 14)
                }
                Copy => {
                    rect(5., 5., 10., 10.);
                    path(&[(3, 11), (1, 11), (1, 1), (11, 1), (11, 3)])
                }
                Trash => {
                    line(1, 4, 15, 4);
                    line(6, 1, 10, 1);
                    path(&[(3, 4), (4, 15), (12, 15), (13, 4)]);
                    line(8, 7, 8, 12)
                }
                Upload => {
                    path(&[(2, 10), (2, 14), (14, 14), (14, 10)]);
                    line(8, 1, 8, 10);
                    path(&[(4, 5), (8, 1), (12, 5)])
                }
                Hide => {
                    line(2, 14, 14, 14);
                    path(&[(3, 5), (8, 10), (13, 5)])
                }
                Layout => {
                    rect(1., 2., 14., 12.);
                    line(5, 2, 5, 14);
                    line(5, 10, 15, 10);
                }
                Search => {
                    p.circle_stroke(point(6.5, 6.5), 4.8, stroke);
                    line(10, 10, 15, 15);
                }
                Clear => {
                    line(4, 4, 12, 12);
                    line(4, 12, 12, 4);
                }
                File => path(&[(1, 13), (1, 3), (6, 3), (8, 5), (15, 5), (15, 13), (1, 13)]),
            }
        })
    }
    pub fn action(self, label: &str) -> Button<'_> {
        Button::new((self.atom(), label)).gap(7.)
    }
    pub fn toggle(self, label: &str, active: bool) -> Button<'_> {
        Button::selectable(active, (self.atom(), label)).gap(7.)
    }
    pub fn compact(self, ui: &mut Ui, enabled: bool, label: &str) -> Response {
        let response = ui.add_enabled(
            enabled,
            Button::new(self.atom())
                .frame_when_inactive(false)
                .min_size(vec2(26., 26.)),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        response.on_hover_text(label)
    }
}
