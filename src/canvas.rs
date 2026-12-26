use super::*;

pub(super) struct View {
    zoom: f32,
    pan: Vec2,
    panning: bool,
    show_guides: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: Vec2::ZERO,
            panning: false,
            show_guides: true,
        }
    }
}
impl View {
    pub fn menu(&mut self, ui: &mut Ui, deck: &mut Deck) {
        ui.menu_button(format!("{:.0}%", self.zoom * 100.), |ui| {
            ui.set_width(218.);
            ui.label("Canvas zoom");
            ui.add(
                Slider::new(&mut self.zoom, 0.25..=8.)
                    .logarithmic(true)
                    .suffix("×"),
            );
            if ui.button("Fit and center").clicked() {
                self.pan = Vec2::ZERO;
                self.zoom = 1.;
                ui.close();
            }
            ui.weak("Scroll to zoom · Hold Space and drag to pan");
            ui.separator();
            ui.checkbox(&mut self.show_guides, "Show deck guides");
            ui.weak("Hidden guides still snap when Snap is on.");
            for (axis, label) in ["Vertical", "Horizontal"].iter().enumerate() {
                let size = deck.size_mm[axis];
                let guides = &mut deck.guides[axis];
                if ui.button(format!("+ {label} guide")).clicked() {
                    guides.push(0.5);
                    self.show_guides = true;
                }
                let mut remove = None;
                for (i, g) in guides.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let mut mm = *g * size;
                        if ui
                            .add(
                                DragValue::new(&mut mm)
                                    .range(0.0..=size)
                                    .speed(0.1)
                                    .suffix(" mm"),
                            )
                            .changed()
                        {
                            *g = mm / size;
                        }
                        if ui.small_button("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    guides.remove(i);
                }
            }
        })
        .response
        .on_hover_text("Zoom and deck guides");
    }
    pub fn viewport(&mut self, ui: &Ui, res: &Response, height: f32) -> (Rect, f32, bool) {
        let center = res.rect.center() - vec2(0., 9.);
        let fit = ((res.rect.height() - 55.) / height)
            .min((res.rect.width() - 44.) / W)
            .max(0.001);
        let space = !ui.ctx().text_edit_focused() && ui.input(|i| i.key_down(Key::Space));
        if res.drag_started() {
            self.panning = space || res.drag_started_by(PointerButton::Middle);
        }
        let pan = self.panning || (space && !res.dragged());
        if self.panning && res.dragged() {
            self.pan += res.drag_delta();
        }
        if !res.dragged() {
            self.panning = false;
        }
        if let Some(point) = res.hover_pos()
            && !res.dragged()
        {
            let delta = ui.input(|i| i.smooth_scroll_delta.y);
            if delta != 0. {
                let old = self.zoom;
                self.zoom = (old * (delta * 0.003).exp()).clamp(0.25, 8.);
                self.pan += (point - center - self.pan) * (1. - self.zoom / old);
            }
        }
        let scale = fit * self.zoom;
        let size = vec2(W, height) * scale;
        let max = (size + res.rect.size()) * 0.5 - vec2(30., 30.);
        let max = max.max(Vec2::ZERO);
        self.pan = self.pan.clamp(-max, max);
        (Rect::from_center_size(center + self.pan, size), scale, pan)
    }
    pub fn paint_guides(&self, p: &Painter, r: Rect, d: &Deck) {
        if !self.show_guides {
            return;
        }
        let stroke = Stroke::new(1., Color32::from_rgba_unmultiplied(43, 196, 246, 175));
        for x in &d.guides[0] {
            p.vline(r.left() + x * r.width(), r.y_range(), stroke);
        }
        for y in &d.guides[1] {
            p.hline(r.x_range(), r.top() + y * r.height(), stroke);
        }
    }
}
impl Studio {
    pub(super) fn nudge(&mut self, ui: &Ui, res: &Response) {
        if self.tool != Tool::Object
            || self.drag.is_some()
            || self.vertex.is_some()
            || ui.ctx().text_edit_focused()
            || ui.memory(|m| m.focused().is_some_and(|id| id != res.id))
            || self.confirm.is_some()
            || self.excel.is_some()
            || self.fill.is_some()
            || self.columns_open
            || self.help.is_some()
        {
            return;
        }
        let mut delta: [f32; 2] = ui.input(|i| {
            let step = if i.modifiers.shift { 10. } else { 1. };
            let v = |k| if i.key_pressed(k) { step } else { 0. };
            [
                v(Key::ArrowRight) - v(Key::ArrowLeft),
                v(Key::ArrowDown) - v(Key::ArrowUp),
            ]
        });
        if delta == [0.; 2] {
            return;
        }
        let ids = self.members();
        if ids.is_empty() {
            return;
        }
        let [x, y, w, h] = selection::envelope(self.state.layers(), &ids);
        delta[0] = delta[0].clamp(-x, (W - x - w).max(0.));
        delta[1] = delta[1].clamp(-y, (self.state.deck().height() - y - h).max(0.));
        let layers = &mut self.state.template_mut().layers;
        for i in ids {
            layers[i].bounds[0] += delta[0];
            layers[i].bounds[1] += delta[1];
        }
    }
    pub(super) fn arrange_selection(&mut self, ui: &mut Ui, ids: &[usize]) {
        ui.label("Align to selection");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 3.;
            for (axis, labels) in [
                ["Left", "Center horizontally", "Right"],
                ["Top", "Center vertically", "Bottom"],
            ]
            .into_iter()
            .enumerate()
            {
                for (place, label) in Placement::ALL.into_iter().zip(labels) {
                    if Icon::AlignLayer(axis == 1, place)
                        .compact(ui, true, label)
                        .clicked()
                    {
                        arrange(
                            &mut self.state.template_mut().layers,
                            ids,
                            axis,
                            Some(place),
                        );
                    }
                }
            }
        });
        if ids.len() > 2 {
            ui.horizontal_wrapped(|ui| {
                for (axis, name) in ["Space across", "Space down"].into_iter().enumerate() {
                    if ui.small_button(name).clicked() {
                        arrange(&mut self.state.template_mut().layers, ids, axis, None);
                    }
                }
            });
        }
    }
}
fn arrange(layers: &mut [Layer], ids: &[usize], axis: usize, align: Option<Placement>) {
    let bounds = selection::envelope(layers, ids);
    let len = axis + 2;
    if let Some(place) = align {
        for &i in ids {
            let b = &mut layers[i].bounds;
            b[axis] = bounds[axis] + place.offset(bounds[len] - b[len]);
        }
    } else {
        let mut sorted = ids.to_vec();
        sorted.sort_by(|a, b| layers[*a].bounds[axis].total_cmp(&layers[*b].bounds[axis]));
        let sum = ids.iter().map(|&i| layers[i].bounds[len]).sum::<f32>();
        let gap = (bounds[len] - sum) / (ids.len() - 1) as f32;
        let mut at = bounds[axis];
        for i in sorted {
            let b = &mut layers[i].bounds;
            b[axis] = at.clamp(
                bounds[axis],
                (bounds[axis] + bounds[len] - b[len]).max(bounds[axis]),
            );
            at += b[len] + gap;
        }
    }
}

