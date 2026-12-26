//! Inspector choices. The popup owns only search state. Values stay on the card or layer.
use super::*;

type Textures = BTreeMap<usize, TextureHandle>;
pub struct Choice<T> {
    key: T,
    group: &'static str,
    label: String,
    value: String,
    font: Option<Typeface>,
    image: Option<usize>,
}
impl<T> Choice<T> {
    fn new(
        key: T,
        group: &'static str,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            key,
            group,
            label: label.into(),
            value: value.into(),
            font: None,
            image: None,
        }
    }
    fn matches(&self, q: &str) -> bool {
        q.is_empty()
            || [&*self.label, &self.value, self.group]
                .iter()
                .any(|s| s.to_lowercase().contains(q))
    }
    fn art(mut self, image: Option<usize>) -> Self {
        self.image = image;
        self
    }
}
#[derive(Clone, Default)]
struct Search {
    query: String,
    cursor: usize,
}

fn pick<T: Copy + PartialEq>(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    current: &mut T,
    choices: &[Choice<T>],
    textures: Option<&Textures>,
) {
    let id = ui.make_persistent_id(("picker", salt));
    let selected = choices.iter().find(|c| c.key == *current);
    let name = selected.map_or("Unavailable", |c| c.label.as_str());
    let width = ui.available_width();
    let button = ui
        .add_sized(
            [width, 29.],
            Button::new(name).right_text("    ").truncate(),
        )
        .on_hover_text(name);
    let tip = button.rect.right_center() - vec2(12., 0.);
    ui.painter().add(Shape::line(
        vec![
            tip + vec2(-4., -2.),
            tip + vec2(0., 2.),
            tip + vec2(4., -2.),
        ],
        Stroke::new(1.5, ui.visuals().text_color()),
    ));
    let opening = button.clicked();
    let popup_width = width
        .clamp(324., 440.)
        .min(ui.ctx().content_rect().width() - 24.);
    Popup::from_toggle_button_response(&button)
        .id(id)
        .width(popup_width)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(popup_width - 16.);
            ui.spacing_mut().item_spacing.y = 2.;
            let mut search = if opening {
                Search::default()
            } else {
                ui.data(|d| d.get_temp::<Search>(id)).unwrap_or_default()
            };
            let (down, up, enter) = ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::Enter),
                )
            });
            let response = ui.add(
                TextEdit::singleline(&mut search.query)
                    .id(id.with("query"))
                    .desired_width(f32::INFINITY)
                    .hint_text("Search names or values"),
            );
            if opening {
                response.request_focus();
            }
            let q = search.query.trim().to_lowercase();
            let mut rows = Vec::new();
            let mut prev = None;
            let mut index = 0;
            for c in choices.iter().filter(|c| c.matches(&q)) {
                if prev != Some(c.group) {
                    rows.push((None, c));
                    prev = Some(c.group);
                }
                if opening && c.key == *current {
                    search.cursor = index;
                }
                rows.push((Some(index), c));
                index += 1;
            }
            if response.changed() {
                search.cursor = 0;
            }
            if down {
                search.cursor += 1;
            }
            if up {
                search.cursor = search.cursor.saturating_sub(1);
            }
            search.cursor = search.cursor.min(index.saturating_sub(1));
            if rows.is_empty() {
                ui.weak("No matches");
            }
            let mut chosen = if enter {
                rows.iter()
                    .find(|r| r.0 == Some(search.cursor))
                    .map(|r| r.1.key)
            } else {
                None
            };
            let mut area = ScrollArea::vertical()
                .id_salt(id)
                .max_height((ui.ctx().content_rect().height() * 0.45).min(292.))
                .auto_shrink([false, true]);
            if response.changed() {
                area = area.vertical_scroll_offset(0.);
            }
            if opening || down || up {
                let pos = rows
                    .iter()
                    .position(|r| r.0 == Some(search.cursor))
                    .unwrap_or_default();
                area = area.vertical_scroll_offset((pos as f32 * 30. - 130.).max(0.));
            }
            area.show_rows(ui, 28., rows.len(), |ui, range| {
                for &(n, c) in &rows[range] {
                    let (r, res) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 28.),
                        if n.is_some() {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let Some(n) = n else {
                        ui.painter()
                            .rect_filled(r, 3., Color32::from_rgb(43, 48, 64));
                        ui.painter().text(
                            r.left_center() + vec2(6., 1.),
                            Align2::LEFT_CENTER,
                            c.group,
                            studio_font(11., true),
                            Color32::from_rgb(178, 185, 212),
                        );
                        continue;
                    };
                    let active = c.key == *current;
                    if active || res.hovered() || n == search.cursor {
                        ui.painter().rect_filled(
                            r,
                            4.,
                            if active {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().widgets.hovered.bg_fill
                            },
                        );
                    }
                    let mut body = r.shrink2(vec2(6., 0.));
                    if let (Some(i), Some(tex)) = (c.image, textures) {
                        paint::artwork(
                            ui.painter(),
                            Rect::from_center_size(
                                body.left_center() + vec2(14., 0.),
                                vec2(28., 22.),
                            ),
                            i,
                            tex,
                        );
                        body.min.x += 36.;
                    }
                    if active {
                        let p = body.right_center() - vec2(6., 0.);
                        ui.painter().add(Shape::line(
                            vec![p + vec2(-5., 0.), p + vec2(-2., 3.), p + vec2(5., -4.)],
                            Stroke::new(1.8, Color32::WHITE),
                        ));
                    }
                    body.max.x -= 18.;
                    let mut left = body;
                    if !c.value.is_empty() {
                        left.max.x = body.left() + body.width() * 0.57;
                        let mut right = body;
                        right.min.x = left.max.x + 6.;
                        let font = c.font.map_or_else(
                            || studio_font(12., false),
                            |f| FontId::new(16., designer::family(f, 0)),
                        );
                        clipped_label(ui, right, &c.value, font, Color32::from_rgb(190, 197, 218));
                    }
                    clipped_label(ui, left, &c.label, studio_font(13., false), Color32::WHITE);
                    if res.clicked() {
                        chosen = Some(c.key);
                    }
                    res.on_hover_text(format!("{}\n{}", c.label, c.value).trim());
                }
            });
            ui.data_mut(|d| d.insert_temp(id, search));
            if let Some(k) = chosen {
                *current = k;
                ui.close();
            }
        });
}
fn clipped_label(ui: &Ui, r: Rect, text: &str, font: FontId, color: Color32) {
    let mut job =
        epaint::text::LayoutJob::simple_singleline(text.replace(['\n', '\r'], " "), font, color);
    job.wrap.max_width = r.width().max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(
        r.left_center() - vec2(0., galley.size().y / 2.),
        galley,
        color,
    );
}
pub fn fields(d: &Deck, row: usize) -> Vec<Choice<Binding>> {
    let mut result = Vec::new();
    let mut add = |key, group, name: &str| {
        let value = d.cards.get(row).map_or_else(
            || "No card".to_owned(),
            |c| {
                let v = paint::bound_text(d, c, row, key, "");
                if v.is_empty() {
                    "Empty".to_owned()
                } else {
                    v.into_owned()
                }
            },
        );
        result.push(Choice::new(key, group, name, value));
    };
    add(Binding::Name, "BUILT-IN FIELDS", "Name");
    add(Binding::Effect, "BUILT-IN FIELDS", "Effect");
    for f in d.fields.iter().filter(|f| !f.image) {
        add(Binding::Field(f.id), "SPREADSHEET FIELDS", &f.name);
    }
    result
}
pub fn rule(ui: &mut Ui, id: &str, source: &mut Binding, items: &[Choice<Binding>]) {
    pick(ui, id, source, items, None);
}
pub fn text(
    ui: &mut Ui,
    source: &mut Binding,
    mut items: Vec<Choice<Binding>>,
    literal: &str,
    footer: String,
) {
    items.insert(
        0,
        Choice::new(Binding::Custom, "STATIC", "Custom text", literal),
    );
    items.push(Choice::new(
        Binding::Footer,
        "GENERATED",
        "Deck + number",
        footer,
    ));
    pick(ui, "text", source, &items, None);
    if *source != Binding::Custom
        && let Some(c) = items.iter().find(|c| c.key == *source)
    {
        ui.add(Label::new(RichText::new(c.value.replace(['\n', '\r'], " ")).weak()).truncate())
            .on_hover_text(&c.value);
    }
}
pub fn font(ui: &mut Ui, family: &mut Typeface, custom: &[Arc<DeckFont>]) {
    let mut choices = vec![];
    let mut add = |f, g, name: String| {
        let mut c = Choice::new(f, g, name, "Aa 123");
        if designer::available(ui.ctx(), f, 0) {
            c.font = Some(f);
        } else {
            c.value = "Unavailable".into();
        }
        choices.push(c);
    };
    for f in [Typeface::Sans, Typeface::Mono] {
        add(f, "BUNDLED", format!("{f:?}"));
    }
    for f in [Typeface::Arial, Typeface::Georgia, Typeface::Courier] {
        if designer::available(ui.ctx(), f, 0) {
            add(f, "SYSTEM", format!("{f:?}"));
        }
    }
    for f in custom {
        add(Typeface::Imported(f.id), "IMPORTED", f.name.clone());
    }
    pick(ui, "font", family, &choices, None);
}
pub fn template(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    key: &mut usize,
    faces: &[Template],
) {
    let choices: Vec<_> = faces
        .iter()
        .map(|t| {
            Choice::new(
                t.id,
                "TEMPLATES",
                &t.name,
                format!(
                    "#{} · {} {}",
                    t.id,
                    t.layers.len(),
                    if t.layers.len() == 1 {
                        "layer"
                    } else {
                        "layers"
                    }
                ),
            )
        })
        .collect();
    pick(ui, id, key, &choices, None);
}

