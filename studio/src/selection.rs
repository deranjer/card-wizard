use super::*;

impl Layer {
    pub fn editable(&self) -> bool {
        !self.hidden && !self.locked
    }
    pub fn uses_rule(&self, id: usize) -> bool {
        self.rule
            .as_ref()
            .is_some_and(|r| r.source == Binding::Field(id))
    }
    pub fn visible(&self, c: &Card) -> bool {
        if self.hidden || self.local.get(&c.id).is_some_and(|v| v.hidden) {
            return false;
        }
        self.visibility.as_ref().is_none_or(|v| {
            let current = match v.source {
                Binding::Name => &c.name,
                Binding::Effect => &c.effect,
                Binding::Field(i) => match c.data.get(&i) {
                    Some(Cell::Text(t)) => t,
                    _ => return false,
                },
                _ => return false,
            };
            (current == &v.equals) == v.show
        })
    }
    pub fn alpha(&self, c: &Card) -> u8 {
        self.local.get(&c.id).map_or(self.opacity, |a| a.opacity)
    }
    pub fn resolved_color(&self, c: &Card) -> [u8; 3] {
        if let Some(color) = self.local.get(&c.id).and_then(|a| a.color) {
            return color;
        }
        let Some(rule) = &self.rule else {
            return self.color;
        };
        let value = match rule.source {
            Binding::Name => &c.name,
            Binding::Effect => &c.effect,
            Binding::Field(i) => match c.data.get(&i) {
                Some(Cell::Text(v)) => v,
                _ => return self.color,
            },
            _ => return self.color,
        };
        if *value == rule.equals {
            rule.color
        } else {
            self.color
        }
    }
    pub fn variations(&mut self, ui: &mut Ui, fields: &[Field], card_id: Option<&str>) {
        ui.collapsing(
            if self.visibility.is_some() {
                "Visibility rule · active"
            } else {
                "Visibility rule"
            },
            |ui| {
                let mut enabled = self.visibility.is_some();
                if ui.checkbox(&mut enabled, "Match a field").changed() {
                    self.visibility = enabled.then_some(Visibility {
                        source: Binding::Name,
                        equals: String::new(),
                        show: true,
                    });
                }
                if let Some(rule) = &mut self.visibility {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut rule.show, true, "Show if");
                        ui.selectable_value(&mut rule.show, false, "Hide if");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut rule.source, Binding::Name, "Name");
                        ui.selectable_value(&mut rule.source, Binding::Effect, "Effect");
                        for field in fields.iter().filter(|f| !f.image) {
                            ui.selectable_value(
                                &mut rule.source,
                                Binding::Field(field.id),
                                &field.name,
                            );
                        }
                    });
                    ui.label("Equals (case sensitive)");
                    ui.text_edit_singleline(&mut rule.equals);
                }
            },
        );
        if let Some(id) = card_id {
            let mut enabled = self.local.contains_key(id);
            ui.collapsing(
                if enabled {
                    "Card override · active"
                } else {
                    "Card override"
                },
                |ui| {
                    ui.weak(format!("Only card {id} on this template"));
                    if ui.checkbox(&mut enabled, "Override appearance").changed() {
                        if enabled {
                            self.local.insert(
                                id.to_string(),
                                Appearance {
                                    hidden: false,
                                    opacity: self.opacity,
                                    color: None,
                                },
                            );
                        } else {
                            self.local.remove(id);
                        }
                    }
                    if let Some(local) = self.local.get_mut(id) {
                        ui.checkbox(&mut local.hidden, "Omit on this card");
                        ui.label("Card opacity");
                        ui.add(Slider::new(&mut local.opacity, 0..=255));
                        if !matches!(self.kind, Kind::Image { .. }) {
                            let mut custom = local.color.is_some();
                            if ui.checkbox(&mut custom, "Override color").changed() {
                                local.color = custom.then_some(self.color);
                            }
                            if let Some(color) = &mut local.color {
                                ui.color_edit_button_srgb(color);
                            }
                        }
                    }
                },
            );
        }
    }
    pub fn color_rule(&mut self, ui: &mut Ui, fields: &[Field]) {
        if matches!(self.kind, Kind::Image { .. }) {
            return;
        }
        ui.collapsing(
            if self.rule.is_some() {
                "Color rule · active"
            } else {
                "Color rule"
            },
            |ui| {
                let mut active = self.rule.is_some();
                if ui.checkbox(&mut active, "Match a card value").changed() {
                    self.rule = active.then_some(Rule {
                        source: Binding::Name,
                        equals: String::new(),
                        color: self.color,
                    });
                }
                if let Some(rule) = &mut self.rule {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut rule.source, Binding::Name, "Name");
                        ui.selectable_value(&mut rule.source, Binding::Effect, "Effect");
                        for f in fields.iter().filter(|f| !f.image) {
                            ui.selectable_value(&mut rule.source, Binding::Field(f.id), &f.name);
                        }
                    });
                    ui.label("Equals (case sensitive)");
                    ui.text_edit_singleline(&mut rule.equals);
                    ui.horizontal(|ui| {
                        ui.label("Use color");
                        ui.color_edit_button_srgb(&mut rule.color);
                    });
                }
            },
        );
    }
}
impl Studio {
    pub fn members(&self) -> Vec<usize> {
        let layers = self.state.layers();
        let chosen = |i| self.state.selected == i || self.extra.contains(&i);
        let groups: Vec<_> = layers
            .iter()
            .enumerate()
            .filter(|(i, l)| chosen(*i) && l.editable())
            .filter_map(|(_, l)| l.group)
            .collect();
        layers
            .iter()
            .enumerate()
            .filter(|(i, l)| {
                l.editable() && (chosen(*i) || l.group.is_some_and(|g| groups.contains(&g)))
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn select_layer(&mut self, i: usize, shift: bool) {
        let mut prev = self.members();
        self.extra.clear();
        if shift && self.tool == Tool::Object && self.state.layers()[i].editable() {
            let was = prev.contains(&i);
            let group = self.state.layers()[i].group;
            prev.retain(|&n| n != i && (group.is_none() || self.state.layers()[n].group != group));
            self.state.selected = if was { prev.pop().unwrap_or(i) } else { i };
            self.extra = prev;
        } else {
            self.state.selected = i;
        }
        self.vertex = None;
        self.tool = Tool::Object;
    }
    fn group(&mut self, join: bool) {
        let members = self.members();
        let id = join.then(|| next_id(self.state.layers().iter().filter_map(|l| l.group)));
        for i in members {
            self.state.template_mut().layers[i].group = id;
        }
        self.extra.clear();
    }
    pub fn layer_controls(&mut self, ui: &mut Ui) {
        let i = self.state.selected;
        let members = self.members();
        let Some(layer) = self.state.layers().get(i) else {
            return;
        };
        if !layer.editable() {
            ui.strong(&layer.name);
            let state = match (layer.hidden, layer.locked) {
                (true, true) => "Hidden and locked",
                (true, false) => "Hidden",
                _ => "Locked",
            };
            ui.weak(format!(
                "{state} · Use the icons in Layers to resume editing."
            ));
            return;
        }
        if members.len() < 2 && layer.group.is_none() {
            return;
        }
        let grouped = layer.group.is_some();
        if members.len() > 1 {
            self.arrange_selection(ui, &members);
        }
        ui.horizontal_wrapped(|ui| {
            if members.len() > 1 {
                ui.label(format!("{} selected", members.len()));
            }
            if grouped && ui.button("Ungroup").clicked() {
                self.group(false);
            } else if members.len() > 1 && !grouped && ui.button("Group").clicked() {
                self.group(true);
            }
        });
    }
    pub fn components(&mut self, ui: &mut Ui) {
        let mut insert = None;
        ui.menu_button("Components", |ui| {
            ui.label("Insert a copy of a group from this deck.");
            let mut any = false;
            for back in [false, true] {
                for t in self.state.deck().faces(back) {
                    let mut seen = std::collections::HashSet::new();
                    for layer in &t.layers {
                        if let Some(id) = layer.group
                            && seen.insert(id)
                        {
                            any = true;
                            let side = if back { "Back" } else { "Front" };
                            if ui
                                .button(format!("{side} · {} / {} #{id}", t.name, layer.name))
                                .clicked()
                            {
                                insert = Some(
                                    t.layers
                                        .iter()
                                        .filter(|l| l.group == Some(id))
                                        .cloned()
                                        .collect::<Vec<_>>(),
                                );
                                ui.close();
                            }
                        }
                    }
                }
            }
            if !any {
                ui.weak("Shift-click layers, then choose Group in the inspector.");
            }
        });
        if let Some(layers) = insert {
            self.insert_component(layers);
        }
    }
    fn insert_component(&mut self, layers: Vec<Layer>) {
        let id = next_id(self.state.layers().iter().filter_map(|l| l.group));
        for mut l in layers {
            l.group = Some(id);
            l.locked = false;
            l.hidden = false;
            l.local.clear();
            if let Kind::Image { ink, .. } = &mut l.kind {
                ink.clear();
            }
            self.add(l);
        }
    }
}

impl Drag {
    pub fn apply_group(&self, layers: &mut [Layer], bounds: [f32; 4]) {
        let [x, y, w, h] = self.initial;
        let [nx, ny, nw, nh] = bounds;
        let sx = nw / w;
        let sy = nh / h;
        if self
            .members
            .iter()
            .any(|(_, b)| b[2] * sx < 12. || b[3] * sy < 12.)
        {
            return;
        }
        for &(i, [a, b, c, d]) in &self.members {
            if let Some(l) = layers.get_mut(i)
                && l.editable()
            {
                l.bounds = [nx + (a - x) * sx, ny + (b - y) * sy, c * sx, d * sy];
            }
        }
    }
}
pub fn envelope(layers: &[Layer], members: &[usize]) -> [f32; 4] {
    let mut r = Rect::NOTHING;
    for &i in members {
        let [x, y, w, h] = layers[i].bounds;
        r = r.union(Rect::from_min_size(pos2(x, y), vec2(w, h)));
    }
    [r.left(), r.top(), r.width(), r.height()]
}

#[test]
fn group_move_copy_and_lock() {
    let mut app = Studio::new();
    app.select_layer(0, false);
    app.select_layer(1, true);
    app.group(true);
    let ids = app.members();
    assert_eq!(ids, vec![0, 1]);
    let initial = envelope(app.state.layers(), &ids);
    let drag = Drag {
        origin: Pos2::ZERO,
        initial,
        handle: [0, 0],
        members: ids
            .iter()
            .map(|&i| (i, app.state.layers()[i].bounds))
            .collect(),
    };
    drag.apply_group(
        &mut app.state.template_mut().layers,
        transform(initial, [10., 10.], [0, 0], H),
    );
    for (i, b) in drag.members {
        assert_eq!(app.state.layers()[i].bounds[0], b[0] + 10.);
    }
    app.insert_component(app.state.layers()[..2].to_vec());
    assert_eq!(app.members(), vec![3, 4]);
    app.state.template_mut().layers[3].locked = true;
    assert_eq!(app.members(), vec![4]);
    app.group(false);
    assert!(app.state.layers()[4].group.is_none());
}
