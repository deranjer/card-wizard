use super::*;
use crate::editor::AssetDrop;
use crate::inspector_search::{Target, anchor};
struct LayerDrop(usize);

#[derive(Clone, Copy)]
enum LayerAction {
    Visibility,
    Lock,
}

fn layer_action(
    ui: &mut Ui,
    rect: Rect,
    icon: Icon,
    active: bool,
    reveal: bool,
    label: &str,
) -> bool {
    // Always register the same hit target, including on the first frame of a hover.
    let mut slot = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(Direction::TopDown)),
    );
    slot.spacing_mut().button_padding = Vec2::ZERO;
    slot.spacing_mut().interact_size = rect.size();
    let focused = slot.memory(|m| m.has_focus(slot.next_auto_id()));
    if !active && !reveal && !focused {
        slot.set_opacity(0.);
    }
    let response = slot
        .add(
            Button::new(icon.atom())
                .selected(active)
                .frame_when_inactive(false),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response.clicked()
}

fn layer_row(
    ui: &mut Ui,
    layer: &Layer,
    active: bool,
) -> (Response, Response, Option<LayerAction>) {
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    let hovered =
        ui.rect_contains_pointer(rect) && !DragAndDrop::has_payload_of_type::<LayerDrop>(ui.ctx());
    if active || hovered {
        let fill = if active {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.inactive.weak_bg_fill
        };
        ui.painter().rect_filled(rect, 5., fill);
    }
    let wide = rect.width() >= 190.;
    let symbol = match layer.kind {
        Kind::Text { .. } => Icon::Text,
        Kind::Image { .. } => Icon::Image,
        Kind::Shape { .. } => Icon::Shape,
    };
    let name = layer
        .group
        .map_or_else(|| layer.name.clone(), |g| format!("#{g} {}", layer.name));
    let mut text = RichText::new(name);
    if layer.hidden {
        text = text.weak();
    }
    let mut body = rect;
    body.max.x -= 54.;
    let sense = if layer.locked {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(body)
            .layout(Layout::centered_and_justified(Direction::TopDown)),
    );
    content.spacing_mut().button_padding.x = 4.;
    let button = if wide {
        let grip = if layer.locked {
            Atom::paint(Vec2::splat(12.), |_, _| {})
        } else {
            Icon::Grip.atom()
        };
        Button::new((grip, symbol.atom(), text, Atom::grow()))
    } else {
        Button::new((symbol.atom(), text, Atom::grow()))
    };
    let hint = if layer.locked {
        "Locked · Unlock to reorder"
    } else {
        "Shift-click to select multiple · Drag to reorder"
    };
    let select = content
        .add(button.frame(false).gap(6.).truncate().sense(sense))
        .on_hover_cursor(if layer.locked {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Grab
        })
        .on_hover_text(format!("{} · {hint}", layer.name));
    let slot =
        |offset| Rect::from_center_size(rect.right_center() - vec2(offset, 0.), vec2(24., 26.));
    let visibility = layer_action(
        ui,
        slot(40.),
        Icon::Eye {
            hidden: layer.hidden,
        },
        layer.hidden,
        hovered,
        if layer.hidden {
            "Show layer"
        } else {
            "Hide layer"
        },
    );
    let lock = layer_action(
        ui,
        slot(14.),
        Icon::Padlock {
            locked: layer.locked,
        },
        layer.locked,
        hovered,
        if layer.locked {
            "Unlock layer"
        } else {
            "Lock layer"
        },
    );
    let action = if visibility {
        Some(LayerAction::Visibility)
    } else if lock {
        Some(LayerAction::Lock)
    } else {
        None
    };
    (row, select, action)
}
pub(super) fn heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(studio_font(12., true))
            .strong()
            .color(Color32::from_rgb(192, 199, 221)),
    );
}
fn section(ui: &mut Ui, text: &str) {
    ui.add_space(7.);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.), Sense::hover());
    ui.painter()
        .rect_filled(line, 0., Color32::from_rgb(70, 77, 96));
    ui.add_space(3.);
    heading(ui, text);
    ui.add_space(1.);
}
fn nav(ui: &mut Ui, icon: Icon, name: &str, count: usize, selected: bool) -> Response {
    let btn = icon
        .toggle(name, selected)
        .right_text(RichText::new(count.to_string()).small().weak())
        .truncate();
    ui.add_sized([ui.available_width(), 32.], btn)
}
impl Studio {
    pub(super) fn deck_picker(&mut self, ui: &mut Ui, width: f32) {
        let mut selected = self.state.deck;
        ComboBox::from_id_salt("active deck")
            .width(width)
            .truncate()
            .selected_text(&self.state.deck().name)
            .show_ui(ui, |ui| {
                for (i, deck) in self.state.game.decks.iter().enumerate() {
                    let [w, h] = deck.size_mm;
                    if nav(
                        ui,
                        Icon::Deck,
                        &format!("{} · {w} × {h} mm", deck.name),
                        deck.cards.len(),
                        selected == i,
                    )
                    .on_hover_text(format!("{} · {w} × {h} mm", deck.name))
                    .clicked()
                    {
                        selected = i;
                        ui.close();
                    }
                }
                if !self.review {
                    ui.separator();
                    for (copy, label) in [
                        (true, "Duplicate deck"),
                        (false, "Copy design without cards"),
                    ] {
                        if ui.button(label).clicked() {
                            selected = self
                                .state
                                .game
                                .duplicate_deck(self.state.deck, copy)
                                .unwrap();
                            self.state.game.decks[selected].name.push_str(" copy");
                            self.state.rows.push(0);
                            self.tool = Tool::Card;
                            ui.close();
                        }
                    }
                    if ui
                        .add(Icon::Plus.action("New deck").frame_when_inactive(false))
                        .clicked()
                    {
                        selected = self.state.game.append_deck(None).expect("blank deck");
                        self.state.rows.push(0);
                        self.tool = Tool::Card;
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Switch deck");
        if self.state.deck != selected {
            self.column_edit = None;
            self.state.deck = selected;
            self.output.sheet = 0;
            self.end_preview();
        }
    }
    pub(super) fn deck_size_link(&mut self, ui: &mut Ui) {
        let [w, h] = self.state.deck().size_mm;
        if ui
            .link(format!("{w} × {h} mm"))
            .on_hover_text("Edit card size for every card in this deck")
            .clicked()
        {
            self.review = false;
            self.full = false;
            self.panels[1] = true;
            self.tool = Tool::Card;
            self.inspector_query.clear();
            self.inspector_jump = Some(Target::Size);
        }
    }
    pub fn project(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            heading(ui, "DECK");
            self.deck_size_link(ui);
        });
        self.deck_picker(ui, ui.available_width());
        ui.separator();
        ScrollArea::vertical()
            .id_salt(("layers and templates", self.state.deck))
            .show(ui, |ui| self.project_contents(ui));
    }
    fn project_contents(&mut self, ui: &mut Ui) {
        let mut index = self.state.selected;
        let mut clicked = None;
        let members = self.members();
        let len = self.state.layers().len();
        let mut move_to = None;
        ui.spacing_mut().item_spacing.y = 4.;
        ui.horizontal(|ui| {
            heading(ui, &format!("LAYERS  {len}"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().button_padding.x = 4.;
                let enabled = self.tool == Tool::Object
                    && self.state.layers().get(index).is_some_and(|l| !l.locked);
                if Icon::Down
                    .compact(ui, enabled && index > 0, "Send backward")
                    .clicked()
                {
                    move_to = Some(index - 1)
                }
                if Icon::Up
                    .compact(ui, enabled && index + 1 < len, "Bring forward")
                    .clicked()
                {
                    move_to = Some(index + 1)
                }
            });
        });
        let mut toggle = None;
        for (i, l) in self.state.layers().iter().enumerate().rev() {
            let active = self.tool == Tool::Object && (index == i || members.contains(&i));
            let (r, select, action) = ui.push_id(i, |ui| layer_row(ui, l, active)).inner;
            if let Some(action) = action {
                toggle = Some((i, action));
            }
            if select.clicked() {
                self.vertex = None;
                self.copy_targets.clear();
                clicked = Some(i);
            }
            select.context_menu(|ui| {
                if ui
                    .button(if l.hidden { "Show layer" } else { "Hide layer" })
                    .clicked()
                {
                    toggle = Some((i, LayerAction::Visibility));
                    ui.close();
                }
                if ui
                    .button(if l.locked {
                        "Unlock layer"
                    } else {
                        "Lock layer"
                    })
                    .clicked()
                {
                    toggle = Some((i, LayerAction::Lock));
                    ui.close();
                }
                ui.separator();
                for (label, dest) in [
                    ("Bring to front", len - 1),
                    ("Bring forward", (i + 1).min(len - 1)),
                    ("Send backward", i.saturating_sub(1)),
                    ("Send to back", 0),
                ] {
                    if ui
                        .add_enabled(!l.locked && dest != i, Button::new(label))
                        .clicked()
                    {
                        index = i;
                        move_to = Some(dest);
                        ui.close();
                    }
                }
            });
            if !l.locked {
                select.dnd_set_drag_payload(LayerDrop(i));
            }
            if let Some(src) = r.dnd_hover_payload::<LayerDrop>()
                && src.0 != i
            {
                let y = if src.0 < i {
                    r.rect.top()
                } else {
                    r.rect.bottom()
                };
                ui.painter()
                    .hline(r.rect.x_range(), y, Stroke::new(2., PURPLE));
            }
            if let Some(src) = r.dnd_release_payload::<LayerDrop>()
                && src.0 < len
            {
                index = src.0;
                move_to = Some(i);
            }
        }
        if let Some((i, action)) = toggle {
            let layer = &mut self.state.template_mut().layers[i];
            match action {
                LayerAction::Visibility => layer.hidden = !layer.hidden,
                LayerAction::Lock => layer.locked = !layer.locked,
            }
            if !layer.editable() && i == index {
                self.vertex = None;
                self.drag = None;
                self.on_image = false;
            }
        }
        if let Some(to) = move_to
            && !self.state.layers()[index].locked
        {
            self.extra.clear();
            self.vertex = None;
            self.copy_targets.clear();
            self.state.template_mut().reorder(index, to);
            index = to;
            self.tool = Tool::Object
        }
        if let Some(i) = clicked {
            self.select_layer(i, ui.input(|i| i.modifiers.shift));
        } else {
            self.state.selected = index;
        }
        if ui
            .add_sized(
                [ui.available_width(), 30.],
                Button::selectable(
                    self.tool == Tool::Frame,
                    (Icon::Frame.atom(), "Frame", Atom::grow()),
                ),
            )
            .clicked()
        {
            self.tool = Tool::Frame
        }
        let back = self.state.back;
        section(
            ui,
            if back {
                "BACK TEMPLATES"
            } else {
                "FRONT TEMPLATES"
            },
        );
        let active = self.state.template();
        for (i, t) in self.state.deck().faces(back).iter().enumerate() {
            let used = self
                .state
                .deck()
                .cards
                .iter()
                .filter(|c| c.face(back) == t.id)
                .count();
            if nav(ui, Icon::Card, &t.name, used, i == active)
                .on_hover_text("Preview and edit without changing card assignments")
                .clicked()
            {
                self.browse(t.id);
                break;
            }
        }
        let blank = ui
            .add(
                Icon::Plus
                    .action("Blank template")
                    .frame_when_inactive(false),
            )
            .clicked();
        if blank
            || ui
                .add(
                    Icon::Copy
                        .action("Duplicate design")
                        .frame_when_inactive(false),
                )
                .clicked()
        {
            let faces = self.state.game.decks[self.state.deck].faces_mut(back);
            let id = next_id(faces.iter().map(|t| t.id));
            let mut t = if blank {
                Template::blank(id, "")
            } else {
                faces[active].clone()
            };
            t.id = id;
            t.name = format!("Custom {id}");
            faces.push(t);
            self.browse(id);
        }
        guides::TEMPLATES.link(ui);
    }
    pub fn names(&self) -> BTreeMap<usize, String> {
        ART.iter()
            .enumerate()
            .map(|(i, s)| (i, s.to_string()))
            .chain(self.state.assets.iter().map(|a| (a.id, a.name.clone())))
            .collect()
    }
    pub fn set_image(&mut self, i: usize) {
        if i >= ART.len() && !self.state.textures.contains_key(&i) {
            return;
        }
        let n = self.state.selected;
        if self.tool == Tool::Object && self.state.layers().get(n).is_some_and(|l| !l.editable()) {
            return;
        }
        if self.tool == Tool::Object
            && let Some(Layer {
                kind: Kind::Image { asset, field, .. },
                ..
            }) = self.state.template_mut().layers.get_mut(n)
        {
            *asset = Some(i);
            *field = None;
            return;
        }
        if !self.state.deck().cards.is_empty() {
            self.state.card_mut().art = i;
        } else {
            self.status = "Add a card or select an image layer first".into()
        }
    }
    pub fn inspector(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 5.;
        let jump = self.inspector_jump.take();
        let t = self.state.template();
        let i = self.state.selected;
        let d = self.state.deck();
        let card_id = d.cards.get(self.state.row()).map(|c| c.id.clone());
        let face = &d.faces(self.state.back)[t];
        let used = d
            .cards
            .iter()
            .filter(|c| c.face(self.state.back) == face.id)
            .count();
        let fields = d.fields.clone();
        let fonts = d.fonts.clone();
        let height = d.height();
        let personal = matches!(self.tool, Tool::Card | Tool::Draw);
        let name = if personal {
            d.cards
                .get(self.state.row())
                .map_or("Empty deck", |c| c.name.as_str())
        } else {
            face.name.as_str()
        };
        let scope = if personal {
            "This card only".to_owned()
        } else {
            format!(
                "Shared template · {used} card{}",
                if used == 1 { "" } else { "s" }
            )
        };
        Frame::new()
            .fill(Color32::from_rgb(53, 47, 78))
            .inner_margin(10)
            .corner_radius(6)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add(
                    Label::new(RichText::new(name).strong().font(studio_font(15., true)))
                        .truncate(),
                );
                ui.label(
                    RichText::new(scope)
                        .size(12.)
                        .color(Color32::from_rgb(209, 193, 255)),
                );
            });
        let names = self.names();
        // The numeric readout sits beside the track, outside slider_width.
        ui.spacing_mut().slider_width = (ui.available_width() - 80.).max(48.);
        ui.spacing_mut().text_edit_width = ui.available_width();
        match self.tool {
            Tool::Frame => {
                anchor(ui, jump, Target::Template);
                section(ui, "TEMPLATE");
                ui.label("Template name");
                ui.text_edit_singleline(&mut self.state.template_mut().name);
                ui.checkbox(
                    &mut self.state.template_mut().decorated,
                    "Classic frame and footer",
                );
                if self.state.template_mut().decorated {
                    ui.horizontal(|ui| {
                        ui.label("Frame color");
                        ui.color_edit_button_srgb(&mut self.state.template_mut().frame);
                    });
                }
                if self.state.template_mut().decorated
                    && ui
                        .button("Convert to layers")
                        .on_hover_text("Split the classic frame into six editable layers")
                        .clicked()
                {
                    self.state.template_mut().expand_frame(height);
                    self.extra.clear();
                    self.state.selected = 5;
                    self.tool = Tool::Object;
                }
                self.manage_template(ui);
            }
            Tool::Draw => {
                anchor(ui, jump, Target::Draw);
                section(ui, "DRAW ON");
                if self.state.deck().cards.is_empty() {
                    ui.label("Add a card to start drawing.");
                    return;
                }
                if !matches!(
                    self.state
                        .layers()
                        .get(self.state.selected)
                        .filter(|l| l.editable())
                        .map(|l| &l.kind),
                    Some(Kind::Image { .. })
                ) {
                    self.on_image = false;
                }
                ui.selectable_value(&mut self.on_image, false, "Whole card");
                let mut target = None;
                for (n, layer) in self.state.layers().iter().enumerate() {
                    if layer.editable()
                        && matches!(layer.kind, Kind::Image { .. })
                        && ui
                            .selectable_label(
                                self.on_image && self.state.selected == n,
                                format!("Image · {}", layer.name),
                            )
                            .clicked()
                    {
                        target = Some(n);
                    }
                }
                if let Some(n) = target {
                    self.on_image = true;
                    self.state.selected = n;
                }
                anchor(ui, jump, Target::Brush);
                section(ui, "BRUSH");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(!self.erase && !self.brush.select, "Brush")
                        .clicked()
                    {
                        self.erase = false;
                        self.brush.select = false;
                    }
                    if ui.selectable_label(self.brush.select, "Select").clicked() {
                        self.brush.select = true;
                        self.erase = false;
                        self.brush.picked = None;
                    }
                    if ui.selectable_label(self.erase, "Erase stroke").clicked() {
                        self.erase = true;
                        self.brush.select = false;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (label, width, smooth) in
                        [("Pen", 1.5, 0.1), ("Marker", 6., 0.35), ("Wash", 13., 0.65)]
                    {
                        if ui.small_button(label).clicked() {
                            self.width = width;
                            self.brush.smooth = smooth;
                            self.erase = false;
                            self.brush.select = false;
                        }
                    }
                });
                ui.label("Smoothing");
                ui.add(Slider::new(&mut self.brush.smooth, 0.0..=1.0));
                ui.checkbox(&mut self.brush.pressure,"Use pen pressure").on_hover_text("Uses pressure when the input device reports it. Mouse strokes keep a constant width.");
                ui.horizontal(|ui| {
                    ui.label("Ink");
                    ui.color_edit_button_srgb(&mut self.pen);
                });
                ui.label("Brush width");
                ui.add(Slider::new(&mut self.width, 1.0..=14.));
                if !self.state.deck().cards.is_empty() && ui.button("Clear strokes").clicked() {
                    self.clear_ink()
                }
                self.stroke_controls(ui);
                if ui.button("Done drawing").clicked() {
                    self.tool = Tool::Object
                }
            }
            Tool::Card => {
                section(ui, "CARD DATA");
                self.deck_settings(ui, &names, jump);
            }
            Tool::Object => {
                anchor(ui, jump, Target::Layer);
                self.layer_controls(ui);
                let row = self.state.row();
                let t = self.state.template();
                let d = &mut self.state.game.decks[self.state.deck];
                let sources = picker::fields(d, row);
                let card = d.cards.get(row);
                let footer = card.map_or_else(
                    || "No card".to_owned(),
                    |c| paint::bound_text(d, c, row, Binding::Footer, "").into_owned(),
                );
                let layers = if self.state.back {
                    &mut d.backs[t].layers
                } else {
                    &mut d.templates[t].layers
                };
                let Some(layer) = layers.get_mut(i) else {
                    ui.label("Add a layer above the canvas.");
                    return;
                };
                if !layer.editable() {
                    return;
                }
                section(ui, "LAYER");
                ui.text_edit_singleline(&mut layer.name);
                layer.variations(ui, &sources, card_id.as_deref());
                layer.color_rule(ui, &sources);
                let mut library = false;
                let mut import = false;
                anchor(ui, jump, Target::Source);
                match &mut layer.kind {
                    Kind::Text {
                        value,
                        field,
                        bold,
                        italic,
                        style,
                    } => {
                        section(ui, "TEXT SOURCE");
                        picker::text(ui, field, sources, value, footer);
                        if *field == Binding::Custom {
                            ui.add(TextEdit::multiline(value).desired_rows(3));
                        } else if card.is_some()
                            && *field != Binding::Footer
                            && ui
                                .add(Icon::Card.action("Edit card value").truncate())
                                .clicked()
                        {
                            self.tool = Tool::Card;
                            self.inspector_jump = match field {
                                Binding::Name => Some(Target::Name),
                                Binding::Effect => Some(Target::Effect),
                                Binding::Field(id) => Some(Target::Field(*id)),
                                _ => None,
                            };
                        }
                        anchor(ui, jump, Target::Type);
                        section(ui, "TYPOGRAPHY");
                        designer::typography(
                            ui,
                            style,
                            layer.bounds[3],
                            bold,
                            italic,
                            &mut layer.color,
                            &fonts,
                        );
                        if ui.small_button("Manage fonts…").clicked() {
                            self.font_view = true;
                            self.panels[2] = true;
                            self.tab = Tab::Library;
                        }
                    }
                    Kind::Image {
                        asset,
                        field,
                        style,
                        ..
                    } => {
                        section(ui, "IMAGE SOURCE");
                        picker::Images {
                            names: &names,
                            textures: &self.state.textures,
                        }
                        .layer(ui, asset, field, &fields, card);
                        library = ui
                            .add(Icon::Library.action("Choose image").truncate())
                            .clicked();
                        import = ui.button("Import image…").clicked();
                        anchor(ui, jump, Target::Fit);
                        section(ui, "WINDOW");
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut style.arch, false, "Rectangle");
                            ui.selectable_value(&mut style.arch, true, "Arch");
                        });
                        ui.label("Image mask");
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut layer.mask, None, "None");
                            for form in
                                [Form::Diamond, Form::Ellipse, Form::Triangle, Form::Hexagon]
                            {
                                ui.selectable_value(
                                    &mut layer.mask,
                                    Some(form),
                                    format!("{form:?}"),
                                );
                            }
                        });
                        section(ui, "IMAGE FIT");
                        designer::image_style(ui, style);
                    }
                    Kind::Shape {
                        form,
                        points,
                        radius,
                        border,
                        outline,
                    } => {
                        ComboBox::from_id_salt("shape")
                            .width(ui.available_width())
                            .selected_text(format!("{form:?}"))
                            .show_ui(ui, |ui| {
                                for f in [
                                    Form::Rectangle,
                                    Form::Ellipse,
                                    Form::Diamond,
                                    Form::Star,
                                    Form::Triangle,
                                    Form::Hexagon,
                                    Form::Divider,
                                    Form::Outline,
                                ] {
                                    if ui.selectable_value(form, f, format!("{f:?}")).changed() {
                                        points.clear();
                                        self.vertex = None;
                                    }
                                }
                            });
                        ui.horizontal_wrapped(|ui| {
                            if *form != Form::Outline {
                                ui.label(if *form == Form::Divider {
                                    "Color"
                                } else {
                                    "Fill"
                                });
                                ui.color_edit_button_srgb(&mut layer.color);
                            }
                            if *form != Form::Divider {
                                ui.label("Line");
                                ui.color_edit_button_srgb(outline);
                            }
                        });
                        if !matches!(*form, Form::Outline | Form::Divider) {
                            let mut enabled = layer.gradient.is_some();
                            if ui.checkbox(&mut enabled, "Gradient fill").changed() {
                                layer.gradient = enabled.then_some(([255; 3], true));
                            }
                            if let Some((end, vertical)) = &mut layer.gradient {
                                ui.horizontal_wrapped(|ui| {
                                    ui.color_edit_button_srgb(end);
                                    ui.checkbox(vertical, "Vertical");
                                });
                            }
                        }
                        if matches!(*form, Form::Rectangle | Form::Outline) {
                            ui.label("Corner radius");
                            ui.add(Slider::new(radius, 0.0..=100.));
                        }
                        if !matches!(*form, Form::Divider | Form::Outline) {
                            polygon::controls(ui, form, points, &mut self.vertex);
                        }
                        ui.label(if *form == Form::Divider {
                            "Line width"
                        } else {
                            "Outline width"
                        });
                        ui.add(Slider::new(border, 0.0..=12.));
                    }
                }
                anchor(ui, jump, Target::Opacity);
                section(ui, "APPEARANCE");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Rotation");
                    ui.add(
                        DragValue::new(&mut layer.rotation)
                            .range(-360.0..=360.)
                            .speed(0.5)
                            .suffix("°"),
                    );
                    if ui.small_button("Reset").clicked() {
                        layer.rotation = 0.;
                    }
                });
                ui.label("Opacity");
                let mut percent = layer.opacity as f32 / 2.55;
                if ui
                    .add(Slider::new(&mut percent, 0.0..=100.).suffix("%"))
                    .changed()
                {
                    layer.opacity = (percent * 2.55).round() as u8
                }
                anchor(ui, jump, Target::Align);
                section(ui, "ALIGN TO CARD");
                designer::align_controls(ui, layer, height);
                anchor(ui, jump, Target::Bounds);
                section(ui, "POSITION & SIZE");
                let [x, y, w, h] = &mut layer.bounds;
                let space = ui.available_width();
                let field = |ui: &mut Ui, label: &str, v: &mut f32, max: f32, min: f32| {
                    ui.horizontal(|ui| {
                        ui.add_sized([16., 26.], Label::new(RichText::new(label).weak()));
                        ui.add_sized(
                            [(ui.available_width() - 2.).max(35.), 26.],
                            DragValue::new(v).range(min..=max).max_decimals(1),
                        );
                    });
                };
                if space > 158. {
                    ui.columns(2, |cols| {
                        field(&mut cols[0], "X", x, (W - *w).max(0.), 0.);
                        field(&mut cols[1], "Y", y, (height - *h).max(0.), 0.);
                        field(&mut cols[0], "W", w, (W - *x).max(12.), 12.);
                        field(&mut cols[1], "H", h, (height - *y).max(12.), 12.);
                    });
                } else {
                    field(ui, "X", x, (W - *w).max(0.), 0.);
                    field(ui, "Y", y, (height - *h).max(0.), 0.);
                    field(ui, "W", w, (W - *x).max(12.), 12.);
                    field(ui, "H", h, (height - *y).max(12.), 12.);
                }
                ui.add_space(3.);
                let mut copy = false;
                let mut remove = false;
                ui.horizontal_wrapped(|ui| {
                    copy = ui.add(Icon::Copy.action("Duplicate")).clicked();
                    remove = ui
                        .add(Button::new((
                            Icon::Trash.atom(),
                            RichText::new("Delete").color(Color32::from_rgb(255, 158, 166)),
                        )))
                        .clicked()
                });
                if copy {
                    let mut new = layer.clone();
                    new.group = None;
                    new.name.push_str(" copy");
                    new.bounds = transform(new.bounds, [10., 10.], [0, 0], height);
                    self.add(new)
                }
                if remove {
                    self.vertex = None;
                    self.extra.clear();
                    self.state.template_mut().layers.remove(i);
                    self.state.check()
                }
                if !remove {
                    self.copy_layer_menu(ui);
                }
                if import {
                    self.import_layer_image(ui.ctx());
                }
                if library {
                    self.font_view = false;
                    self.panels[2] = true;
                    self.tab = Tab::Library
                }
            }
        }
        if self.state.deck().cards.is_empty() || self.state.preview.is_some() {
            return;
        }
        let back = self.state.back;
        anchor(ui, jump, Target::Face);
        section(
            ui,
            if back {
                "BACK TEMPLATE"
            } else {
                "FRONT TEMPLATE"
            },
        );
        let row = self.state.row();
        let d = &mut self.state.game.decks[self.state.deck];
        let faces = if back { &d.backs } else { &d.templates };
        picker::template(ui, ("face", back), d.cards[row].face_mut(back), faces);
        if self.tool != Tool::Card
            && ui
                .add(Icon::Card.action("Edit card data").truncate())
                .clicked()
        {
            self.tool = Tool::Card
        }
    }
    pub fn gallery(&mut self, ui: &mut Ui, large: bool) {
        let d = self.state.deck();
        let mut picked = None;
        let mut request = None;
        let h = if large && self.review {
            246. * self.output.grid_zoom
        } else {
            let base = if large {
                246.
            } else {
                (ui.available_height() - 11.).max(37.)
            };
            base * f32::from(self.preferences.thumbnail_percent.clamp(25, 200)) / 100.
        };
        let mut contents = |ui: &mut Ui| {
            for n in 0..d.cards.len() {
                let (r, res) =
                    ui.allocate_exact_size(vec2(h * W / d.height() + 8., h + 8.), Sense::click());
                if ui.is_rect_visible(r) {
                    paint::card(
                        ui.painter(),
                        r.shrink(4.),
                        d,
                        n,
                        self.state.back,
                        &self.state.textures,
                        None,
                    );
                }
                if res.hovered() || self.state.row() == n {
                    ui.painter()
                        .rect_stroke(r, 5., Stroke::new(2., PURPLE), StrokeKind::Inside);
                }
                if !self.review {
                    card_menu::menu(&res, n, &d.cards[n].id, d.cards.len(), &mut request);
                }
                if res.on_hover_text(&d.cards[n].name).clicked() {
                    picked = Some(n)
                }
            }
        };
        if large {
            let width = ui.available_width().max(h * W / d.height() + 8.);
            ScrollArea::both()
                .id_salt(("cards", self.review, d.id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal_wrapped(&mut contents);
                });
        } else {
            ScrollArea::new([true, self.preferences.thumbnail_percent > 100])
                .show(ui, |ui| ui.horizontal(&mut contents));
        }
        if let Some(request) = request {
            self.apply_card_request(request);
        }
        if let Some(n) = picked {
            self.state.rows[self.state.deck] = n;
            self.end_preview();
            self.review = false;
            self.state.check()
        }
    }
    pub fn bottom(&mut self, ui: &mut Ui) {
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            if self.full {
                self.deck_picker(ui, 175.);
                self.deck_size_link(ui);
                ui.separator();
            }
            for tab in [Tab::Cards, Tab::Spreadsheet, Tab::Library] {
                if ui
                    .add(
                        match tab {
                            Tab::Cards => Icon::Cards,
                            Tab::Spreadsheet => Icon::Table,
                            Tab::Library => Icon::Library,
                        }
                        .toggle(&format!("{tab:?}"), self.tab == tab),
                    )
                    .clicked()
                {
                    self.tab = tab;
                    if tab == Tab::Spreadsheet {
                        self.tool = Tool::Card
                    }
                }
            }
            if self.tab == Tab::Library && !self.font_view {
                self.library.browse.controls(ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.full
                    && Icon::Hide
                        .compact(ui, true, "Collapse bottom panel")
                        .clicked()
                {
                    self.panels[2] = false;
                }
                let (icon, hint) = if self.full {
                    (Icon::Restore, "Restore panel")
                } else {
                    (Icon::Expand, "Full screen")
                };
                if icon.compact(ui, true, hint).clicked() {
                    self.full = !self.full;
                }
                match self.tab {
                    Tab::Cards => guides::TEMPLATES,
                    Tab::Spreadsheet => guides::DATA,
                    Tab::Library if self.font_view => guides::FONTS,
                    Tab::Library => guides::IMAGES,
                }
                .button(ui);
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if self.tab != Tab::Library
                && ui
                    .add(Icon::Plus.action("Card").frame_when_inactive(false))
                    .clicked()
            {
                let d = &mut self.state.game.decks[self.state.deck];
                self.state.rows[self.state.deck] = d.cards.len();
                d.add_card();
                self.end_preview();
                self.tool = Tool::Card;
            }
            if self.tab == Tab::Cards {
                ui.separator();
                ui.add(
                    Slider::new(&mut self.preferences.thumbnail_percent, 25..=200)
                        .text("Thumbnail size")
                        .suffix("%"),
                );
                if ui.small_button("Reset").clicked() {
                    self.preferences.thumbnail_percent = 100;
                }
            }
            if self.tab == Tab::Spreadsheet {
                ui.separator();
                self.grid.toolbar(ui, self.state.deck());
                self.column_menu(ui);
                self.excel_menu(ui);
                ui.separator();
                ui.checkbox(&mut self.compact, "Compact")
                    .on_hover_text("Edit images and templates by exact name or #ID");
            }
            if self.tab == Tab::Library {
                ui.selectable_value(&mut self.font_view, false, "Images");
                ui.selectable_value(&mut self.font_view, true, "Fonts");
                self.library_toolbar(ui);
                ui.separator();
                if ui
                    .add(Icon::Upload.action(if self.font_view {
                        "Import fonts…"
                    } else {
                        "Import images…"
                    }))
                    .clicked()
                {
                    self.import(ui.ctx())
                }
                if !self.font_view {
                    if ui
                        .add_enabled(!self.state.sources.is_empty(), Button::new("Reload"))
                        .on_hover_text("Refresh all images linked during this session")
                        .clicked()
                    {
                        self.refresh_images(ui.ctx());
                    }
                    ui.weak(
                        if self.tool == Tool::Object
                            && matches!(
                                self.state
                                    .layers()
                                    .get(self.state.selected)
                                    .map(|l| &l.kind),
                                Some(Kind::Image { .. })
                            )
                        {
                            "Apply to template image"
                        } else {
                            "Set card artwork"
                        },
                    );
                }
            }
        });
        ui.add_space(4.);
        match self.tab {
            Tab::Cards => self.gallery(ui, self.full),
            Tab::Library if self.font_view => self.font_library(ui),
            Tab::Library => {
                let h = if self.full {
                    155.
                } else {
                    (ui.available_height() - 38.).clamp(50., 145.)
                };
                let mut pick = None;
                let card = self.state.deck().cards.get(self.state.row());
                let selected = match self
                    .state
                    .layers()
                    .get(self.state.selected)
                    .map(|l| &l.kind)
                {
                    Some(Kind::Image {
                        asset: Some(id), ..
                    }) if self.tool == Tool::Object => Some(*id),
                    Some(Kind::Image {
                        field: Some(field), ..
                    }) if self.tool == Tool::Object => card.and_then(|c| match c.data.get(field) {
                        Some(Cell::Image(id)) => *id,
                        _ => None,
                    }),
                    _ => card.map(|c| c.art),
                };
                let names = self.names();
                let ids: Vec<_> = names
                    .iter()
                    .filter(|(id, n)| self.matches_image(**id, n))
                    .map(|(&i, _)| i)
                    .collect();
                let mut area = ScrollArea::vertical()
                    .id_salt(("images", self.full))
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysVisible);
                if let Some(offset) = self.library.browse.prepare(&ids) {
                    area = area.vertical_scroll_offset(offset);
                }
                ui.spacing_mut().scroll.floating = false;
                let spacing = ui.spacing().item_spacing;
                let width = (h * 1.32).max(155.);
                let cols = (((ui.available_width() - ui.spacing().scroll.allocated_width()
                    + spacing.x)
                    / (width + spacing.x))
                    .floor() as usize)
                    .max(1);
                let row_height = h + 32.;
                let result =
                    area.show_rows(ui, row_height, ids.len().div_ceil(cols), |ui, rows| {
                        for row in rows {
                            ui.horizontal(|ui| {
                                ui.set_height(row_height);
                                for &i in &ids[row * cols..((row + 1) * cols).min(ids.len())] {
                                    let n = &names[&i];
                                    ui.push_id(i, |ui| {
                                        ui.vertical(|ui| {
                                            ui.set_width(width);
                                            let (r, response) = ui.allocate_exact_size(
                                                vec2(width, h),
                                                Sense::click_and_drag(),
                                            );
                                            if ui.is_rect_visible(r) {
                                                let bounds = if let Some(texture) =
                                                    self.state.textures.get(&i)
                                                {
                                                    let aspect = texture.aspect_ratio();
                                                    let height = r.height().min(r.width() / aspect);
                                                    ui.painter().rect_filled(
                                                        r,
                                                        3.,
                                                        ui.visuals().extreme_bg_color,
                                                    );
                                                    Rect::from_center_size(
                                                        r.center(),
                                                        vec2(height * aspect, height),
                                                    )
                                                } else {
                                                    r
                                                };
                                                paint::artwork(
                                                    ui.painter(),
                                                    bounds,
                                                    i,
                                                    &self.state.textures,
                                                );
                                                if Some(i) == selected {
                                                    ui.painter().rect_stroke(
                                                        r,
                                                        3.,
                                                        Stroke::new(3., PURPLE),
                                                        StrokeKind::Inside,
                                                    );
                                                }
                                            }
                                            response.dnd_set_drag_payload(AssetDrop(i));
                                            let response = response.on_hover_text(n);
                                            if i >= ART.len() {
                                                response.context_menu(|ui| {
                                                    ui.set_max_width(260.);
                                                    self.image_actions(ui, i);
                                                });
                                            }
                                            if response.clicked() {
                                                pick = Some(i)
                                            }
                                            ui.horizontal(|ui| {
                                                let count = self.state.game.asset_uses(i);
                                                let label = if count == 1 {
                                                    "1 use".to_owned()
                                                } else {
                                                    format!("{count} uses")
                                                };
                                                if ui.small_button(label).clicked() {
                                                    self.library.image_uses(i);
                                                }
                                                if i >= ART.len() {
                                                    if Icon::Trash.compact(ui, count == 0, "Remove from library")
                                                        .on_disabled_hover_text("Click the use count to find references. Unlink them first.")
                                                        .clicked() {
                                                        self.remove_library_image(i);
                                                    }
                                                    ui.menu_button("…", |ui| {
                                                        ui.set_max_width(260.);
                                                        self.image_actions(ui, i);
                                                    });
                                                }
                                                ui.add(Label::new(n).truncate()).on_hover_text(n);
                                            });
                                        });
                                    });
                                }
                            });
                        }
                        if ids.is_empty() {
                            ui.weak("No matching images. Clear the search or change the filters.");
                        }
                    });
                if self.library.browse.record(
                    result.state.clamped_offset().y,
                    result.inner_rect.height(),
                    result.content_size.y,
                    row_height + spacing.y,
                    cols,
                ) {
                    ui.ctx().request_repaint();
                }
                if let Some(i) = pick {
                    self.set_image(i)
                }
            }
            Tab::Spreadsheet => {
                let names = self.names();
                self.spreadsheet(ui, &names);
            }
        }
    }
    fn deck_settings(
        &mut self,
        ui: &mut Ui,
        names: &BTreeMap<usize, String>,
        jump: Option<Target>,
    ) {
        let di = self.state.deck;
        let row = self.state.row();
        let d = &mut self.state.game.decks[di];
        if let Some(c) = d.cards.get_mut(row) {
            anchor(ui, jump, Target::Name);
            ui.label("Name");
            ui.text_edit_singleline(&mut c.name);
            anchor(ui, jump, Target::Copies);
            ui.horizontal(|ui| {
                ui.label("Copies");
                ui.add(DragValue::new(&mut c.count).range(1..=u32::MAX));
            });
            anchor(ui, jump, Target::Effect);
            ui.label("Effect");
            ui.text_edit_multiline(&mut c.effect);
            anchor(ui, jump, Target::Art);
            ui.label("Artwork");
            picker::Images {
                names,
                textures: &self.state.textures,
            }
            .card(ui, c, &d.fields, row, jump);
        } else if ui.button("Add first card").clicked() {
            d.add_card();
        }
        anchor(ui, jump, Target::Fields);
        section(ui, "CUSTOM FIELDS");
        ui.add(TextEdit::singleline(&mut self.field_name).hint_text("Field name"));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.field_image, false, "Text");
            ui.selectable_value(&mut self.field_image, true, "Image");
            if ui.button("Add field").clicked() {
                if d.add_field(&self.field_name, self.field_image) {
                    self.field_name.clear();
                } else {
                    self.status = "Choose a unique field name".into();
                }
            }
        });
        anchor(ui, jump, Target::Deck);
        section(ui, "DECK SETTINGS");
        ui.label("Deck name");
        ui.text_edit_singleline(&mut d.name);
        anchor(ui, jump, Target::Size);
        ui.label("Card size (mm)");
        let mut size = d.size_mm;
        ui.menu_button("Size presets", |ui| {
            for (label, mm) in [
                ("Poker", [63.5, 88.9]),
                ("Bridge", [57.15, 88.9]),
                ("Mini", [44.45, 63.5]),
                ("Jumbo", [88.9, 127.]),
                ("Tarot", [70., 120.]),
                ("Square", [76.2, 76.2]),
            ] {
                if ui.button(label).clicked() {
                    size = mm;
                    ui.close();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut size[0])
                    .prefix("W ")
                    .speed(0.1)
                    .range(10.0..=500.),
            );
            ui.add(
                DragValue::new(&mut size[1])
                    .prefix("H ")
                    .speed(0.1)
                    .range(10.0..=500.),
            );
        });
        if size != d.size_mm {
            if W * size[1] / size[0] >= 12. {
                d.resize(size)
            } else {
                self.status = "Card too wide for the minimum layer height".into();
            }
        }
        anchor(ui, jump, Target::Print);
        ui.horizontal_wrapped(|ui| {
            ui.label("Paper");
            ui.selectable_value(&mut d.paper, Paper::Letter, "Letter");
            ui.selectable_value(&mut d.paper, Paper::A4, "A4");
        });
        ui.checkbox(&mut d.cut_guides, "Print cut guides");
        anchor(ui, jump, Target::Defaults);
        ui.label("Default front");
        picker::template(ui, "default_front", &mut d.default_front, &d.templates);
        ui.label("Default back");
        picker::template(ui, "default_back", &mut d.default_back, &d.backs);
        if self.state.game.decks.len() > 1 {
            ui.menu_button("Delete deck…", |ui| {
                ui.label("Remove this deck and its cards?");
                if ui.button("Remove deck").clicked() {
                    self.state.game.decks.remove(di);
                    self.state.rows.remove(di);
                    self.column_edit = None;
                    self.state.deck = di.saturating_sub(1);
                    self.end_preview();
                    self.state.check();
                    ui.close();
                }
            });
        }
    }
}
pub fn pick_face(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut usize,
    faces: &[Template],
) {
    ComboBox::from_id_salt(id)
        .selected_text(&faces.iter().find(|t| t.id == *value).unwrap().name)
        .width(ui.available_width().max(55.))
        .truncate()
        .show_ui(ui, |ui| {
            for t in faces {
                ui.selectable_value(value, t.id, &t.name);
            }
        });
}
#[cfg(test)]
mod layer_tests {
    use super::*;
    fn frame(app: &mut Studio, ctx: &Context, width: f32, pos: Pos2, pressed: Option<bool>) {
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
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.))),
                events,
                ..Default::default()
            },
            |ui| app.project_contents(ui),
        );
        out.textures_delta.clear();
    }
    #[test]
    fn cards_scale_with_panel_height_and_thumbnail_setting() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let before = app.state.clone();
        let mut height = |panel, percent| {
            app.preferences.thumbnail_percent = percent;
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., panel))),
                    ..Default::default()
                },
                |ui| app.gallery(ui, false),
            );
            out.textures_delta.clear();
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    epaint::Shape::Rect(r) if r.stroke.color == PURPLE => {
                        Some(r.rect.height() - 8.)
                    }
                    _ => None,
                })
                .expect("selected card outline")
        };
        let fit = height(400., 100);
        assert!(fit > 350.);
        assert!(height(300., 100) < fit);
        assert!((height(400., 50) - fit * 0.5).abs() < 1.);
        assert!((height(400., 150) - fit * 1.5).abs() < 1.);
        assert!(app.state.same_document(&before));
    }

    #[test]
    fn layer_actions_are_independent_of_selection_and_each_other() {
        for width in [146., 222., 320.] {
            let ctx = Context::default();
            setup(&ctx);
            let mut app = Studio::new();
            app.select_layer(0, false);
            app.select_layer(1, true);
            let top = app.state.layers().len() - 1;
            let before = app.state.clone();
            let members = app.members();
            for (offset, hidden, locked) in [
                (40., true, false),
                (14., true, true),
                (40., false, true),
                (14., false, false),
            ] {
                for pressed in [None, Some(true), Some(false)] {
                    frame(&mut app, &ctx, width, pos2(width - offset, 48.), pressed);
                }
                let layer = &app.state.layers()[top];
                assert_eq!((layer.hidden, layer.locked), (hidden, locked));
                assert_eq!(app.state.selected, before.selected);
                assert_eq!(app.members(), members);
            }
            assert!(app.state.same_document(&before));
        }
    }
    #[test]
    fn context_menu_moves_the_clicked_layer_to_the_back() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let top = app.state.layers().last().unwrap().clone();
        let mut pos = pos2(52., 48.);
        for step in 0..8 {
            let mut events = vec![Event::PointerMoved(pos)];
            if matches!(step, 1 | 2 | 6 | 7) {
                events.push(Event::PointerButton {
                    pos,
                    pressed: matches!(step, 1 | 6),
                    button: if step < 3 {
                        PointerButton::Secondary
                    } else {
                        PointerButton::Primary
                    },
                    modifiers: Modifiers::NONE,
                });
            }
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300., 600.))),
                    events,
                    ..Default::default()
                },
                |ui| app.project_contents(ui),
            );
            out.textures_delta.clear();
            if step == 4 {
                pos = out
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        epaint::Shape::Text(t) if t.galley.text() == "Send to back" => {
                            Some(t.pos + vec2(10., 6.))
                        }
                        _ => None,
                    })
                    .expect("opened layer menu");
            }
        }
        assert!(app.state.layers()[0] == top);
        assert_eq!(app.state.selected, 0);
    }
    #[test]
    fn dragging_unlocked_layers_works_across_action_slots() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let top = app.state.layers().len() - 1;
        for locked in [true, false] {
            app.state.template_mut().layers[top].locked = locked;
            let before = app.state.layers().to_vec();
            for (x, y, button) in [
                (55., 48., None),
                (55., 48., Some(true)),
                (55., 58., None),
                (182., 84., None),
                (182., 84., Some(false)),
            ] {
                frame(&mut app, &ctx, 222., pos2(x, y), button);
            }
            let mut expected = before;
            if !locked {
                expected.swap(top, top - 1);
            }
            assert!(app.state.layers() == expected, "locked={locked}");
        }
    }
}
