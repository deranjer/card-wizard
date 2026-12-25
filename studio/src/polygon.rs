use super::*;
use std::f32::consts::TAU;
type Point = [f32; 2];
pub const LIMIT: usize = 64;

pub fn vertices(form: Form, points: &[Point]) -> Vec<Point> {
    match form {
        Form::Polygon => points.to_vec(),
        Form::Rectangle | Form::Outline | Form::Divider => {
            vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
        }
        Form::Triangle => vec![[0.5, 0.], [1., 1.], [0., 1.]],
        Form::Diamond => vec![[0.5, 0.], [1., 0.5], [0.5, 1.], [0., 0.5]],
        Form::Hexagon => vec![
            [0.25, 0.],
            [0.75, 0.],
            [1., 0.5],
            [0.75, 1.],
            [0.25, 1.],
            [0., 0.5],
        ],
        Form::Star | Form::Ellipse => {
            let count = if form == Form::Star { 10 } else { 16 };
            (0..count)
                .map(|i| {
                    let t = TAU * i as f32 / count as f32;
                    let r = if form == Form::Star && i % 2 == 1 {
                        0.23
                    } else {
                        0.5
                    };
                    [0.5 + t.sin() * r, 0.5 - t.cos() * r]
                })
                .collect()
        }
    }
}
fn cross(a: Point, b: Point, c: Point) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn intersects(a: Point, b: Point, c: Point, d: Point) -> bool {
    (0..2).all(|i| a[i].min(b[i]) <= c[i].max(d[i]) && c[i].min(d[i]) <= a[i].max(b[i]))
        && cross(a, b, c) * cross(a, b, d) <= 0.
        && cross(c, d, a) * cross(c, d, b) <= 0.
}
// Ear clipping supports concave outlines. Reject crossed edges before editing or loading.
pub fn triangles(p: &[Point]) -> Option<Vec<u32>> {
    let n = p.len();
    if !(3..=LIMIT).contains(&n) || !p.iter().flatten().all(|v| (0.0..=1.).contains(v)) {
        return None;
    }
    let mut area = 0.;
    for i in 0..n {
        let next = (i + 1) % n;
        if p[i] == p[next] {
            return None;
        }
        area += cross([0., 0.], p[i], p[next]);
        for j in i + 1..n {
            if j != next && (j + 1) % n != i && intersects(p[i], p[next], p[j], p[(j + 1) % n]) {
                return None;
            }
        }
    }
    if area.abs() < 1e-6 {
        return None;
    }
    let mut ring: Vec<_> = (0..n).collect();
    if area < 0. {
        ring.reverse();
    }
    let mut indices = Vec::new();
    while ring.len() > 2 {
        let m = ring.len();
        let mut ear = None;
        for i in 0..m {
            let [a, b, c] = [ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]];
            if cross(p[a], p[b], p[c]) <= 0. {
                continue;
            }
            if ring.iter().any(|&k| {
                k != a
                    && k != b
                    && k != c
                    && cross(p[a], p[b], p[k]) >= 0.
                    && cross(p[b], p[c], p[k]) >= 0.
                    && cross(p[c], p[a], p[k]) >= 0.
            }) {
                continue;
            }
            indices.extend([a as u32, b as u32, c as u32]);
            ear = Some(i);
            break;
        }
        ring.remove(ear?);
    }
    Some(indices)
}
pub fn screen(r: Rect, p: Point) -> Pos2 {
    r.min + r.size() * vec2(p[0], p[1])
}
pub fn paint(p: &Painter, r: Rect, points: &[Point], fill: Color32, stroke: Stroke) {
    let Some(indices) = triangles(points) else {
        return;
    };
    let pts: Vec<_> = points.iter().map(|&v| screen(r, v)).collect();
    let mut mesh = Mesh::default();
    for &pt in &pts {
        mesh.colored_vertex(pt, fill);
    }
    mesh.indices = indices;
    p.add(Shape::mesh(mesh));
    p.add(Shape::closed_line(pts, stroke));
}
pub fn controls(ui: &mut Ui, form: &mut Form, points: &mut Vec<Point>, vertex: &mut Option<usize>) {
    if ui
        .selectable_label(
            vertex.is_some(),
            if vertex.is_some() {
                "Done editing points"
            } else {
                "Edit points"
            },
        )
        .clicked()
    {
        *vertex = if vertex.is_some() { None } else { Some(0) };
    }
    let Some(i) = vertex else { return };
    let mut pts = vertices(*form, points);
    *i = (*i).min(pts.len() - 1);
    ui.small("Drag a point on the canvas. Edges cannot cross.");
    ui.horizontal_wrapped(|ui| {
        if ui.button("‹").clicked() {
            *i = (*i + pts.len() - 1) % pts.len();
        }
        ui.label(format!("{} / {}", *i + 1, pts.len()));
        if ui.button("›").clicked() {
            *i = (*i + 1) % pts.len();
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(pts.len() < LIMIT, Button::new("Add point"))
            .on_hover_text("Insert after the selected point")
            .clicked()
        {
            let a = pts[*i];
            let b = pts[(*i + 1) % pts.len()];
            pts.insert(*i + 1, [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]);
            if triangles(&pts).is_some() {
                *i += 1;
                *form = Form::Polygon;
                *points = pts.clone();
            }
        }
        if ui
            .add_enabled(pts.len() > 3, Button::new("Remove"))
            .clicked()
        {
            pts.remove(*i);
            if triangles(&pts).is_some() {
                *i = (*i).min(pts.len() - 1);
                *form = Form::Polygon;
                *points = pts;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concave_and_reversed_shapes_preserve_fill_area() {
        for form in [
            Form::Star,
            Form::Hexagon,
            Form::Ellipse,
            Form::Rectangle,
            Form::Triangle,
            Form::Diamond,
        ] {
            let mut p = vertices(form, &[]);
            let [a, b] = [p[0], p[1]];
            p.insert(1, [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]);
            for _ in 0..2 {
                let indices = triangles(&p).unwrap();
                assert_eq!(indices.len(), (p.len() - 2) * 3);
                let area: f32 = indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| cross(p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]))
                    .sum();
                let expected: f32 = (0..p.len())
                    .map(|i| cross([0., 0.], p[i], p[(i + 1) % p.len()]))
                    .sum();
                assert!((area - expected.abs()).abs() < 0.0001);
                p.reverse();
            }
        }
        assert!(triangles(&[[0., 0.], [1., 1.], [0., 1.], [1., 0.]]).is_none());
        assert!(triangles(&[[0., 0.], [0., 0.], [1., 1.]]).is_none());
        assert!(triangles(&[[0., 0.], [1.1, 0.], [0., 1.]]).is_none());
    }
    #[test]
    fn polygon_survives_resize_and_serialization() {
        let mut layer = Layer::shape();
        let mut pts = vertices(Form::Hexagon, &[]);
        pts[1] = [0.51, 0.28];
        if let Kind::Shape { form, points, .. } = &mut layer.kind {
            *form = Form::Polygon;
            *points = pts.clone();
        }
        layer.bounds = transform(layer.bounds, [50., 40.], [1, 1], 420.);
        let mut game = Game::demo();
        game.decks[0].backs[0].layers.push(layer.clone());
        let decoded: Game = serde_json::from_slice(&serde_json::to_vec(&game).unwrap()).unwrap();
        assert!(decoded.valid(&Default::default()));
        assert!(decoded.decks[0].backs[0].layers[0] == layer);
        assert!(matches!(layer.kind,Kind::Shape{points,..} if points==pts));
    }
}
