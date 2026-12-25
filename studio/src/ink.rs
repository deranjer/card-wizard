use super::*;
use epaint::Vertex;
#[derive(Default)]
pub(super) struct Brush {
    pub select: bool,
    pub smooth: f32,
    pub pressure: bool,
    pub force: Option<f32>,
    pub picked: Option<usize>,
}
impl Line {
    pub fn valid_pressure(&self) -> bool {
        self.pressure.is_empty()
            || (self.pressure.len() == self.points.len()
                && self.pressure.iter().all(|v| (0.0..=1.).contains(v)))
    }
    pub fn paint(&self, p: &Painter, points: Vec<Pos2>, unit: f32) {
        let w = self.width * unit;
        let color = paint::rgb(self.color);
        if !self.pressure.is_empty() && self.pressure.len() == points.len() {
            for (i, &pt) in points.iter().enumerate() {
                let width = w * (0.15 + 0.85 * self.pressure[i]);
                if i > 0 {
                    p.line_segment([points[i - 1], pt], Stroke::new(width, color));
                }
                p.circle_filled(pt, width / 2., color);
            }
        } else if points.len() == 1 {
            p.circle_filled(points[0], w / 2., color);
        } else if !points.is_empty() {
            p.add(Shape::line(points, Stroke::new(w, color)));
        }
    }
}
impl Studio {
    pub fn ink_box(&self) -> Option<[f32; 4]> {
        self.on_image
            .then(|| self.state.layers().get(self.state.selected))
            .flatten()
            .filter(|l| l.editable() && matches!(l.kind, Kind::Image { .. }))
            .map(|l| l.bounds)
    }
    pub fn clear_ink(&mut self) {
        if self.ink_box().is_some() {
            let i = self.state.selected;
            let key = self.state.card_mut().id.clone();
            if let Kind::Image { ink, .. } = &mut self.state.template_mut().layers[i].kind {
                ink.remove(&key);
            }
        } else {
            self.state.strokes().clear();
        }
    }
    pub fn stroke_controls(&mut self, ui: &mut Ui) {
        let area = self.ink_box();
        let lines = if let Some([_, _, w, _]) = area {
            let i = self.state.selected;
            let key = self.state.card_mut().id.clone();
            let Kind::Image { ink, .. } = &mut self.state.template_mut().layers[i].kind else {
                return;
            };
            let Some(lines) = ink.get_mut(&key) else {
                return;
            };
            (lines, w)
        } else {
            (self.state.strokes(), 1.)
        };
        let (lines, factor) = lines;
        if lines.is_empty() {
            return;
        }
        if self.brush.select {
            if let Some(i) = self.brush.picked
                && let Some(line) = lines.get_mut(i)
            {
                ui.label(format!("Selected stroke {}", i + 1));
                ui.color_edit_button_srgb(&mut line.color);
                let mut width = line.width * factor;
                if ui.add(Slider::new(&mut width, 0.5..=40.)).changed() {
                    line.width = width / factor;
                }
                if ui.button("Delete selected stroke").clicked() {
                    lines.remove(i);
                    self.brush.picked = None;
                }
            } else {
                ui.weak("Click a stroke on the canvas.");
            }
        }
        ui.collapsing(format!("Edit strokes ({})", lines.len()), |ui| {
            let mut remove = None;
            for (index, line) in lines.iter_mut().enumerate().rev() {
                ui.push_id(index, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("#{}", index + 1));
                        ui.color_edit_button_srgb(&mut line.color);
                        let mut width = line.width * factor;
                        if ui
                            .add(DragValue::new(&mut width).speed(0.1).range(0.5..=40.))
                            .changed()
                        {
                            line.width = width / factor;
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text("Delete stroke")
                            .clicked()
                        {
                            remove = Some(index);
                        }
                    });
                });
            }
            if let Some(index) = remove {
                lines.remove(index);
            }
        });
    }
    pub fn mark(&mut self, pt: [f32; 2], first: bool) {
        let i = self.state.selected;
        let brush = self.width;
        let force = self.brush.force.filter(|_| self.brush.pressure);
        let picking = self.brush.select;
        if picking && !first {
            return;
        }
        if picking {
            self.brush.picked = None;
        }
        let area = self.ink_box();
        let (lines, point, width, factor) = if let Some([x, y, w, h]) = area {
            let key = self.state.card_mut().id.clone();
            let Kind::Image { ink, .. } = &mut self.state.template_mut().layers[i].kind else {
                return;
            };
            if (self.erase || picking) && !ink.contains_key(&key) {
                return;
            }
            (
                ink.entry(key).or_default(),
                [
                    ((pt[0] - x) / w).clamp(0., 1.),
                    ((pt[1] - y) / h).clamp(0., 1.),
                ],
                brush / w,
                vec2(w, h),
            )
        } else {
            (self.state.strokes(), pt, brush, Vec2::splat(1.))
        };
        if self.erase || picking {
            let at = |p: [f32; 2]| (vec2(p[0], p[1]) * factor).to_pos2();
            if let Some(n) = lines.iter().rposition(|l| {
                let radius = brush + l.width * factor.x / 2.;
                l.points
                    .iter()
                    .any(|p| at(*p).distance(at(point)) <= radius)
                    || l.points.windows(2).any(|p| {
                        let a = at(p[0]);
                        let b = at(p[1]);
                        let ab = b - a;
                        let t = ((at(point) - a).dot(ab) / ab.length_sq().max(f32::EPSILON))
                            .clamp(0., 1.);
                        (a + ab * t).distance(at(point)) <= radius
                    })
            }) {
                if picking {
                    self.brush.picked = Some(n);
                } else {
                    lines.remove(n);
                }
            }
        } else if first {
            lines.push(Line {
                pressure: force.into_iter().collect(),
                color: self.pen,
                width,
                points: vec![point],
            });
        } else if let Some(line) = lines.last_mut()
            && line.points.last() != Some(&point)
        {
            if self.brush.smooth > 0. && line.points.len() >= 2 {
                let i = line.points.len() - 1;
                for (axis, v) in point.into_iter().enumerate() {
                    let mid = (v + line.points[i - 1][axis]) * 0.5;
                    line.points[i][axis] += self.brush.smooth * (mid - line.points[i][axis]);
                }
            }
            if let Some(previous) = line.pressure.last().copied() {
                line.pressure.push(force.unwrap_or(previous));
            }
            line.points.push(point);
        }
    }
}
fn interpolate(a: Vertex, b: Vertex, t: f32) -> Vertex {
    let ca = a.color.to_array();
    let cb = b.color.to_array();
    let [r, g, b1, alpha] =
        std::array::from_fn(|i| (ca[i] as f32 * (1. - t) + cb[i] as f32 * t).round() as u8);
    Vertex {
        pos: a.pos + (b.pos - a.pos) * t,
        uv: a.uv + (b.uv - a.uv) * t,
        color: Color32::from_rgba_premultiplied(r, g, b1, alpha),
    }
}
// Clip textured triangles to the convex upper arch. UVs and feathered edges
// are interpolated at each cut so underlying layers stay visible.
fn arch(mesh: Mesh, r: Rect) -> Mesh {
    let radius = r.height().min(r.width() * 0.5);
    let point = |i: usize| {
        let angle = std::f32::consts::PI * i as f32 / 32.;
        pos2(
            r.center().x - r.width() * 0.5 * angle.cos(),
            r.top() + radius * (1. - angle.sin()),
        )
    };
    let edges: Vec<_> = (0..32)
        .map(|i| (point(i), point(i + 1) - point(i)))
        .collect();
    clip_edges(mesh, &edges)
}
fn clip_edges(mesh: Mesh, edges: &[(Pos2, Vec2)]) -> Mesh {
    let mut output = Mesh::with_texture(mesh.texture_id);
    let mut polygon = Vec::with_capacity(40);
    let mut clipped = Vec::with_capacity(40);
    for tri in mesh.indices.as_chunks::<3>().0 {
        polygon.clear();
        polygon.extend(tri.map(|i| mesh.vertices[i as usize]));
        {
            for &(origin, d) in edges {
                let distance = |v: Vertex| {
                    let p = v.pos - origin;
                    d.x * p.y - d.y * p.x
                };
                let Some(mut a) = polygon.last().copied() else {
                    break;
                };
                clipped.clear();
                let mut sa = distance(a);
                for &b in &polygon {
                    let sb = distance(b);
                    if (sa >= 0.) != (sb >= 0.) {
                        clipped.push(interpolate(a, b, sa / (sa - sb)));
                    }
                    if sb >= 0. {
                        clipped.push(b);
                    }
                    a = b;
                    sa = sb;
                }
                std::mem::swap(&mut clipped, &mut polygon);
            }
        }
        let start = output.vertices.len() as u32;
        for i in 2..polygon.len() as u32 {
            output.add_triangle(start, start + i - 1, start + i);
        }
        output.vertices.extend_from_slice(&polygon);
    }
    output
}
pub fn window(
    p: &Painter,
    rect: Rect,
    arched: bool,
    mask: Option<Form>,
    draw: impl FnOnce(&Painter),
) {
    let p = p.with_clip_rect(p.clip_rect().intersect(rect));
    if !arched && mask.is_none() {
        draw(&p);
        return;
    }
    let id = LayerId::new(Order::Middle, Id::unique("arch geometry"));
    let mut scratch = p.clone().with_layer_id(id);
    scratch.set_opacity(1.);
    draw(&scratch);
    let list = p.ctx().graphics_mut(|g| std::mem::take(g.entry(id)));
    let shapes = list.all_entries().cloned().collect();
    for primitive in p.ctx().tessellate(shapes, p.ctx().pixels_per_point()) {
        if let epaint::Primitive::Mesh(mesh) = primitive.primitive {
            let mut mesh = if arched { arch(mesh, rect) } else { mesh };
            if let Some(form) = mask {
                let points = polygon::vertices(form, &[])
                    .into_iter()
                    .map(|pt| polygon::screen(rect, pt))
                    .collect::<Vec<_>>();
                let edges = points
                    .iter()
                    .enumerate()
                    .map(|(i, &p)| (p, points[(i + 1) % points.len()] - p))
                    .collect::<Vec<_>>();
                mesh = clip_edges(mesh, &edges);
            }
            if !mesh.indices.is_empty() {
                p.with_clip_rect(primitive.clip_rect).add(Shape::mesh(mesh));
            }
        }
    }
}

