use super::*;

#[derive(Clone, Copy)]
pub enum Source {
    Card(usize),
    Design(bool, usize),
}
pub struct CopyPlan {
    source: Source,
    target: usize,
}
struct Mapped {
    deck: Deck,
    notes: Vec<String>,
    face: Option<(bool, usize)>,
}

fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.into();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|n| !taken(n))
        .unwrap()
}
fn map(source: &Deck, to: &Deck, what: Source) -> Result<Mapped, String> {
    let mut deck = to.clone();
    let mut src = source.clone();
    let mut notes = vec![format!(
        "{} × {} mm → {} × {} mm · scale to destination",
        source.size_mm[0], source.size_mm[1], to.size_mm[0], to.size_mm[1]
    )];
    src.resize(to.size_mm);
    let mut fields = BTreeMap::new();
    for field in &src.fields {
        let found = deck
            .fields
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(&field.name) && f.image == field.image);
        let target = if let Some(f) = found {
            f.id
        } else {
            let name = unique(&field.name, |s| !deck.field_name_available(s, None));
            if !deck.add_field(&name, field.image) {
                return Err("Cannot add destination field".into());
            }
            deck.fields.last().unwrap().id
        };
        let dest = deck.fields.iter().find(|f| f.id == target).unwrap();
        notes.push(format!(
            "Column {} → {} ({})",
            field.name,
            dest.name,
            if to.fields.iter().any(|f| f.id == target) {
                "reuse"
            } else {
                "new"
            }
        ));
        fields.insert(field.id, target);
    }
    let mut fonts = BTreeMap::new();
    for font in &src.fonts {
        let mapped = if let Some(m) = deck.fonts.iter().find(|f| f.bytes == font.bytes) {
            m.id
        } else {
            let id = next_id(deck.fonts.iter().map(|f| f.id));
            let name = unique(&font.name, |s| deck.fonts.iter().any(|f| f.name == s));
            deck.fonts.push(Arc::new(DeckFont {
                id,
                name,
                bytes: font.bytes.clone(),
            }));
            id
        };
        notes.push(format!(
            "Font {} → {}",
            font.name,
            deck.fonts.iter().find(|f| f.id == mapped).unwrap().name
        ));
        fonts.insert(font.id, mapped);
    }
    let mut copied = match what {
        Source::Card(i) => {
            let mut card = src.cards.get(i).ok_or("Card has changed")?.clone();
            let old = card.id.clone();
            card.id = unique(&old, |s| deck.cards.iter().any(|c| c.id == s));
            notes.push(format!("Card ID {old} → {}", card.id));
            let mut data: BTreeMap<_, _> = deck.fields.iter().map(|f| (f.id, f.empty())).collect();
            for (id, cell) in card.data {
                data.insert(fields[&id], cell);
            }
            card.data = data;
            Some((old, card))
        }
        Source::Design(..) => None,
    };
    let mut face = None;
    let binding = |b: &mut Binding| {
        if let Binding::Field(i) = b {
            *i = fields[i];
        }
    };
    for back in [false, true] {
        let index = match what {
            Source::Design(side, i) if side == back => i,
            Source::Design(..) => continue,
            Source::Card(i) => src.face_index(i, back),
        };
        let mut template = src
            .faces(back)
            .get(index)
            .ok_or("Design has changed")?
            .clone();
        let dest = deck.faces_mut(back);
        template.id = next_id(dest.iter().map(|t| t.id));
        let original = template.name.clone();
        template.name = unique(&original, |s| {
            dest.iter().any(|t| t.name.eq_ignore_ascii_case(s))
        });
        notes.push(format!(
            "{} {original} → {} (new)",
            if back { "Back" } else { "Front" },
            template.name
        ));
        for l in &mut template.layers {
            if let Some(rule) = &mut l.rule {
                binding(&mut rule.source);
            }
            if let Some(rule) = &mut l.visibility {
                binding(&mut rule.source);
            }
            let local = std::mem::take(&mut l.local);
            if let Some((old, c)) = &copied
                && let Some(v) = local.get(old)
            {
                l.local.insert(c.id.clone(), v.clone());
            }
            match &mut l.kind {
                Kind::Text { field, style, .. } => {
                    binding(field);
                    if let Typeface::Imported(i) = &mut style.family {
                        *i = fonts[i];
                    }
                }
                Kind::Image { field, ink, .. } => {
                    if let Some(i) = field {
                        *i = fields[i];
                    }
                    let original = std::mem::take(ink);
                    if let Some((old, c)) = &copied
                        && let Some(v) = original.get(old)
                    {
                        ink.insert(c.id.clone(), v.clone());
                    }
                }
                _ => {}
            }
        }
        if let Some((_, card)) = &mut copied {
            *card.face_mut(back) = template.id;
        } else {
            face = Some((back, template.id));
        }
        dest.push(template);
    }
    if let Some((_, card)) = copied {
        deck.cards.push(card);
    }
    Ok(Mapped { deck, notes, face })
}

