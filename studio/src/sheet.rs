use super::*;
const CORE: [(&str, u16); 7] = [
    ("ID", 80),
    ("Name", 144),
    ("Copies", 76),
    ("Effect", 220),
    ("Front", 135),
    ("Back", 135),
    ("Artwork", 155),
];

const HEADER: f32 = 30.;
const MAX_WIDTH: f32 = 650.;

impl Deck {
    pub(super) fn sheet_columns(&self) -> Vec<(String, String, u16)> {
        let mut columns: Vec<_> = CORE
            .iter()
            .map(|&(n, w)| (n.to_string(), n.to_string(), w))
            .collect();
        columns.extend(
            self.fields
                .iter()
                .map(|f| (format!("field-{}", f.id), f.name.clone(), 155)),
        );
        columns
    }

    fn fit_width(
        &self,
        ui: &Ui,
        index: usize,
        title: &str,
        images: &BTreeMap<usize, String>,
        compact: bool,
    ) -> u16 {
        let measure = |text: &str, font: FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
                .size()
                .x
        };
        let mut width = (measure(title, studio_font(13., true)) + 24.).max(60.);
        let text = |value: &str| {
            if value.len() > 2048 {
                return MAX_WIDTH;
            }
            measure(value, studio_font(14., false))
        };
        let image = |id: Option<usize>| {
            let label = id
                .and_then(|i| images.get(&i))
                .map_or("None", String::as_str);
            text(label)
                + if compact {
                    20.
                } else if id.is_some() {
                    78.
                } else {
                    50.
                }
        };
        for c in &self.cards {
            let value = match index {
                0 => text(&c.id) + 24.,
                1 => text(&c.name) + 20.,
                2 => {
                    measure(
                        &c.count.to_string(),
                        TextStyle::Monospace.resolve(ui.style()),
                    ) + 32.
                }
                3 => text(&c.effect) + 20.,
                4 | 5 => {
                    let back = index == 5;
                    let name = &self
                        .faces(back)
                        .iter()
                        .find(|f| f.id == c.face(back))
                        .unwrap()
                        .name;
                    text(name) + if compact { 20. } else { 50. }
                }
                6 => image(Some(c.art)),
                _ => match &c.data[&self.fields[index - CORE.len()].id] {
                    Cell::Text(v) => text(v) + 20.,
                    Cell::Image(id) => image(*id),
                },
            };
            width = width.max(value);
            if width >= MAX_WIDTH {
                break;
            }
        }
        width.ceil().min(MAX_WIDTH) as u16
    }

    fn default_id_width(&self, ui: &Ui, names: &BTreeMap<usize, String>) -> u16 {
        // Cache measurements across frames, but invalidate on imports and ID edits.
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        for card in &self.cards {
            card.id.hash(&mut hash);
        }
        let fingerprint = hash.finish();
        let id = ui.make_persistent_id(("default ID width", self.id));
        if let Some((previous, width)) = ui.data(|data| data.get_temp::<(u64, u16)>(id))
            && previous == fingerprint
        {
            return width;
        }
        let width = self
            .fit_width(ui, 0, "ID", names, false)
            .clamp(CORE[0].1, 240);
        ui.data_mut(|data| data.insert_temp(id, (fingerprint, width)));
        width
    }

    fn field_usage(&self, id: usize) -> (usize, usize) {
        let cells = self
            .cards
            .iter()
            .filter(|c| match c.data.get(&id) {
                Some(Cell::Text(s)) => !s.is_empty(),
                Some(Cell::Image(Some(_))) => true,
                _ => false,
            })
            .count();
        let layers = self
            .templates
            .iter()
            .chain(&self.backs)
            .flat_map(|t| &t.layers)
            .filter(|l| {
                l.uses_rule(id)
                    || l.visibility
                        .as_ref()
                        .is_some_and(|v| v.source == Binding::Field(id))
                    || match l.kind {
                        Kind::Text {
                            field: Binding::Field(i),
                            ..
                        }
                        | Kind::Image { field: Some(i), .. } => i == id,
                        _ => false,
                    }
            })
            .count();
        (cells, layers)
    }
    pub(crate) fn remove_field(&mut self, id: usize) {
        self.fields.retain(|f| f.id != id);
        self.widths.remove(&format!("field-{id}"));
        for card in &mut self.cards {
            card.data.remove(&id);
        }
        for t in self.templates.iter_mut().chain(&mut self.backs) {
            for l in &mut t.layers {
                if l.visibility
                    .as_ref()
                    .is_some_and(|v| v.source == Binding::Field(id))
                {
                    l.visibility = None;
                }
                if l.uses_rule(id) {
                    l.rule = None;
                }
                match &mut l.kind {
                    Kind::Text { field, value, .. } if *field == Binding::Field(id) => {
                        *field = Binding::Custom;
                        value.clear();
                    }
                    Kind::Image { field, .. } if *field == Some(id) => *field = None,
                    _ => {}
                }
            }
        }
    }
}
impl Studio {
    pub fn column_menu(&mut self, ui: &mut Ui) {
        if ui
            .add_enabled(
                !self.grid.transformed() && !self.grid.range && !self.state.deck().cards.is_empty(),
                Button::new("Fill…"),
            )
            .on_hover_text("Copy a cell to a range of rows")
            .clicked()
        {
            self.fill = Some(Fill {
                source: self.state.row() + 1,
                start: 1,
                end: self.state.deck().cards.len(),
                column: 2,
            });
        }
        if ui
            .button("Fit all")
            .on_hover_text("Fit every column to its header and all cards in this deck")
            .clicked()
        {
            let names = self.names();
            let deck = &mut self.state.game.decks[self.state.deck];
            for (i, (key, title, _)) in deck.sheet_columns().into_iter().enumerate() {
                let width = deck.fit_width(ui, i, &title, &names, self.compact);
                deck.widths.insert(key, width);
            }
        }
        if ui.button("Columns…").clicked() {
            self.columns_open = true;
            self.column_edit = None;
        }
    }
    pub fn columns_dialog(&mut self, ctx: &Context) {
        let mut open = true;
        let mut window = Window::new("Spreadsheet columns").open(&mut open);
        window = window.default_width(430.).resizable(true);
        window.show(ctx, |ui| {
            self.column_controls(ui);
        });
        self.columns_open = open;
    }
    fn column_controls(&mut self, ui: &mut Ui) {
        let d = &mut self.state.game.decks[self.state.deck];
        ui.strong(&d.name);
        ui.label("Custom fields");
        let mut delete = None;
        let mut swap = None;
        ScrollArea::vertical().max_height(290.).show(ui, |ui| {
            for (index, f) in d.fields.iter().enumerate() {
                ui.push_id(f.id, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if Icon::Up.compact(ui, index > 0, "Move left").clicked() {
                            swap = Some((index, index - 1));
                        }
                        if Icon::Down
                            .compact(ui, index + 1 < d.fields.len(), "Move right")
                            .clicked()
                        {
                            swap = Some((index, index + 1));
                        }
                        ui.label(&f.name);
                        ui.weak(if f.image { "Image" } else { "Text" });
                        if ui.small_button("Rename").clicked() {
                            self.column_edit = Some((f.id, f.name.clone()));
                        }
                        ui.menu_button("Remove…", |ui| {
                            ui.set_max_width(250.);
                            let (values, layers) = d.field_usage(f.id);
                            ui.strong(format!("Remove “{}”?", f.name));
                            ui.label(format!("Clears {values} filled cells."));
                            ui.label(format!("Disconnects {layers} layers across both faces."));
                            let warning = if f.image {
                                "Linked layers will use card artwork."
                            } else {
                                "Linked layers will become empty static text."
                            };
                            ui.weak(warning);
                            if ui.button("Remove column").clicked() {
                                delete = Some(f.id);
                                ui.close();
                            }
                        });
                    });
                });
            }
        });
        if let Some(id) = delete {
            d.remove_field(id);
            self.column_edit = None;
        }
        if let Some((a, b)) = swap {
            d.fields.swap(a, b);
        }
        if let Some((id, name)) = &mut self.column_edit {
            ui.text_edit_singleline(name);
            let valid = d.field_name_available(name, Some(*id));
            if ui.add_enabled(valid, Button::new("Save name")).clicked() {
                if let Some(f) = d.fields.iter_mut().find(|f| f.id == *id) {
                    f.name = name.trim().to_owned();
                }
                self.column_edit = None;
            } else if !valid {
                ui.weak("Choose a unique field name.");
            }
        }
        ui.separator();
        ui.add(TextEdit::singleline(&mut self.field_name).hint_text("New column name"));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.field_image, false, "Text");
            ui.selectable_value(&mut self.field_image, true, "Image");
            let valid = d.field_name_available(&self.field_name, None);
            if ui.add_enabled(valid, Button::new("Add column")).clicked() {
                d.add_field(&self.field_name, self.field_image);
                self.field_name.clear();
            }
            if !valid && !self.field_name.trim().is_empty() {
                ui.weak("Choose a unique field name.");
            }
        });
        ui.separator();
        ui.weak("Drag a divider to resize or double-click to fit. Fit all measures every card in this deck.");
        if ui.button("Reset widths").clicked() {
            d.widths.clear();
        }
    }
    pub fn spreadsheet(&mut self, ui: &mut Ui, names: &BTreeMap<usize, String>) {
        self.sheet_grid(ui, names, ScrollArea::both());
    }
    fn sheet_grid(&mut self, ui: &mut Ui, names: &BTreeMap<usize, String>, scroll: ScrollArea) {
        let di = self.state.deck;
        let d = &mut self.state.game.decks[di];
        let mut request = None;
        let len = d.cards.len();
        let row = &mut self.state.rows[di];
        let compact = self.compact;
        let images = ImageCells {
            names,
            textures: &self.state.textures,
            sources: &self.state.sources,
            compact,
        };
        self.grid.sync(d);
        let rows = self.grid.order(d, names);
        let focus = self
            .grid
            .controls(ui, d, names, &rows, row, &mut self.status);
        let columns = d.sheet_columns();
        let widths: Vec<_> = columns
            .iter()
            .map(|(k, _, w)| {
                d.widths.get(k).copied().unwrap_or_else(|| {
                    if k == "ID" {
                        d.default_id_width(ui, names)
                    } else {
                        *w
                    }
                }) as f32
            })
            .collect();
        let total = widths.iter().sum::<f32>();
        let height = if compact { 24. } else { 34. };
        scroll
            .id_salt(("sheet", d.id))
            .show_viewport(ui, |ui, viewport| {
                let origin = ui.max_rect().min;
                ui.set_min_size(vec2(total + 5., HEADER + height * rows.len() as f32));
                self.grid
                    .scroll_to_selection(ui, origin, &widths, height, HEADER);
                let pinned = origin + viewport.min.to_vec2();
                let boundary = pinned.x + widths[0];
                let mut left = origin.x;
                for (j, ((key, name, _), &width)) in columns.iter().zip(&widths).enumerate() {
                    let x = if j == 0 { pinned.x } else { left };
                    left += width;
                    let r = Rect::from_min_size(pos2(x, pinned.y), vec2(width, HEADER));
                    if j > 0 && r.right() <= boundary {
                        continue;
                    }
                    let mut clip = ui.clip_rect();
                    if j > 0 {
                        clip.min.x = clip.min.x.max(boundary);
                    }
                    self.grid
                        .header(ui, j, clip.intersect(r.shrink2(vec2(5., 0.))), name);
                    if j > 0 && r.right() < boundary + 10. {
                        continue;
                    }
                    let grip = Rect::from_center_size(r.right_center(), vec2(10., HEADER));
                    let res = ui
                        .interact(
                            grip,
                            ui.scope_id().with(("width", key)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_cursor(CursorIcon::ResizeHorizontal)
                        .on_hover_text(format!("{name} · Drag to resize or double-click to fit"));
                    let active = res.hovered() || res.dragged();
                    ui.painter().rect_filled(
                        Rect::from_center_size(
                            r.right_center(),
                            vec2(if active { 4. } else { 3. }, 18.),
                        ),
                        1.,
                        if active {
                            PURPLE
                        } else {
                            Color32::from_rgb(91, 98, 118)
                        },
                    );
                    if res.double_clicked() {
                        let fitted = d.fit_width(ui, j, name, names, compact);
                        d.widths.insert(key.clone(), fitted);
                        ui.ctx().request_repaint();
                    } else if res.dragged()
                        && let Some(pos) = res.interact_pointer_pos()
                    {
                        d.widths.insert(
                            key.clone(),
                            (pos.x - x).clamp(60., MAX_WIDTH).round() as u16,
                        );
                    }
                }
                let top = pinned.y + HEADER;
                let mut clip = ui.clip_rect();
                clip.min.y = clip.min.y.max(top);
                ui.set_clip_rect(clip);
                let first = (viewport.min.y / height).floor() as usize;
                let end = ((viewport.max.y - HEADER) / height).ceil() as usize;
                for (visible, &n) in rows.iter().enumerate().take(end).skip(first) {
                    let r = Rect::from_min_size(
                        origin + vec2(0., HEADER + height * visible as f32),
                        vec2(total, height),
                    );
                    if *row == n || visible % 2 == 1 {
                        ui.painter().rect_filled(
                            r,
                            0.,
                            if *row == n {
                                Color32::from_rgb(54, 48, 78)
                            } else {
                                Color32::from_gray(40)
                            },
                        );
                    }
                    let mut left = r.left();
                    for (j, &w) in widths.iter().enumerate() {
                        if j > 0 && compact && left > boundary {
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    pos2(left - 1., r.top() + 2.),
                                    vec2(2., height - 4.),
                                ),
                                0.,
                                ui.visuals().window_stroke.color,
                            );
                        }
                        let mut cell_clip = clip;
                        if j > 0 {
                            cell_clip.min.x = cell_clip.min.x.max(boundary);
                        }
                        let x = if j == 0 { pinned.x } else { left };
                        let cell = Rect::from_min_size(pos2(x, r.top()), vec2(w, height))
                            .shrink2(vec2(3., 1.));
                        left += w;
                        if !cell_clip.intersects(cell) {
                            continue;
                        }
                        let mut u = ui.new_child(
                            UiBuilder::new()
                                .id_salt((&d.cards[n].id, &columns[j].0))
                                .max_rect(cell)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        u.set_clip_rect(cell_clip.intersect(cell));
                        if compact {
                            u.spacing_mut().interact_size.y = cell.height();
                            u.spacing_mut().button_padding.y = 1.;
                        }
                        let ui = &mut u;
                        ui.spacing_mut().item_spacing.x = 3.;
                        if self.grid.range {
                            let text = grid::value(d, n, j, names);
                            let response = self.grid.range_cell(ui, focus, [visible, j], &text);
                            if response.clicked() || response.drag_started() {
                                *row = n;
                            }
                            if j == 0 {
                                card_menu::menu(&response, n, &d.cards[n].id, len, &mut request);
                            }
                            continue;
                        }
                        let c = &mut d.cards[n];
                        let edit = |ui: &mut Ui, text: &mut String| {
                            let field =
                                TextEdit::singleline(text).desired_width(ui.available_width());
                            let response = ui.add(if compact {
                                field.frame(Frame::NONE)
                            } else {
                                field
                            });
                            if response.hovered() && !response.has_focus() && !text.is_empty() {
                                response.on_hover_text(text.as_str());
                                false
                            } else {
                                response.has_focus()
                            }
                        };
                        let active = match j {
                            0 => {
                                let response = ui
                                    .interact(
                                        cell,
                                        ui.scope_id().with("select row"),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if response.hovered() {
                                    ui.painter().rect_filled(
                                        cell,
                                        3.,
                                        ui.visuals().widgets.hovered.bg_fill,
                                    );
                                }
                                let color = if *row == n {
                                    Color32::from_rgb(221, 208, 255)
                                } else {
                                    Color32::from_rgb(190, 198, 221)
                                };
                                ui.add_space(5.);
                                ui.add(
                                    Label::new(RichText::new(&c.id).color(color))
                                        .selectable(false)
                                        .truncate()
                                        .sense(Sense::hover()),
                                );
                                card_menu::menu(&response, n, &c.id, len, &mut request);
                                response
                                    .on_hover_text(format!(
                                        "{} · Right-click for card actions",
                                        c.id
                                    ))
                                    .clicked()
                            }
                            1 => edit(ui, &mut c.name),
                            2 => ui
                                .add(DragValue::new(&mut c.count).range(1..=u32::MAX))
                                .changed(),
                            3 => edit(ui, &mut c.effect),
                            4 | 5 => {
                                let face = c.face_mut(j == 5);
                                let old = *face;
                                let options = if j == 5 { &d.backs } else { &d.templates };
                                if compact {
                                    let mut choice = Some(old);
                                    raw_choice(
                                        ui,
                                        &mut choice,
                                        false,
                                        options.iter().map(|t| (t.id, t.name.as_str())),
                                    );
                                    *face = choice.unwrap_or(old);
                                } else {
                                    panels::pick_face(ui, ("style", n, j), face, options);
                                }
                                *face != old
                            }
                            6 => {
                                let mut value = Some(c.art);
                                let changed = images.show(ui, &mut value, false);
                                c.art = value.unwrap_or(c.art);
                                changed
                            }
                            _ => match c.data.get_mut(&d.fields[j - 7].id).unwrap() {
                                Cell::Text(text) => edit(ui, text),
                                Cell::Image(value) => images.show(ui, value, true),
                            },
                        };
                        if active {
                            *row = n;
                        }
                    }
                }
                ui.painter().vline(
                    boundary,
                    top..=clip.bottom().max(top),
                    ui.visuals().window_stroke,
                );
            });
        if let Some(request) = request {
            self.apply_card_request(request);
        }
    }
}
// A partial or invalid edit never becomes a dangling asset or template reference.
fn raw_choice<'a>(
    ui: &mut Ui,
    value: &mut Option<usize>,
    optional: bool,
    options: impl Iterator<Item = (usize, &'a str)> + Clone,
) -> bool {
    let key = ui.scope_id().with("raw");
    let mut draft = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| {
        options
            .clone()
            .find(|(id, _)| Some(*id) == *value)
            .map_or_else(String::new, |(_, s)| s.to_owned())
    });
    let response = ui.add(
        TextEdit::singleline(&mut draft)
            .id(key)
            .frame(Frame::NONE)
            .desired_width(ui.available_width()),
    );
    let mut candidate = None;
    let mut matches = options.filter(|(id, name)| {
        *name == draft
            || draft
                .strip_prefix('#')
                .and_then(|s| s.parse::<usize>().ok())
                == Some(*id)
    });
    if let Some((id, _)) = matches.next()
        && matches.next().is_none()
    {
        candidate = Some(id);
    }
    let valid = candidate.is_some() || (optional && draft.is_empty());
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, draft.clone()));
        if !valid {
            ui.painter().hline(
                response.rect.x_range(),
                response.rect.bottom(),
                Stroke::new(1., Color32::LIGHT_RED),
            );
        }
    } else {
        ui.data_mut(|d| d.remove::<String>(key));
        if response.lost_focus() && valid && !ui.input(|i| i.key_pressed(Key::Escape)) {
            *value = candidate;
        }
    }
    let active = response.has_focus() || response.lost_focus();
    response.on_hover_text(
        "Enter the exact name or #ID. Press Enter to apply. Unmatched values revert.",
    );
    active
}
struct ImageCells<'a> {
    names: &'a BTreeMap<usize, String>,
    textures: &'a BTreeMap<usize, TextureHandle>,
    sources: &'a BTreeMap<usize, PathBuf>,
    compact: bool,
}
impl ImageCells<'_> {
    fn show(&self, ui: &mut Ui, value: &mut Option<usize>, optional: bool) -> bool {
        let old = *value;
        if self.compact {
            return raw_choice(
                ui,
                value,
                optional,
                self.names.iter().map(|(&id, name)| (id, name.as_str())),
            );
        }
        if ui.available_width() > 85.
            && let Some(id) = old
        {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(25.), Sense::hover());
            paint::artwork(ui.painter(), rect, id, self.textures);
        }
        let label = old.map_or("None", |id| self.names[&id].as_str());
        let response = ComboBox::from_id_salt("image")
            .width(ui.available_width())
            .truncate()
            .selected_text(label)
            .show_ui(ui, |ui| {
                if optional {
                    ui.selectable_value(value, None, "None");
                }
                for (&id, name) in self.names {
                    ui.selectable_value(value, Some(id), name);
                }
            })
            .response;
        if let Some(id) = old {
            response.on_hover_text(self.sources.get(&id).map_or_else(
                || {
                    format!(
                        "{} · {label}",
                        if id < ART.len() {
                            "Built in"
                        } else {
                            "Embedded"
                        }
                    )
                },
                |p| p.display().to_string(),
            ));
        }
        old != *value
    }
}

