use crate::model::*;
use craft_behavior::CanvasTransform;
use eframe::egui::*;

pub const PURPLE: Color32 = Color32::from_rgb(172, 145, 255);
pub fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub fn at(rect: Rect, [x, y, w, h]: [f32; 4]) -> Rect {
    let map = CanvasTransform::new(rect.width() / W, rect.min.to_vec2());
    Rect::from_min_size(map.to_layer(pos2(x, y)), vec2(w, h) * map.scale)
}
pub fn handles(r: Rect) -> [(Pos2, [i8; 2]); 8] {
    [
        (r.left_top(), [-1, -1]),
        (r.center_top(), [0, -1]),
        (r.right_top(), [1, -1]),
        (r.right_center(), [1, 0]),
        (r.right_bottom(), [1, 1]),
        (r.center_bottom(), [0, 1]),
        (r.left_bottom(), [-1, 1]),
        (r.left_center(), [-1, 0]),
    ]
}
pub fn artwork(
    p: &Painter,
    r: Rect,
    i: usize,
    textures: &std::collections::BTreeMap<usize, TextureHandle>,
) {
    fitted_artwork(p, r, i, textures, ImageStyle::default());
}
fn fitted_artwork(
    p: &Painter,
    r: Rect,
    i: usize,
    textures: &std::collections::BTreeMap<usize, TextureHandle>,
    style: ImageStyle,
) {
    let p = p.with_clip_rect(p.clip_rect().intersect(r));
    let texture = textures.get(&i);
    let aspect = texture.map_or(264. / 245., TextureHandle::aspect_ratio);
    let r = crate::designer::image_rect(r, aspect, style);
    if let Some(texture) = texture {
        p.image(
            texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        return;
    }
    let p = p.with_clip_rect(p.clip_rect().intersect(r));
    let palettes = [
        [0xffad6b, 0xe86d48, 0xb03e39, 0x682d3f, 0x291c36],
        [0xb6e6cc, 0x61c3ad, 0x258380, 0x215363, 0x102d40],
        [0x988adb, 0x7064ad, 0x514789, 0x293365, 0x141935],
        [0xfbd498, 0x65c5ce, 0x268ba8, 0x23587c, 0x112f47],
        [0xf4ab79, 0xef7547, 0xb74c32, 0x76352c, 0x361e30],
        [0xc8e3f1, 0x91b4da, 0x577ea9, 0x324f77, 0x192846],
    ];
    let c = palettes[i % 6].map(|n: u32| rgb([(n >> 16) as u8, (n >> 8) as u8, n as u8]));
    let xy = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    let tri = |pts: [Pos2; 3], color| {
        p.add(Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE));
    };
    let gold = rgb([255, 240, 183]);
    p.rect_filled(r, 0., c[0]);
    let sun = xy([0.69, 0.42, 0.32, 0.68, 0.45, 0.78][i % 6], 0.31);
    let radius = r.width().min(r.height()) * 0.17;
    p.circle_filled(sun, radius, gold);
    p.circle_stroke(sun, radius * 1.17, Stroke::new(1., gold));
    for (x, y) in [(0.22, 0.21), (0.29, 0.16), (0.34, 0.24)] {
        p.add(Shape::line(
            vec![xy(x - 0.026, y), xy(x, y + 0.012), xy(x + 0.024, y - 0.006)],
            Stroke::new((r.width() * 0.006).max(0.6), c[4]),
        ));
    }
    for (j, (x, y)) in [
        (0.13, 0.38),
        (0.49, [0.17, 0.51, 0.09, 0.49, 0.31, 0.27][i % 6]),
        (0.87, 0.29),
    ]
    .into_iter()
    .enumerate()
    {
        let peak = xy(x, y);
        tri([xy(x - 0.46, 0.78), peak, xy(x + 0.46, 0.78)], c[1]);
        tri([peak, xy(x + 0.46, 0.78), xy(x - 0.055, 0.78)], c[2]);
        if i == 5 || j == 1 && i == 0 {
            tri(
                [peak, xy(x - 0.075, y + 0.09), xy(x + 0.095, y + 0.12)],
                gold,
            );
        }
    }
    p.rect_filled(
        Rect::from_min_max(xy(0., 0.7), r.max),
        0.,
        if i == 3 || i == 5 { c[1] } else { c[2] },
    );
    if i == 1 {
        p.rect_filled(Rect::from_min_max(xy(0.4, 0.5), xy(0.55, 0.86)), 0., c[0]);
    }
    for j in 0..10 {
        let t = j as f32;
        let y = 0.71 + t * 0.028;
        let x = 0.5 + 0.1 * (t * 0.8).sin();
        p.line_segment(
            [xy(x - t * 0.016, y), xy(x + t * 0.016 + 0.04, y)],
            Stroke::new(r.height() * 0.012, gold),
        );
    }
    for side in [0., 1.] {
        let dir = 1. - side * 2.;
        tri(
            [xy(side, 0.43), xy(side, 1.3), xy(side + dir * 0.72, 1.04)],
            c[3],
        );
        tri(
            [xy(side, 0.6), xy(side, 1.1), xy(side + dir * 0.48, 1.02)],
            c[4],
        );
        for (x, y) in [(0.05, 0.26), (0.16, 0.48), (0.23, 0.66)] {
            let x = side + dir * x;
            for j in 0..4 {
                let t = j as f32;
                let w = 0.035 + t * 0.018;
                let base = y + 0.15 + t * 0.098;
                tri([xy(x, base - 0.19), xy(x - w, base), xy(x + w, base)], c[4]);
            }
        }
    }
}
fn shape(p: &Painter, r: Rect, form: Form, fill: Color32, stroke: Stroke) {
    let mid = r.center();
    if form == Form::Rectangle {
        p.rect(r, 4., fill, stroke, StrokeKind::Inside);
        return;
    }
    if form == Form::Ellipse {
        p.add(Shape::ellipse_filled(mid, r.size() / 2., fill));
        p.add(Shape::ellipse_stroke(mid, r.size() / 2., stroke));
        return;
    }
    crate::polygon::paint(p, r, &crate::polygon::vertices(form, &[]), fill, stroke);
}
pub struct Preview {
    pub template: usize,
    pub opacity: f32,
}
pub fn card(
    p: &Painter,
    r: Rect,
    d: &Deck,
    n: usize,
    back: bool,
    textures: &std::collections::BTreeMap<usize, TextureHandle>,
    preview: Option<Preview>,
) {
    let empty = Card::default();
    let c = d.cards.get(n).unwrap_or(&empty);
    let index = preview
        .as_ref()
        .map_or_else(|| d.face_index(n, back), |v| v.template);
    let t = &d.faces(back)[index];
    let frame = rgb(t.frame);
    let scale = r.width() / W;
    let p = p.with_clip_rect(p.clip_rect().intersect(r));
    let xy = |x, y| r.min + vec2(x, y) * scale;
    if t.decorated {
        let xy = |x, y| xy(x, y * d.height() / H);
        p.rect_filled(r, 14. * scale, frame);
        p.rect_filled(r.shrink(8. * scale), 9. * scale, rgb([250, 235, 201]));
        p.rect_stroke(
            r.shrink(13. * scale),
            6. * scale,
            Stroke::new(scale, frame),
            StrokeKind::Inside,
        );
        p.line_segment([xy(50., 332.), xy(250., 332.)], Stroke::new(scale, frame));
        shape(
            &p,
            Rect::from_center_size(xy(150., 332.), Vec2::splat(14. * scale)),
            Form::Diamond,
            frame,
            Stroke::NONE,
        );
        p.text(
            xy(150., 389.),
            Align2::CENTER_CENTER,
            format!("{}  /  {:02}", d.name.to_uppercase(), n + 1),
            FontId::monospace(11. * scale),
            frame,
        );
    } else {
        p.rect_filled(r, 0., Color32::WHITE);
    }
    for layer in &t.layers {
        if !layer.visible(c) {
            continue;
        }
        let rect = at(r, layer.bounds);
        let mut p = p.clone();
        let bound = match layer.kind {
            Kind::Text { field, .. } => field != Binding::Custom,
            Kind::Image { asset, .. } => asset.is_none(),
            _ => false,
        };
        let opacity = if bound {
            preview.as_ref().map_or(1., |v| v.opacity)
        } else {
            1.
        };
        p.set_opacity(opacity * layer.alpha(c) as f32 / 255.);
        let color = rgb(layer.resolved_color(c));
        crate::ink::transformed(
            &p,
            rect,
            layer.rotation,
            layer
                .gradient
                .map(|(end, vertical)| (color, rgb(end), vertical)),
            |p| match &layer.kind {
                Kind::Image {
                    asset,
                    field,
                    style,
                    ink,
                } => {
                    let id = match field {
                        Some(id) => match c.data.get(id) {
                            Some(Cell::Image(i)) => *i,
                            _ => None,
                        },
                        None => asset.or_else(|| d.cards.get(n).map(|c| c.art)),
                    };
                    crate::ink::window(p, rect, style.arch, layer.mask, |p| {
                        if let Some(id) = id {
                            fitted_artwork(p, rect, id, textures, *style);
                        }
                        if let Some(lines) = ink.get(&c.id) {
                            for line in lines {
                                let pts: Vec<_> = line
                                    .points
                                    .iter()
                                    .map(|v| rect.min + rect.size() * vec2(v[0], v[1]))
                                    .collect();
                                line.paint(p, pts, rect.width());
                            }
                        }
                    });
                }
                Kind::Text {
                    value,
                    field,
                    bold,
                    italic,
                    style,
                } => {
                    let text = bound_text(d, c, n, *field, value);
                    let s = text.as_ref();
                    if s.is_empty() {
                        return;
                    }
                    crate::designer::text(p, rect, scale, s, color, *style, (*bold, *italic));
                }
                Kind::Shape {
                    form,
                    points,
                    radius,
                    border,
                    outline,
                } => {
                    let stroke = Stroke::new(border * scale, rgb(*outline));
                    if *form == Form::Rectangle {
                        p.rect(rect, *radius * scale, color, stroke, StrokeKind::Inside);
                    } else if *form == Form::Outline {
                        p.rect_stroke(rect, *radius * scale, stroke, StrokeKind::Inside);
                    } else if *form == Form::Divider {
                        p.line_segment(
                            [rect.left_center(), rect.right_center()],
                            Stroke::new(border * scale, color),
                        );
                    } else if *form == Form::Polygon {
                        crate::polygon::paint(p, rect, points, color, stroke);
                    } else {
                        shape(p, rect, *form, color, stroke);
                    }
                }
            },
        );
    }
    for line in if back { &c.back_ink } else { &c.ink } {
        let pts: Vec<_> = line.points.iter().map(|[x, y]| xy(*x, *y)).collect();
        line.paint(&p, pts, scale);
    }
}

pub fn bound_text<'a>(
    d: &Deck,
    c: &'a Card,
    n: usize,
    field: Binding,
    value: &'a str,
) -> std::borrow::Cow<'a, str> {
    match field {
        Binding::Footer => return format!("{}  /  {:02}", d.name.to_uppercase(), n + 1).into(),
        Binding::Name => c.name.as_str(),
        Binding::Effect => c.effect.as_str(),
        Binding::Custom => value,
        Binding::Field(id) => match c.data.get(&id) {
            Some(Cell::Text(s)) => s.as_str(),
            _ => "",
        },
    }
    .into()
}