#[derive(PartialEq, Copy, Clone)]
enum Source {
    Card,
    Column(usize),
    Fixed(usize),
}
pub struct Images<'a> {
    pub names: &'a BTreeMap<usize, String>,
    pub textures: &'a Textures,
}
impl Images<'_> {
    fn fixed(&self) -> impl Iterator<Item = Choice<Source>> + '_ {
        self.names.iter().map(|(&i, n)| {
            Choice::new(Source::Fixed(i), "FIXED IMAGES", n, format!("#{i}")).art(Some(i))
        })
    }
    pub fn layer(
        &self,
        ui: &mut Ui,
        asset: &mut Option<usize>,
        field: &mut Option<usize>,
        fields: &[Field],
        card: Option<&Card>,
    ) {
        let mut selected = field
            .map(Source::Column)
            .or_else(|| asset.map(Source::Fixed))
            .unwrap_or(Source::Card);
        let linked = |key, group, label: &str, image: Option<usize>| {
            let value = image.and_then(|i| self.names.get(&i)).map_or(
                if card.is_none() { "No card" } else { "Empty" },
                String::as_str,
            );
            Choice::new(key, group, label, value).art(image)
        };
        let mut choices = vec![linked(
            Source::Card,
            "BUILT-IN",
            "Card artwork",
            card.map(|c| c.art),
        )];
        for f in fields.iter().filter(|f| f.image) {
            let image = match card.and_then(|c| c.data.get(&f.id)) {
                Some(Cell::Image(i)) => *i,
                _ => None,
            };
            choices.push(linked(
                Source::Column(f.id),
                "SPREADSHEET FIELDS",
                &f.name,
                image,
            ));
        }
        choices.extend(self.fixed());
        let before = selected;
        pick(ui, "image", &mut selected, &choices, Some(self.textures));
        if selected != before {
            (*asset, *field) = match selected {
                Source::Card => (None, None),
                Source::Column(i) => (None, Some(i)),
                Source::Fixed(i) => (Some(i), None),
            };
        }
        if let Some(c) = choices.iter().find(|c| c.key == selected) {
            ui.horizontal(|ui| {
                if let Some(i) = c.image {
                    let (r, _) = ui.allocate_exact_size(vec2(40., 30.), Sense::hover());
                    paint::artwork(ui.painter(), r, i, self.textures);
                }
                ui.add(
                    Label::new(
                        RichText::new(if asset.is_some() {
                            "Fixed image"
                        } else {
                            &c.value
                        })
                        .weak(),
                    )
                    .truncate(),
                );
            });
        }
    }
    pub fn card(
        &self,
        ui: &mut Ui,
        c: &mut Card,
        fields: &[Field],
        row: usize,
        jump: Option<inspector_search::Target>,
    ) {
        let mut choices = vec![Choice::new(Source::Card, "OPTIONAL", "None", "")];
        choices.extend(self.fixed());
        let mut main = Source::Fixed(c.art);
        pick(ui, "art", &mut main, &choices[1..], Some(self.textures));
        if let Source::Fixed(i) = main {
            c.art = i;
        }
        for f in fields {
            inspector_search::anchor(ui, jump, inspector_search::Target::Field(f.id));
            ui.label(&f.name);
            match c.data.get_mut(&f.id).unwrap() {
                Cell::Text(v) => {
                    ui.add(TextEdit::multiline(v).desired_rows(2));
                }
                Cell::Image(v) => {
                    let mut k = v.map_or(Source::Card, Source::Fixed);
                    pick(ui, (row, f.id), &mut k, &choices, Some(self.textures));
                    *v = if let Source::Fixed(i) = k {
                        Some(i)
                    } else {
                        None
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(k: Key) -> Event {
        Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }
    #[test]
    fn keyboard_filters_values_and_selects_stable_keys() {
        let ctx = Context::default();
        setup(&ctx);
        let mut current = 1;
        let choices: Vec<_> = (1..=500)
            .map(|id| {
                Choice::new(
                    id,
                    "FIELDS",
                    format!("Field {id}"),
                    if id >= 499 { "Timber" } else { "Stone" },
                )
            })
            .collect();
        let mut frame = |events: Vec<Event>| {
            let mut out = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(500., 600.))),
                    ..Default::default()
                },
                |ui| {
                    CentralPanel::default().show(ui, |ui| {
                        ui.set_width(164.);
                        pick(ui, "test", &mut current, &choices, None);
                    });
                },
            );

            out.textures_delta.clear();
            current
        };
        let click = |pressed| {
            let pos = pos2(40., 20.);
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        frame(vec![]);
        frame(click(true));
        frame(click(false));
        frame(vec![]);
        assert_eq!(frame(vec![Event::Text("TIMBER".into())]), 1);
        assert_eq!(frame(vec![key(Key::ArrowDown)]), 1);
        assert_eq!(frame(vec![key(Key::Enter)]), 500);
        frame(vec![]);
        frame(click(true));
        frame(click(false));
        frame(vec![]);
        frame(vec![Event::Text("Field 4".into())]);
        frame(vec![key(Key::Escape)]);
        assert_eq!(frame(vec![key(Key::Enter)]), 500);
    }

    #[test]
    fn rules_use_current_row_and_omit_images_and_generated_values() {
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        assert!(d.add_field("Resource", false));
        let id = d.fields.last().unwrap().id;
        assert!(d.add_field("Portrait", true));
        d.cards[1].data.insert(id, Cell::Text("Timber".into()));
        let opts = fields(d, 1);
        assert_eq!(
            opts.iter()
                .find(|o| o.key == Binding::Field(id))
                .unwrap()
                .value,
            "Timber"
        );
        assert!(
            !opts.iter().any(
                |o| o.label == "Portrait" || matches!(o.key, Binding::Custom | Binding::Footer)
            )
        );
        assert!(fields(d, 0).iter().all(|o| o.value != "Timber"));
        d.cards.clear();
        assert!(fields(d, 0).iter().all(|o| o.value == "No card"));
    }
}