pub struct Fill {
    source: usize,
    start: usize,
    end: usize,
    column: usize,
}
impl Fill {
    fn apply(&self, d: &mut Deck) {
        let source = d.cards[self.source - 1].clone();
        for c in &mut d.cards[self.start - 1..self.end] {
            match self.column {
                1 => c.name.clone_from(&source.name),
                2 => c.count = source.count,
                3 => c.effect.clone_from(&source.effect),
                4 => c.template = source.template,
                5 => c.back = source.back,
                6 => c.art = source.art,
                i => {
                    let id = d.fields[i - CORE.len()].id;
                    c.data.insert(id, source.data[&id].clone());
                }
            }
        }
    }
}
impl Studio {
    pub fn fill_dialog(&mut self, ctx: &Context) {
        let Some(mut fill) = self.fill.take() else {
            return;
        };
        let d = self.state.deck().clone();
        let n = d.cards.len();
        if n == 0 {
            return;
        }
        let mut keep = true;
        Modal::new(Id::unique("fill range")).show(ctx, |ui| {
            ui.heading("Fill a column");
            let labels: Vec<_> = CORE
                .iter()
                .map(|c| c.0)
                .chain(d.fields.iter().map(|f| f.name.as_str()))
                .collect();
            ComboBox::from_id_salt("fill field")
                .selected_text(labels[fill.column])
                .show_ui(ui, |ui| {
                    for (i, &name) in labels.iter().enumerate().skip(1) {
                        ui.selectable_value(&mut fill.column, i, name);
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Copy from row");
                ui.add(DragValue::new(&mut fill.source).range(1..=n));
                ui.label(&d.cards[fill.source - 1].name);
            });
            ui.horizontal(|ui| {
                ui.label("Replace rows");
                ui.add(DragValue::new(&mut fill.start).range(1..=n));
                ui.label("through");
                ui.add(DragValue::new(&mut fill.end).range(fill.start..=n));
            });
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    keep = false;
                }
                if ui
                    .button(format!(
                        "Fill {} rows",
                        fill.end.saturating_sub(fill.start) + 1
                    ))
                    .clicked()
                {
                    fill.apply(&mut self.state.game.decks[self.state.deck]);
                    self.end_preview();
                    keep = false;
                }
            });
        });
        if keep {
            self.fill = Some(fill);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_drag_resizes_only_one_column_and_stops_on_release() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        app.state.game.decks[0].widths.insert("ID".into(), 80);
        let mut frame = |x: f32, button: Option<bool>| {
            let pos = pos2(x, 14.);
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = button {
                events.push(Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 560.))),
                    ..Default::default()
                },
                |ui| {
                    let names = ART
                        .iter()
                        .enumerate()
                        .map(|(i, s)| (i, s.to_string()))
                        .collect();
                    app.spreadsheet(ui, &names);
                },
            );
            output.textures_delta.clear();
            app.state.deck().widths.clone()
        };
        frame(224., None);
        frame(224., Some(true));
        frame(284., None);
        let saved = frame(284., Some(false));
        assert_eq!(saved.len(), 2);
        assert_eq!(saved["Name"], 204);
        assert_eq!(frame(410., None), saved);
    }
    fn pointer_frame(ctx: &Context, app: &mut Studio, pos: Pos2, pressed: Option<bool>) {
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
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(850., 90.))),
                events,
                ..Default::default()
            },
            |ui| app.spreadsheet(ui, &app.names()),
        );
        out.textures_delta.clear();
    }
    #[test]
    fn double_click_fits_offscreen_data_and_leaves_adjacent_widths_intact() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        d.widths.insert("ID".into(), 105);
        d.cards.last_mut().unwrap().name = "The expedition to the mountain fortress".into();
        let before = d.cards.clone();
        for pressed in [None, Some(true), Some(false), Some(true), Some(false)] {
            pointer_frame(&ctx, &mut app, pos2(249., 14.), pressed);
        }
        let d = app.state.deck();
        assert_eq!(d.widths.len(), 2);
        assert_eq!(d.widths["ID"], 105);
        assert!(d.widths["Name"] > 220);
        assert!(d.cards == before);
    }
    #[test]
    fn id_is_a_full_row_selector_in_both_densities() {
        for compact in [false, true] {
            let ctx = Context::default();
            setup(&ctx);
            let mut app = Studio::new();
            app.compact = compact;
            app.state.game.decks[0].cards[1].id = "gyp-shield-bash".to_string();
            let height = if compact { 24. } else { 34. };
            for pressed in [None, Some(true), Some(false)] {
                pointer_frame(&ctx, &mut app, pos2(70., HEADER + height + 6.), pressed);
            }
            assert_eq!(app.state.row(), 1);
            assert!(app.state.deck().widths.is_empty());
        }
    }
    #[test]
    fn frozen_header_and_ids_stay_in_view_when_scrolled() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        while d.cards.len() < 12 {
            d.add_card();
        }
        d.cards[2].id = "unique-third-card".into();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 170.))),
                ..Default::default()
            },
            |ui| {
                app.sheet_grid(
                    ui,
                    &app.names(),
                    ScrollArea::both().scroll_offset(vec2(210., 68.)),
                );
            },
        );
        out.textures_delta.clear();
        let find = |name: &str| {
            out.shapes
                .iter()
                .find_map(|shape| {
                    if let epaint::Shape::Text(t) = &shape.shape
                        && t.galley.text() == name
                    {
                        Some(t.pos)
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("Missing {name}"))
        };
        assert!(find("ID").x < 15. && find("ID").y < HEADER);
        let third = find("unique-third-card");
        assert!(
            third.x < 15. && (HEADER..HEADER + 34.).contains(&third.y),
            "{third:?}"
        );
    }
    #[test]
    fn fit_includes_custom_headers_previews_and_width_limits() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let names = app.names();
        let d = &mut app.state.game.decks[0];
        d.add_field("An unusually long custom column title", false);
        d.cards[0].effect = "W".repeat(200);
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            let i = d.fields.len() - 1;
            assert!(d.fit_width(ui, CORE.len() + i, &d.fields[i].name, &names, false) > 155);
            assert_eq!(d.fit_width(ui, 3, "Effect", &names, false), 650);
            assert!(
                d.fit_width(ui, 6, "Artwork", &names, false)
                    > d.fit_width(ui, 6, "Artwork", &names, true)
            );
        });
        out.textures_delta.clear();
    }
    #[test]
    fn fill_preserves_ids_and_rule_cleanup() {
        let mut d = Game::demo().decks.remove(0);
        d.add_field("Faction", false);
        let id = d.fields.last().unwrap().id;
        let mut layer = Layer::shape();
        layer.rule = Some(Rule {
            source: Binding::Field(id),
            equals: "West".into(),
            color: [5, 6, 7],
        });
        d.cards[0].data.insert(id, Cell::Text("West".into()));
        let name = d.cards[1].id.clone();
        Fill {
            column: CORE.len() + d.fields.len() - 1,
            source: 1,
            start: 2,
            end: 3,
        }
        .apply(&mut d);
        assert_eq!(d.cards[1].id, name);
        assert_eq!(layer.resolved_color(&d.cards[2]), [5, 6, 7]);
        d.templates[0].layers.push(layer);
        d.remove_field(id);
        assert!(d.templates[0].layers.last().unwrap().rule.is_none());
    }
    #[test]
    fn changing_columns_preserves_other_values_and_bindings() {
        let mut game = Game::demo();
        let d = &mut game.decks[0];
        assert!(d.add_field("Cost", false));
        assert!(d.add_field("Badge", true));
        d.cards[0].data.insert(1, Cell::Text("9".into()));
        d.cards[0].data.insert(2, Cell::Image(Some(1)));
        d.widths.insert("field-1".into(), 177);
        if let Kind::Text { field, .. } = &mut d.templates[0].layers[1].kind {
            *field = Binding::Field(1);
        }
        let mut layer = Layer::image(None);
        if let Kind::Image { field, .. } = &mut layer.kind {
            *field = Some(2);
        }
        d.backs[0].layers.push(layer);
        assert!(!d.field_name_available("badge", Some(1)));
        assert!(d.field_name_available("Mana", Some(1)));
        d.fields[0].name = "Mana".into();
        d.fields.swap(0, 1);
        assert_eq!(d.field_usage(1), (1, 1));
        assert_eq!(d.field_usage(2), (1, 1));
        d.remove_field(1);
        assert!(d.widths.is_empty());
        assert!(matches!(d.cards[0].data[&2], Cell::Image(Some(1))));
        assert!(matches!(
            d.templates[0].layers[1].kind,
            Kind::Text {
                field: Binding::Custom,
                ..
            }
        ));
        d.remove_field(2);
        assert!(matches!(
            d.backs[0].layers[0].kind,
            Kind::Image { field: None, .. }
        ));
        assert!(game.valid(&Default::default()));
    }
}
