//! Document operations shared by the inspector, spreadsheet and live editor.
//! No window, file, texture or MCP dependencies.
use crate::model::*;
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

impl Deck {
    pub fn add_card(&mut self) {
        let id = next_id(self.cards.iter().filter_map(|c| c.id.parse().ok()));
        self.cards.push(Card {
            id: id.to_string(),
            count: 1,
            name: format!("Card {id}"),
            template: self.default_front,
            back: self.default_back,
            data: self.fields.iter().map(|f| (f.id, f.empty())).collect(),
            ..Card::default()
        });
    }
    pub fn change_card_id(&mut self, index: usize, id: &str) -> Result<(), String> {
        let id = id.trim();
        if id.is_empty()
            || id.contains(['\n', '\r', '\t'])
            || self
                .cards
                .iter()
                .enumerate()
                .any(|(i, c)| i != index && c.id == id)
        {
            return Err("Choose a nonempty, unique, single-line ID".into());
        }
        let old = std::mem::replace(&mut self.cards[index].id, id.to_owned());
        for local in self.overrides() {
            if let Some(v) = local.remove(&old) {
                local.insert(id.to_string(), v);
            }
        }
        for ink in self.image_ink() {
            if let Some(lines) = ink.remove(&old) {
                ink.insert(id.to_owned(), lines);
            }
        }
        Ok(())
    }
    pub(super) fn overrides(&mut self) -> impl Iterator<Item = &mut BTreeMap<String, Appearance>> {
        self.templates
            .iter_mut()
            .chain(&mut self.backs)
            .flat_map(|t| &mut t.layers)
            .map(|l| &mut l.local)
    }
    pub(super) fn image_ink(&mut self) -> impl Iterator<Item = &mut BTreeMap<String, Vec<Line>>> {
        self.templates
            .iter_mut()
            .chain(&mut self.backs)
            .flat_map(|t| &mut t.layers)
            .filter_map(|layer| match &mut layer.kind {
                Kind::Image { ink, .. } => Some(ink),
                _ => None,
            })
    }
    pub fn duplicate_card(&mut self, index: usize) -> usize {
        let mut copy = self.cards[index].clone();
        let old = copy.id.clone();
        let used: HashSet<_> = self.cards.iter().map(|c| c.id.as_str()).collect();
        copy.id = (1..)
            .map(|i| {
                if i == 1 {
                    format!("{old}-copy")
                } else {
                    format!("{old}-copy-{i}")
                }
            })
            .find(|id| !used.contains(id.as_str()))
            .unwrap();
        for local in self.overrides() {
            if let Some(v) = local.get(&old).cloned() {
                local.insert(copy.id.clone(), v);
            }
        }
        for ink in self.image_ink() {
            if let Some(lines) = ink.get(&old).cloned() {
                ink.insert(copy.id.clone(), lines);
            }
        }
        self.cards.insert(index + 1, copy);
        index + 1
    }
    pub fn delete_rows(&mut self, indices: &[usize], current: usize) -> usize {
        let ids: HashSet<_> = indices.iter().map(|&i| self.cards[i].id.clone()).collect();
        self.cards.retain(|c| !ids.contains(&c.id));
        for local in self.overrides() {
            local.retain(|k, _| !ids.contains(k));
        }
        for ink in self.image_ink() {
            ink.retain(|id, _| !ids.contains(id));
        }
        current
            .saturating_sub(indices.iter().filter(|&&i| i < current).count())
            .min(self.cards.len().saturating_sub(1))
    }
    pub fn move_card(&mut self, index: usize, to: usize, current: usize) -> Result<usize, String> {
        if to >= self.cards.len() {
            return Err("Destination outside the deck".into());
        }
        let selected = self.cards[current].id.clone();
        let item = self.cards.remove(index);
        self.cards.insert(to, item);
        Ok(self.cards.iter().position(|c| c.id == selected).unwrap())
    }
    pub fn field_name_available(&self, name: &str, except: Option<usize>) -> bool {
        let name = name.trim();
        !name.is_empty()
            && !["Name", "Effect", "Artwork", "Front", "Back", "ID", "Copies"]
                .iter()
                .any(|s| s.eq_ignore_ascii_case(name))
            && !self
                .fields
                .iter()
                .any(|f| Some(f.id) != except && f.name.eq_ignore_ascii_case(name))
    }
    pub fn add_field(&mut self, name: &str, image: bool) -> bool {
        let name = name.trim();
        if !self.field_name_available(name, None) {
            return false;
        }
        let id = next_id(self.fields.iter().map(|f| f.id));
        let field = Field {
            id,
            name: name.into(),
            image,
        };
        for c in &mut self.cards {
            c.data.insert(id, field.empty());
        }
        self.fields.push(field);
        true
    }

