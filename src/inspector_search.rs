use super::*;

#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub(super) enum Target {
    Template,
    Draw,
    Brush,
    Layer,
    Source,
    Type,
    Fit,
    Opacity,
    Align,
    Bounds,
    Face,
    Name,
    Copies,
    Effect,
    Art,
    Field(usize),
    Fields,
    Deck,
    Size,
    Print,
    Defaults,
}

pub(super) fn anchor(ui: &mut Ui, jump: Option<Target>, here: Target) {
    let id = ui.make_persistent_id(("jump highlight", here));
    let now = ui.input(|i| i.time);
    if jump == Some(here) {
        ui.scroll_to_cursor(Some(Align::Center));
        ui.data_mut(|data| data.insert_temp(id, now));
    }
    if let Some(started) = ui.data(|data| data.get_temp::<f64>(id)) {
        let remaining = (1.4 - (now - started)) as f32;
        if remaining > 0. {
            let start = ui.cursor().left_top();
            ui.painter().line_segment(
                [start, start + vec2(ui.available_width(), 0.)],
                Stroke::new(2., PURPLE.gamma_multiply((remaining * 2.).min(1.))),
            );
            ui.ctx().request_repaint();
        }
    }
}

struct Hit {
    target: Target,
    key: String,
    value: String,
}
fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
fn flag(v: bool) -> &'static str {
    if v { "On" } else { "Off" }
}