pub fn turn(p: Pos2, center: Pos2, degrees: f32) -> Pos2 {
    center + emath::Rot2::from_angle(degrees.to_radians()) * (p - center)
}
pub fn outline(p: &Painter, b: Rect, angle: f32, stroke: Stroke) {
    p.add(Shape::closed_line(
        [
            b.left_top(),
            b.right_top(),
            b.right_bottom(),
            b.left_bottom(),
        ]
        .map(|pt| turn(pt, b.center(), angle))
        .to_vec(),
        stroke,
    ));
}

pub fn rotated_resize(
    b: [f32; 4],
    delta: Vec2,
    handle: [i8; 2],
    angle: f32,
    height: f32,
) -> [f32; 4] {
    let rot = emath::Rot2::from_angle(angle.to_radians());
    let local = rot.inverse() * delta;
    let mut next = transform(b, [local.x, local.y], handle, height);
    let center = |[x, y, w, h]: [f32; 4]| vec2(x + w / 2., y + h / 2.);
    let shift = center(next) - center(b);
    let adjust = rot * shift - shift;
    next[0] = (next[0] + adjust.x).clamp(0., (W - next[2]).max(0.));
    next[1] = (next[1] + adjust.y).clamp(0., (height - next[3]).max(0.));
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_handles_and_alignment() {
        let mut layers = vec![Layer::shape(); 3];
        for (l, x) in layers.iter_mut().zip([10., 43., 150.]) {
            l.bounds = [x, x, 30., 45.];
        }
        arrange(&mut layers, &[0, 1, 2], 0, None);
        assert_eq!(layers[1].bounds[0], 80.);
        arrange(&mut layers, &[0, 1, 2], 1, Some(Placement::End));
        assert!(layers.iter().all(|l| l.bounds[1] == 150.));
        let b = rotated_resize([100., 100., 60., 90.], vec2(0., 20.), [1, 0], 90., 420.);
        for (a, e) in b.into_iter().zip([90., 110., 80., 90.]) {
            assert!((a - e).abs() < 0.001);
        }
    }
    #[test]
    fn rotated_color_rules_and_local_changes_survive_a_save() {
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        let mut l = Layer::shape();
        l.bounds = [80., 130., 140., 40.];
        l.rotation = 90.;
        l.color = [255, 0, 0];
        l.gradient = Some(([0, 0, 255], false));
        if let Kind::Shape { form, border, .. } = &mut l.kind {
            *form = Form::Rectangle;
            *border = 0.;
        }
        l.visibility = Some(Visibility {
            source: Binding::Name,
            equals: d.cards[0].name.clone(),
            show: true,
        });
        d.guides[0].push(0.25);
        d.templates[0].layers = vec![l];
        d.templates[0].decorated = false;
        d.cards[1].template = d.templates[0].id;
        let mut renderer = raster::Renderer::new(d, &[]).unwrap();
        let img = renderer.render(d, 0, false, 120).unwrap();
        assert_eq!(img.get_pixel(100, 150).0, [255; 3]);
        assert!(img.get_pixel(150, 102).0[0] > 180 && img.get_pixel(150, 102).0[2] < 70);
        assert!(img.get_pixel(150, 195).0[2] > 180);
        let other = renderer.render(d, 1, false, 120).unwrap();
        assert_eq!(other.get_pixel(150, 102).0, [255; 3]);
        d.templates[0].layers[0].local.insert(
            d.cards[0].id.clone(),
            Appearance {
                hidden: true,
                color: None,
                opacity: 255,
            },
        );
        assert_eq!(
            renderer
                .render(d, 0, false, 120)
                .unwrap()
                .get_pixel(150, 102)
                .0,
            [255; 3]
        );
        let copy = d.duplicate_card(0);
        d.change_card_id(copy, "alternate").unwrap();
        assert!(d.templates[0].layers[0].local.contains_key("alternate"));
        let path =
            std::env::temp_dir().join(format!("canvas-{}.cwstudio", getrandom::u64().unwrap()));
        app.save_to(&path).unwrap();
        let mut other = Studio::new();
        other.open_from(&Context::default(), &path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(other.state.same_document(&app.state));
    }
    #[test]
    fn brush_force_smoothing_selection_and_mask() {
        let mut app = Studio::new();
        app.state.selected = 0;
        app.on_image = true;
        let layer = &mut app.state.template_mut().layers[0];
        layer.bounds = [50., 50., 200., 200.];
        layer.mask = Some(Form::Diamond);
        app.state.template_mut().decorated = false;
        app.brush.pressure = true;
        app.brush.smooth = 0.5;
        for (i, x) in [80., 150., 220.].into_iter().enumerate() {
            app.brush.force = Some(0.25 + i as f32 * 0.25);
            app.mark([x, if i == 1 { 170. } else { 130. }], i == 0);
        }
        let Kind::Image { ink, .. } = &app.state.layers()[0].kind else {
            panic!()
        };
        let line = &ink[&app.state.deck().cards[0].id][0];
        assert_eq!(line.pressure, [0.25, 0.5, 0.75]);
        assert!((line.points[1][1] - 0.5).abs() < 0.001);
        app.brush.select = true;
        app.mark([150., 150.], true);
        assert_eq!(app.brush.picked, Some(0));
        let mut renderer = raster::Renderer::new(app.state.deck(), &[]).unwrap();
        let image = renderer.render(app.state.deck(), 0, false, 120).unwrap();
        assert_eq!(image.get_pixel(55, 55).0, [255; 3]);
        assert_ne!(image.get_pixel(150, 150).0, [255; 3]);
    }
}