impl Studio {
    pub fn start_transfer(&mut self, source: Source) {
        if let Some(target) = (0..self.state.game.decks.len()).find(|&i| i != self.state.deck) {
            self.transfer = Some(CopyPlan { source, target });
        } else {
            self.status = "Add another deck first".into();
        }
    }
    pub(super) fn transfer_dialog(&mut self, ctx: &Context) {
        let Some(mut plan) = self.transfer.take() else {
            return;
        };
        let mut cancel = false;
        let mut apply = None;
        let modal = Modal::new(Id::unique("copy to deck")).show(ctx, |ui| {
            ui.set_width(420.);
            ui.heading("Copy to another deck");
            ComboBox::from_label("Destination")
                .selected_text(&self.state.game.decks[plan.target].name)
                .show_ui(ui, |ui| {
                    for (i, d) in self.state.game.decks.iter().enumerate() {
                        if i != self.state.deck {
                            ui.selectable_value(
                                &mut plan.target,
                                i,
                                format!("{} · {} × {} mm", d.name, d.size_mm[0], d.size_mm[1]),
                            );
                        }
                    }
                });
            match map(
                self.state.deck(),
                &self.state.game.decks[plan.target],
                plan.source,
            ) {
                Ok(mapped) => {
                    ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                        for note in &mapped.notes {
                            ui.label(note);
                        }
                    });
                    if ui.button("Copy and open destination").clicked() {
                        apply = Some(mapped);
                    }
                }
                Err(e) => {
                    ui.colored_label(Color32::LIGHT_RED, e);
                }
            }
            cancel = ui.button("Cancel").clicked();
        });
        if let Some(mapped) = apply {
            let i = plan.target;
            let mut game = self.state.game.clone();
            game.decks[i] = mapped.deck;
            if !game.valid(&self.state.assets.iter().map(|a| a.id).collect()) {
                self.status = "Copy would create invalid references or dimensions".into();
                return;
            }
            self.state.game = game;
            self.state.deck = i;
            self.column_edit = None;
            self.end_preview();
            if let Some((back, id)) = mapped.face {
                self.state.back = back;
                self.browse(id);
            } else {
                self.state.rows[i] = self.state.deck().cards.len() - 1;
                self.tool = Tool::Card;
            }
            self.state.check();
            self.full = false;
            self.review = false;
        } else if !cancel && !modal.should_close() {
            self.transfer = Some(plan);
        }
    }
}

#[test]
fn copy_maps_conflicting_fields_ids_and_dimensions() {
    let game = Game::demo();
    let mut src = game.decks[0].clone();
    let mut to = game.decks[1].clone();
    to.resize([70., 120.]);
    to.add_field("Value", true);
    src.add_field("Value", false);
    let id = src.fields.last().unwrap().id;
    src.cards[0].data.insert(id, Cell::Text("42".into()));
    let mut text = Layer::text();
    if let Kind::Text { field, .. } = &mut text.kind {
        *field = Binding::Field(id);
    }
    src.templates[0].layers.push(text);
    let result = map(&src, &to, Source::Card(0)).unwrap();
    let d = result.deck;
    let c = d.cards.last().unwrap();
    assert_ne!(c.id, src.cards[0].id);
    let new = d.fields.last().unwrap();
    assert_ne!(new.name, "Value");
    assert!(c.data[&new.id] == Cell::Text("42".into()));
    assert_eq!(d.backs.len(), to.backs.len() + 1);
    assert!(
        matches!(d.templates.last().unwrap().layers.last().unwrap().kind,Kind::Text{field:Binding::Field(i),..} if i==new.id)
    );
    assert!(
        Game {
            name: "Mapped".into(),
            decks: vec![d]
        }
        .valid(&Default::default())
    );
    let design = map(&src, &to, Source::Design(true, 0)).unwrap();
    assert_eq!(design.deck.cards.len(), to.cards.len());
    assert_eq!(design.deck.templates.len(), to.templates.len());
}
