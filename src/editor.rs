use super::*;
use crate::canvas::turn;
use crate::paint::{at, handles};

pub struct AssetDrop(pub usize);
impl Studio {
    fn insert_tools(&mut self, ui: &mut Ui, popup: bool) {
        self.components(ui);
        ui.separator();

        ui.spacing_mut().item_spacing.x = 3.;
        if ui
            .add(Icon::Text.action("Text").frame_when_inactive(false))
            .clicked()
        {
            if popup {
                ui.close();
            }
            self.add(Layer::text())
        }
        if ui
            .add(Icon::Image.action("Image").frame_when_inactive(false))
            .clicked()
        {
            if popup {
                ui.close();
            }
            let i = (self.state.row() + 1) % ART.len();
            self.add(Layer::image(Some(i)))
        }
        if ui
            .add(Icon::Shape.action("Shape").frame_when_inactive(false))
            .clicked()
        {
            if popup {
                ui.close();
            }
            self.add(Layer::shape())
        }
    }
    pub fn editor(&mut self, ui: &mut Ui) {
        Frame::new()
            .inner_margin(4)
            .fill(ui.visuals().panel_fill)
            .stroke(ui.visuals().window_stroke)
            .corner_radius(8)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let front = ui.selectable_value(&mut self.state.back, false, "Front");
                    let back = ui.selectable_value(&mut self.state.back, true, "Back");
                    if front.changed() || back.changed() {
                        self.end_preview();
                    }
                    ui.separator();
                    ui.spacing_mut().item_spacing.x = 3.;
                    let narrow = ui.max_rect().width() < 710.;
                    if narrow {
                        ui.menu_button((Icon::Plus.atom(), "Insert", Icon::Down.atom()), |ui| {
                            self.insert_tools(ui, true)
                        });
                    } else {
                        self.insert_tools(ui, false);
                    }
                    self.state.check();
                    ui.separator();
                    if ui
                        .add(Icon::Draw.toggle("Draw", self.tool == Tool::Draw))
                        .clicked()
                    {
                        self.tool = if self.tool == Tool::Draw {
                            Tool::Object
                        } else {
                            self.on_image = matches!(
                                self.state
                                    .layers()
                                    .get(self.state.selected)
                                    .filter(|l| l.editable())
                                    .map(|l| &l.kind),
                                Some(Kind::Image { .. })
                            );
                            self.panels[1] = true;
                            Tool::Draw
                        }
                    }
                    if ui
                        .add(Icon::Card.toggle("Card data", self.tool == Tool::Card))
                        .clicked()
                    {
                        self.tool = Tool::Card;
                        self.panels[1] = true
                    }
                    ui.separator();
                    self.canvas
                        .menu(ui, &mut self.state.game.decks[self.state.deck]);
                    ui.toggle_value(&mut self.snap, "Snap")
                        .on_hover_text("Snap to edges and centers. Hold Alt to bypass.");
                })
            });
        if self.tool != Tool::Object {
            self.vertex = None;
        }
        if self.state.preview.is_some() {
            self.preview_bar(ui);
        }
        let available = ui.available_size();
        let (res, p) = ui.allocate_painter(available, Sense::click_and_drag());
        let height = self.state.deck().height();
        let (r, scale, panning) = self.canvas.viewport(ui, &res, height);
        self.nudge(ui, &res);
        let local = |pt: Pos2| ((pt - r.min) / scale).to_pos2();
        let clamp = |pt: Pos2| [pt.x.clamp(0., W), pt.y.clamp(0., height)];
        let mut y = res.rect.top() + 8.;
        while y < res.rect.bottom() {
            let mut x = res.rect.left() + 8.;
            while x < res.rect.right() {
                p.circle_filled(pos2(x, y), 0.82, Color32::from_gray(57));
                x += 17.;
            }
            y += 17.;
        }
        if let Some(drop) = res.dnd_release_payload::<AssetDrop>() {
            self.set_image(drop.0)
        }
        let drawing = self.tool == Tool::Draw && !self.state.deck().cards.is_empty();
        if drawing {
            self.brush.force = ui.input(|i| {
                i.events.iter().rev().find_map(|event| match event {
                    Event::Touch { force: Some(f), .. } if f.is_finite() => Some(f.clamp(0., 1.)),
                    _ => None,
                })
            });
        }
        let mut guides = [None; 2];
        let selected = self.state.selected;
        let members = self.members();
        let editing = self.vertex.is_some()
            && members.contains(&selected)
            && matches!(
                self.state.layers().get(selected).map(|l| &l.kind),
                Some(Kind::Shape { .. })
            );
        if !editing {
            self.vertex = None;
        }
        let angle = if members.len() == 1 && members.contains(&selected) {
            self.state.layers()[selected].rotation
        } else {
            0.
        };
        let ink_target = self
            .ink_box()
            .map(|bounds| (at(r, bounds), self.state.layers()[selected].rotation));
        let ink_point =
            |pt| ink_target.map_or(pt, |(area, rotation)| turn(pt, area.center(), -rotation));
        let hit = |pt: Pos2, state: &State| {
            if self.tool == Tool::Object && members.contains(&selected) {
                let box_rect = at(r, selection::envelope(state.layers(), &members));
                for (center, kind) in handles(box_rect) {
                    if turn(center, box_rect.center(), angle).distance(pt) <= 8. {
                        return Some((state.selected, kind));
                    }
                }
            }
            state
                .layers()
                .iter()
                .rposition(|l| {
                    let b = at(r, l.bounds);
                    l.editable()
                        && state
                            .deck()
                            .cards
                            .get(state.row())
                            .is_none_or(|c| l.visible(c))
                        && b.contains(turn(pt, b.center(), -l.rotation))
                })
                .map(|i| (i, [0, 0]))
        };
        if let Some(pt) = res.hover_pos() {
            let cursor = if panning {
                CursorIcon::Grabbing
            } else if drawing || editing {
                CursorIcon::Crosshair
            } else {
                match hit(pt, &self.state).map(|v| v.1) {
                    Some([0, 0]) => CursorIcon::Move,
                    Some([0, _]) => CursorIcon::ResizeVertical,
                    Some([_, 0]) => CursorIcon::ResizeHorizontal,
                    Some([x, y]) if x == y => CursorIcon::ResizeNwSe,
                    Some(_) => CursorIcon::ResizeNeSw,
                    None => CursorIcon::Default,
                }
            };
            ui.ctx().set_cursor_icon(cursor);
        }
        if !panning
            && (res.clicked() || res.drag_started())
            && let Some(pt) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| res.interact_pointer_pos())
        {
            self.drag = None;
            if editing {
                let layer = &self.state.layers()[selected];
                if let Kind::Shape { form, points, .. } = &layer.kind {
                    let b = at(r, layer.bounds);
                    let pts = polygon::vertices(*form, points);
                    if let Some((i, _)) = pts
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            (
                                i,
                                turn(polygon::screen(b, v), b.center(), layer.rotation)
                                    .distance(pt),
                            )
                        })
                        .filter(|(_, d)| *d <= 10.)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                    {
                        self.vertex = Some(i);
                        if res.drag_started() {
                            self.drag = Some(Drag {
                                members: vec![],
                                origin: pt,
                                initial: layer.bounds,
                                handle: [0, 0],
                            });
                        }
                    } else if res.clicked() {
                        self.vertex = None;
                    }
                }
            } else if drawing {
                let area = self.ink_box().map_or(r, |b| at(r, b));
                if area.contains(ink_point(pt)) {
                    self.mark(clamp(local(ink_point(pt))), true);
                    if res.drag_started() {
                        self.drag = Some(Drag {
                            members: vec![],
                            origin: pt,
                            initial: [0.; 4],
                            handle: [0; 2],
                        })
                    }
                }
            } else if let Some((i, handle)) = hit(pt, &self.state) {
                if !res.drag_started() || !members.contains(&i) || self.tool != Tool::Object {
                    self.select_layer(i, ui.input(|i| i.modifiers.shift) && !res.drag_started());
                }
                if res.drag_started() {
                    let ids = self.members();
                    self.drag = Some(Drag {
                        origin: pt,
                        initial: selection::envelope(self.state.layers(), &ids),
                        members: ids
                            .into_iter()
                            .map(|i| (i, self.state.layers()[i].bounds))
                            .collect(),
                        handle,
                    });
                }
            } else {
                self.tool = Tool::Frame
            }
        }
        if !panning
            && (res.dragged() || res.drag_stopped())
            && let Some(drag) = &self.drag
            && let Some(pt) = res.interact_pointer_pos()
        {
            if drawing {
                self.mark(clamp(local(ink_point(pt))), false);
            } else {
                let i = self.state.selected;
                let delta = (pt - drag.origin) / scale;
                let targets = (self.snap && !ui.input(|input| input.modifiers.alt)).then(|| {
                    snapping::Targets::new(self.state.layers(), &self.members(), height, scale)
                        .with_guides(&self.state.deck().guides)
                });
                if let Some(l) = self
                    .state
                    .template_mut()
                    .layers
                    .get_mut(i)
                    .filter(|l| l.editable())
                {
                    if let Some(index) = self.vertex
                        && let Kind::Shape { form, points, .. } = &mut l.kind
                    {
                        let mut pts = polygon::vertices(*form, points);
                        let mut v = clamp(local(turn(pt, at(r, l.bounds).center(), -l.rotation)));
                        if l.rotation == 0.
                            && let Some(t) = targets
                        {
                            guides = t.vertex(&mut v, l.bounds);
                        }
                        let [x, y, w, h] = l.bounds;
                        if let Some(point) = pts.get_mut(index) {
                            *point = [
                                ((v[0] - x) / w).clamp(0., 1.),
                                ((v[1] - y) / h).clamp(0., 1.),
                            ];
                            if polygon::triangles(&pts).is_some() {
                                *form = Form::Polygon;
                                *points = pts;
                            } else {
                                guides = [None; 2];
                            }
                        }
                    } else if angle != 0. && drag.handle != [0, 0] {
                        l.bounds =
                            canvas::rotated_resize(drag.initial, delta, drag.handle, angle, height);
                    } else {
                        let mut bounds =
                            transform(drag.initial, [delta.x, delta.y], drag.handle, height);
                        if let Some(t) = targets {
                            guides = t.bounds(&mut bounds, drag.handle);
                        }
                        drag.apply_group(&mut self.state.template_mut().layers, bounds);
                    }
                }
            }
        }
        if res.drag_stopped() {
            self.drag = None
        }
        let n = self.state.row();
        paint::card(
            &p,
            r,
            self.state.deck(),
            n,
            self.state.back,
            &self.state.textures,
            self.state.preview.map(|_| paint::Preview {
                template: self.state.template(),
                opacity: self.data_opacity,
            }),
        );
        if self.tool == Tool::Object
            && let Some(l) = self
                .state
                .layers()
                .get(self.state.selected)
                .filter(|l| l.editable())
        {
            let ids = self.members();
            let b = if self.vertex.is_none() && ids.len() > 1 {
                for &i in &ids {
                    p.rect_stroke(
                        at(r, self.state.layers()[i].bounds),
                        0.,
                        Stroke::new(1., PURPLE),
                        StrokeKind::Inside,
                    );
                }
                at(r, selection::envelope(self.state.layers(), &ids))
            } else {
                at(r, l.bounds)
            };
            let rotation = if ids.len() == 1 || self.vertex.is_some() {
                l.rotation
            } else {
                0.
            };
            canvas::outline(&p, b, rotation, Stroke::new(1.7, PURPLE));
            if let Some(index) = self.vertex
                && let Kind::Shape { form, points, .. } = &l.kind
            {
                let pts: Vec<_> = polygon::vertices(*form, points)
                    .into_iter()
                    .map(|v| turn(polygon::screen(b, v), b.center(), rotation))
                    .collect();
                p.add(Shape::closed_line(pts.clone(), Stroke::new(1.5, PURPLE)));
                for (j, pt) in pts.into_iter().enumerate() {
                    p.circle(
                        pt,
                        if j == index { 6. } else { 4.5 },
                        if j == index { PURPLE } else { Color32::WHITE },
                        Stroke::new(1.5, Color32::from_rgb(70, 38, 153)),
                    );
                }
            } else {
                for (pt, _) in handles(b) {
                    p.rect(
                        Rect::from_center_size(turn(pt, b.center(), rotation), Vec2::splat(9.)),
                        2.,
                        Color32::WHITE,
                        Stroke::new(1.6, Color32::from_rgb(117, 77, 215)),
                        StrokeKind::Inside,
                    );
                }
            }
        }
        self.canvas.paint_guides(&p, r, self.state.deck());
        snapping::paint(&p, r, scale, guides);
        p.text(
            r.center_bottom() + vec2(0., 17.),
            Align2::CENTER_CENTER,
            self.state
                .deck()
                .cards
                .get(n)
                .map_or("Empty deck · Add a card", |c| c.name.as_str()),
            FontId::proportional(14.),
            Color32::LIGHT_GRAY,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragging_a_vertex_changes_only_its_outline() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        app.add(Layer::shape());
        app.vertex = Some(0);
        let initial = app.state.layers()[app.state.selected].bounds;
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 750.))),
                    ..Default::default()
                },
                |ui| {
                    CentralPanel::default().show(ui, |ui| app.editor(ui));
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Circle(c) if c.radius == 6. && c.fill == PURPLE => Some(c.center),
                    _ => None,
                })
                .unwrap()
        };
        let start = frame(vec![]);
        let end = start + vec2(15., 27.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(start)]);
        frame(vec![button(start, true)]);
        frame(vec![Event::PointerMoved(end)]);
        let released = frame(vec![button(end, false)]);
        assert!(released.distance(end) < 0.1);
        assert_eq!(
            released,
            frame(vec![Event::PointerMoved(end + vec2(50., 50.))])
        );
        assert!(app.drag.is_none());
        let l = &app.state.layers()[app.state.selected];
        assert_eq!(l.bounds, initial);
        assert!(matches!(
            l.kind,
            Kind::Shape {
                form: Form::Polygon,
                ..
            }
        ));
    }
}