// Tessellate in local space so glyphs, crops and freehand marks share one transform.
pub fn transformed(
    p: &Painter,
    b: Rect,
    angle: f32,
    gradient: Option<(Color32, Color32, bool)>,
    draw: impl FnOnce(&Painter),
) {
    if angle == 0. && gradient.is_none() {
        draw(p);
        return;
    }
    let id = LayerId::new(Order::Middle, Id::unique("transformed geometry"));
    let mut scratch = p.clone().with_layer_id(id);
    scratch.set_clip_rect(b.expand(32.));
    scratch.set_opacity(1.);
    draw(&scratch);
    let list = p.ctx().graphics_mut(|g| std::mem::take(g.entry(id)));
    let shapes = list.all_entries().cloned().collect();
    for primitive in p.ctx().tessellate(shapes, p.ctx().pixels_per_point()) {
        let epaint::Primitive::Mesh(mesh) = primitive.primitive else {
            continue;
        };
        let r = primitive.clip_rect;
        let corners = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
        let edges: [_; 4] =
            std::array::from_fn(|i| (corners[i], corners[(i + 1) % 4] - corners[i]));
        let mut mesh = clip_edges(mesh, &edges);
        for vertex in &mut mesh.vertices {
            if let Some((from, to, vertical)) = gradient
                && vertex.color.a() > 0
            {
                let alpha = vertex.color.a() as f32 / 255.;
                let expected = from.gamma_multiply(alpha);
                if expected.r().abs_diff(vertex.color.r()) <= 1
                    && expected.g().abs_diff(vertex.color.g()) <= 1
                    && expected.b().abs_diff(vertex.color.b()) <= 1
                {
                    let t = if vertical {
                        (vertex.pos.y - b.top()) / b.height()
                    } else {
                        (vertex.pos.x - b.left()) / b.width()
                    };
                    vertex.color = from
                        .lerp_to_gamma(to, t.clamp(0., 1.))
                        .gamma_multiply(alpha);
                }
            }
            vertex.pos = canvas::turn(vertex.pos, b.center(), angle);
        }
        if !mesh.indices.is_empty() {
            p.add(Shape::mesh(mesh));
        }
    }
}