impl Studio {
    pub(super) fn searchable_inspector(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            panels::heading(ui, "INSPECTOR");
            guides::LAYERS.button(ui);
        });
        let mut enter = false;
        ui.horizontal(|ui| {
            ui.add(
                Button::new(Icon::Search.atom())
                    .frame(false)
                    .sense(Sense::hover()),
            );
            let id = ui.make_persistent_id("property query");
            let focused = ui.memory(|m| m.has_focus(id));
            let response = ui.add(
                TextEdit::singleline(&mut self.inspector_query)
                    .id(id)
                    .desired_width((ui.available_width() - 46.).max(45.))
                    .hint_text("Key or value"),
            );
            if focused && ui.input(|i| i.key_pressed(Key::Escape))
                || (!self.inspector_query.is_empty()
                    && Icon::Clear
                        .compact(ui, true, "Clear search (Esc)")
                        .clicked())
            {
                self.inspector_query.clear();
            }
            enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        });
        let searching = !self.inspector_query.trim().is_empty();
        let query_id = ui.scope_id().with("last query");
        let changed = ui.data_mut(|data| {
            let last = data.get_temp_mut_or_default::<String>(query_id);
            if *last == self.inspector_query {
                false
            } else {
                last.clone_from(&self.inspector_query);
                true
            }
        });
        let mut scroll = ScrollArea::vertical().id_salt(("properties", searching));
        if searching && changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            if !searching {
                self.inspector(ui);
                return;
            }
            let hits = self.matches_in_inspector();
            if hits.is_empty() {
                ui.weak("No matching properties in this selection.");
                return;
            }
            ui.weak(format!("{} found · Select to jump", hits.len()));
            for (i, hit) in hits.into_iter().enumerate() {
                let label = format!("{}\n{}", hit.key, hit.value);
                let row = Frame::new()
                    .inner_margin(6)
                    .corner_radius(5)
                    .fill(ui.visuals().faint_bg_color)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            Label::new(
                                RichText::new(&hit.key)
                                    .strong()
                                    .color(Color32::from_rgb(209, 193, 255)),
                            )
                            .truncate()
                            .sense(Sense::hover()),
                        );
                        ui.add(
                            Label::new(hit.value.lines().next().unwrap_or("—"))
                                .truncate()
                                .sense(Sense::hover()),
                        );
                    });
                let response = row
                    .response
                    .interact(Sense::click())
                    .on_hover_text(label)
                    .on_hover_cursor(CursorIcon::PointingHand);
                if response.hovered() {
                    ui.painter().rect_stroke(
                        response.rect,
                        5.,
                        Stroke::new(1., PURPLE),
                        StrokeKind::Inside,
                    );
                }
                if response.clicked() || (enter && i == 0) {
                    self.inspector_query.clear();
                    self.inspector_jump = Some(hit.target);
                    ui.ctx().request_repaint();
                    break;
                }
            }
        });
    }

    fn matches_in_inspector(&self) -> Vec<Hit> {
        use Target::*;
        let q = self.inspector_query.to_lowercase();
        let mut hits = Vec::new();
        let mut add = |target, key: &str, value: String| {
            let text = format!("{key} {value}").to_lowercase();
            if q.split_whitespace().all(|word| text.contains(word)) {
                hits.push(Hit {
                    target,
                    key: key.into(),
                    value,
                });
            }
        };
        let d = self.state.deck();
        let row = self.state.row();
        let card = d.cards.get(row);
        let face = &d.faces(self.state.back)[self.state.template()];
        let names = self.names();
        let image = |id: Option<usize>| {
            id.and_then(|i| names.get(&i))
                .cloned()
                .unwrap_or_else(|| "None".into())
        };
        let layer = self.state.layers().get(self.state.selected);
        match self.tool {
            Tool::Card => {
                if let Some(c) = card {
                    add(Name, "Name", c.name.clone());
                    add(Copies, "Copies", c.count.to_string());
                    add(Effect, "Effect", c.effect.clone());
                    add(Art, "Artwork", image(Some(c.art)));
                    for f in &d.fields {
                        if let Some(cell) = c.data.get(&f.id) {
                            add(
                                Field(f.id),
                                &f.name,
                                match cell {
                                    Cell::Text(t) => t.clone(),
                                    Cell::Image(id) => image(*id),
                                },
                            );
                        }
                    }
                }
                add(Fields, "Custom fields", "Add field".into());
                add(Deck, "Deck name", d.name.clone());
                add(
                    Size,
                    "Card size (mm)",
                    format!("{} × {}", d.size_mm[0], d.size_mm[1]),
                );
                add(
                    Print,
                    "Paper",
                    if d.paper == Paper::Letter {
                        "Letter"
                    } else {
                        "A4"
                    }
                    .into(),
                );
                add(Print, "Print cut guides", flag(d.cut_guides).into());
                for (back, key, id) in [
                    (false, "Default front", d.default_front),
                    (true, "Default back", d.default_back),
                ] {
                    if let Some(t) = d.faces(back).iter().find(|t| t.id == id) {
                        add(Defaults, key, t.name.clone());
                    }
                }
            }
            Tool::Frame => {
                add(Template, "Template name", face.name.clone());
                add(
                    Template,
                    "Classic frame and footer",
                    flag(face.decorated).into(),
                );
                if face.decorated {
                    add(Template, "Frame color", hex(face.frame));
                }
            }
            Tool::Draw => {
                if card.is_none() {
                    return hits;
                }
                add(
                    Draw,
                    "Draw on",
                    layer
                        .filter(|_| self.on_image)
                        .map_or_else(|| "Whole card".into(), |l| l.name.clone()),
                );
                add(
                    Brush,
                    "Brush",
                    if self.erase { "Erase stroke" } else { "Paint" }.into(),
                );
                add(Brush, "Ink color", hex(self.pen));
                add(Brush, "Brush width", self.width.to_string());
            }
            Tool::Object => {
                let Some(l) = layer else { return hits };
                add(Layer, "Layer name", l.name.clone());
                if l.hidden {
                    add(Layer, "Visibility", "Hidden".into());
                }
                if l.locked {
                    add(Layer, "Layer status", "Locked".into());
                }
                if !l.editable() {
                    return hits;
                }
                let field_name = |id: usize| {
                    d.fields
                        .iter()
                        .find(|f| f.id == id)
                        .map_or("", |f| f.name.as_str())
                };
                if let Some(rule) = &l.rule {
                    add(
                        Layer,
                        "Color rule",
                        format!("{} · {}", rule.equals, hex(rule.color)),
                    );
                }
                match &l.kind {
                    Kind::Text {
                        value,
                        field,
                        bold,
                        italic,
                        style,
                    } => {
                        let source = match field {
                            Binding::Field(id) => field_name(*id),
                            Binding::Name => "Name",
                            Binding::Custom => "Custom",
                            Binding::Effect => "Effect",
                            Binding::Footer => "Deck + number",
                        };
                        let content = card.map_or_else(
                            || value.clone(),
                            |c| paint::bound_text(d, c, row, *field, value).into_owned(),
                        );
                        add(Source, &format!("Text source · {source}"), content);
                        let font = d
                            .fonts
                            .iter()
                            .find(|f| style.family == Typeface::Imported(f.id))
                            .map_or_else(|| format!("{:?}", style.family), |f| f.name.clone());
                        add(Type, "Typography · Font", font);
                        add(
                            Type,
                            "Font size",
                            style.size.map_or_else(
                                || format!("Auto · {:.1}", l.bounds[3] * 0.72),
                                |n| n.to_string(),
                            ),
                        );
                        add(Type, "Text color", hex(l.color));
                        for (key, v) in [
                            ("Bold", *bold),
                            ("Italic", *italic),
                            ("Underline", style.underline),
                            ("Wrap", style.wrap),
                            ("Shrink to fit", style.shrink),
                        ] {
                            add(Type, key, flag(v).into());
                        }
                        add(
                            Type,
                            "Text alignment",
                            placement(style.horizontal, style.vertical),
                        );
                    }
                    Kind::Image {
                        asset,
                        field,
                        style,
                        ..
                    } => {
                        let (source, id) = if let Some(id) = field {
                            (
                                field_name(*id),
                                card.and_then(|c| match c.data.get(id) {
                                    Some(Cell::Image(i)) => *i,
                                    _ => None,
                                }),
                            )
                        } else if asset.is_some() {
                            ("Fixed", *asset)
                        } else {
                            ("Card artwork", card.map(|c| c.art))
                        };
                        add(Source, &format!("Image source · {source}"), image(id));
                        add(
                            Fit,
                            "Window",
                            if style.arch { "Arch" } else { "Rectangle" }.into(),
                        );
                        add(Fit, "Image fit", format!("{:?}", style.fit));
                        if style.fit != crate::model::Fit::Stretch {
                            add(
                                Fit,
                                "Crop anchor · Image position",
                                placement(style.horizontal, style.vertical),
                            );
                        }
                    }
                    Kind::Shape {
                        form,
                        radius,
                        border,
                        outline,
                        ..
                    } => {
                        add(Source, "Shape", format!("{form:?}"));
                        if *form != Form::Outline {
                            add(Source, "Fill color", hex(l.color));
                        }
                        if *form != Form::Divider {
                            add(Source, "Line color", hex(*outline));
                        }
                        if matches!(form, Form::Rectangle | Form::Outline) {
                            add(Source, "Corner radius", radius.to_string());
                        }
                        add(Source, "Outline width", border.to_string());
                    }
                }
                add(Opacity, "Rotation", format!("{}°", l.rotation));
                add(
                    Opacity,
                    "Appearance · Opacity",
                    format!("{:.0}%", l.opacity as f32 / 2.55),
                );
                add(Align, "Align to card", "Horizontal · Vertical".into());
                for (key, n) in ["Position X", "Position Y", "Size · Width", "Size · Height"]
                    .into_iter()
                    .zip(l.bounds)
                {
                    add(Bounds, key, format!("{n:.1}"));
                }
            }
        }
        if card.is_some() && self.state.preview.is_none() {
            add(
                Face,
                if self.state.back {
                    "Back template"
                } else {
                    "Front template"
                },
                face.name.clone(),
            );
        }
        hits
    }
}
fn placement(x: Placement, y: Placement) -> String {
    use Placement::*;
    format!(
        "{} · {}",
        match x {
            Start => "Left",
            Center => "Center",
            End => "Right",
        },
        match y {
            Start => "Top",
            Center => "Middle",
            End => "Bottom",
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_matches_active_values_and_bindings() {
        let mut app = Studio::new();
        app.tool = Tool::Card;
        let d = &mut app.state.game.decks[0];
        assert!(d.add_field("Resource tier", false));
        let id = d.fields.last().unwrap().id;
        app.state
            .card_mut()
            .data
            .insert(id, Cell::Text("Bronze".into()));
        app.inspector_query = "brONze tier".into();
        assert_eq!(app.matches_in_inspector()[0].target, Target::Field(id));
        app.add(Layer::text());
        assert!(app.matches_in_inspector().is_empty());
        let index = app.state.selected;
        if let Kind::Text { field, .. } = &mut app.state.template_mut().layers[index].kind {
            *field = Binding::Field(id);
        }
        assert_eq!(app.matches_in_inspector()[0].target, Target::Source);
        app.inspector_query = "opacity".into();
        assert_eq!(app.matches_in_inspector()[0].target, Target::Opacity);
        app.tool = Tool::Frame;
        assert!(app.matches_in_inspector().is_empty());
    }
    #[test]
    fn clicking_search_result_reveals_controls_without_editing() {
        let mut app = Studio::new();
        app.tool = Tool::Card;
        app.inspector_query = "Default back".into();
        let before = app.state.clone();
        let ctx = Context::default();
        setup(&ctx);
        let mut offset = 0.;
        let pos = pos2(750., 105.);
        for frame in 0..50 {
            let mut events = vec![Event::PointerMoved(pos)];
            if frame == 2 || frame == 3 {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: frame == 2,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut out = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 620.))),
                    ..Default::default()
                },
                |ui| {
                    app.inspector_panel(ui);
                },
            );
            for shape in &out.shapes {
                if let epaint::Shape::Text(t) = &shape.shape
                    && t.galley.text() == "Default back"
                {
                    offset = t.pos.y;
                }
            }
            out.textures_delta.clear();
        }
        assert!(app.inspector_query.is_empty());
        assert!(app.inspector_jump.is_none());
        assert!((60.0..620.).contains(&offset), "{offset}");
        assert!(app.state.same_document(&before));
        assert!(app.undo.is_empty() && !app.dirty);
    }
    #[test]
    fn size_link_opens_deck_dimensions_without_resizing() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        app.panels[1] = false;
        app.full = true;
        app.inspector_query = "bronze".into();
        let original = app.state.clone();
        for pressed in [None, Some(true), Some(false)] {
            let pos = pos2(20., 9.);
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut out = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| app.deck_size_link(ui),
            );
            out.textures_delta.clear();
        }
        assert!(app.panels[1] && !app.full && app.tool == Tool::Card);
        assert!(app.inspector_query.is_empty());
        assert_eq!(app.inspector_jump, Some(Target::Size));
        assert!(app.state.same_document(&original));
    }
    #[test]
    fn canvas_restores_custom_panel_visibility() {
        let mut app = Studio::new();
        app.panels = [true, false, true];
        app.toggle_canvas();
        assert_eq!(app.panels, [false; 3]);
        app.toggle_canvas();
        assert_eq!(app.panels, [true, false, true]);
        app.full = true;
        app.toggle_canvas();
        assert!(!app.full);
        assert_eq!(app.panels, [true, false, true]);
    }
}