    fn patch(&mut self, patch: CardPatch, create: bool) -> Result<usize, String> {
        let row = if create {
            if patch.name.is_none() {
                return Err("New cards require a name".into());
            }
            if let Some(id) = &patch.id
                && (id.trim().is_empty() || self.cards.iter().any(|c| &c.id == id))
            {
                return Err(format!("Blank or duplicate card ID {id}"));
            }
            self.add_card();
            if let Some(id) = patch.id {
                self.cards.last_mut().unwrap().id = id;
            }
            self.cards.len() - 1
        } else {
            let id = patch.id.ok_or("Updates require card IDs")?;
            self.cards
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| format!("Unknown card {id}"))?
        };
        let c = &mut self.cards[row];
        if let Some(name) = patch.name {
            c.name = name;
        }
        if let Some(effect) = patch.effect {
            c.effect = effect;
        }
        if let Some(count) = patch.count {
            if count == 0 {
                return Err("Copies must be positive".into());
            }
            c.count = count;
        }
        if let Some(art) = patch.art {
            c.art = art;
        }
        if let Some(front) = patch.front {
            c.template = front;
        }
        if let Some(back) = patch.back {
            c.back = back;
        }
        for (name, value) in patch.fields {
            let field = self
                .fields
                .iter()
                .find(|f| f.name == name)
                .ok_or_else(|| format!("Unknown column {name}"))?;
            let cell = match (field.image, value) {
                (false, Input::Text(v)) => Cell::Text(v),
                (true, Input::Image(id)) => Cell::Image(id),
                _ => return Err(format!("Wrong type for {name}")),
            };
            c.data.insert(field.id, cell);
        }
        Ok(row)
    }
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Text(String),
    Image(Option<usize>),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardPatch {
    id: Option<String>,
    name: Option<String>,
    effect: Option<String>,
    count: Option<u32>,
    front: Option<usize>,
    back: Option<usize>,
    art: Option<usize>,
    #[serde(default)]
    fields: BTreeMap<String, Input>,
}
#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    CreateDeck {
        name: String,
        copy_from: Option<usize>,
    },
    RenameDeck {
        deck_id: usize,
        name: String,
    },
    AddColumn {
        deck_id: usize,
        name: String,
        #[serde(default)]
        image: bool,
    },
    AddCards {
        deck_id: usize,
        cards: Vec<CardPatch>,
    },
    UpdateCards {
        deck_id: usize,
        cards: Vec<CardPatch>,
    },
}
pub struct Change {
    pub game: Game,
    pub deck: usize,
    pub rows: Vec<usize>,
}
impl Game {
    pub fn index_of(&self, id: usize) -> Result<usize, String> {
        self.decks
            .iter()
            .position(|d| d.id == id)
            .ok_or_else(|| format!("No deck with ID {id}"))
    }
    pub fn append_deck(&mut self, source: Option<usize>) -> Result<usize, String> {
        if let Some(source) = source {
            return self.duplicate_deck(self.index_of(source)?, false);
        }
        let deck = Deck::blank(next_id(self.decks.iter().map(|d| d.id)));
        self.decks.push(deck);
        Ok(self.decks.len() - 1)
    }
    pub fn duplicate_deck(&mut self, index: usize, copy_cards: bool) -> Result<usize, String> {
        let mut deck = self.decks.get(index).ok_or("Unknown deck")?.clone();
        deck.id = next_id(self.decks.iter().map(|d| d.id));
        if !copy_cards {
            deck.cards.clear();
            for local in deck.overrides() {
                local.clear();
            }
            for ink in deck.image_ink() {
                ink.clear();
            }
        }
        self.decks.push(deck);
        Ok(self.decks.len() - 1)
    }
    // Stage the whole batch. Publish only after every reference has been validated.
    pub fn edited(&self, edit: Edit, assets: &HashSet<usize>) -> Result<Change, String> {
        let mut game = self.clone();
        let mut rows = vec![];
        let create = matches!(edit, Edit::AddCards { .. });
        let deck = match edit {
            Edit::CreateDeck { name, copy_from } => {
                let i = game.append_deck(copy_from)?;
                game.decks[i].name = deck_name(name)?;
                i
            }
            Edit::RenameDeck { deck_id, name } => {
                let i = game.index_of(deck_id)?;
                game.decks[i].name = deck_name(name)?;
                i
            }
            Edit::AddColumn {
                deck_id,
                name,
                image,
            } => {
                let i = game.index_of(deck_id)?;
                if !game.decks[i].add_field(&name, image) {
                    return Err("Blank, reserved or duplicate column name".into());
                }
                i
            }
            Edit::AddCards { deck_id, cards } | Edit::UpdateCards { deck_id, cards } => {
                if !(1..=200).contains(&cards.len()) {
                    return Err("Provide 1 to 200 cards".into());
                }
                let i = game.index_of(deck_id)?;
                for patch in cards {
                    let row = game.decks[i].patch(patch, create)?;
                    if rows.contains(&row) {
                        return Err("Duplicate card in update".into());
                    }
                    rows.push(row);
                }
                i
            }
        };
        if !game.valid(assets) {
            return Err(
                "Invalid document. Check template, field and artwork IDs against get_project."
                    .into(),
            );
        }
        Ok(Change { game, deck, rows })
    }
}
fn deck_name(name: String) -> Result<String, String> {
    if name.trim().is_empty() {
        Err("Deck name cannot be empty".into())
    } else {
        Ok(name)
    }
}
