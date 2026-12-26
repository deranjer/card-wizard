use super::*;
use calamine::{Data, Reader, Xlsx};
use rust_xlsxwriter::{Format, Workbook};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Cursor, Write},
    path::Path,
};

type Names = BTreeMap<usize, String>;
type Book = Xlsx<Cursor<Vec<u8>>>;
const HEADERS: [&str; 7] = [
    "ID",
    "Count",
    "Front Style",
    "Back Style",
    "Name",
    "Effect",
    "Artwork",
];

fn sheet_name(name: &str, index: usize, used: &mut HashSet<String>) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control() && !"[]:*?/\\".contains(*c))
        .collect();
    let base = cleaned.trim().trim_matches(char::from(39)).trim();
    let fallback = format!("Deck {}", index + 1);
    let base = if base.is_empty() || base.eq_ignore_ascii_case("history") {
        &fallback
    } else {
        base
    };
    for n in 1.. {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let mut title = String::new();
        let mut remaining = 31 - suffix.len();
        for ch in base.chars() {
            if ch.len_utf16() > remaining {
                break;
            }
            remaining -= ch.len_utf16();
            title.push(ch);
        }
        let title = format!("{}{suffix}", title.trim_end_matches(char::from(39)));
        if used.insert(title.to_lowercase()) {
            return title;
        }
    }
    unreachable!()
}
pub(super) fn reference<'a>(
    id: usize,
    items: impl Iterator<Item = (usize, &'a str)> + Clone,
) -> String {
    let Some((_, name)) = items.clone().find(|(i, _)| *i == id) else {
        return format!("#{id}");
    };
    if name.trim().is_empty()
        || name.starts_with('#')
        || name.trim() != name
        || name.parse::<usize>().is_ok()
        || items.filter(|(_, s)| s.eq_ignore_ascii_case(name)).count() > 1
    {
        format!("#{id}")
    } else {
        name.into()
    }
}
fn workbook(decks: &[Deck], images: &Names) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    let mut book = Workbook::new();
    let mut used = HashSet::new();
    let heading = Format::new()
        .set_bold()
        .set_background_color(0x403668)
        .set_font_color(0xffffff);
    let text = Format::new().set_num_format("@");
    let artwork: HashMap<_, _> = images
        .keys()
        .map(|&id| {
            (
                id,
                reference(id, images.iter().map(|(i, n)| (*i, n.as_str()))),
            )
        })
        .collect();
    for (index, d) in decks.iter().enumerate() {
        let sheet = book.add_worksheet();
        sheet.set_name(sheet_name(&d.name, index, &mut used))?;
        let mut headers: Vec<String> = HEADERS.iter().map(|s| s.to_string()).collect();
        for f in &d.fields {
            let prefix = if f.image {
                "[Image] "
            } else if role(&f.name) != Role::Text || f.name.starts_with('[') {
                "[Text] "
            } else {
                ""
            };
            headers.push(format!("{prefix}{}", f.name));
        }
        for (j, h) in headers.iter().enumerate() {
            let col = j as u16;
            sheet.write_string_with_format(0, col, h, &heading)?;
            sheet.set_column_width(
                col,
                match j {
                    1 => 12.,
                    5 => 48.,
                    _ => 24.,
                },
            )?;
            if j != 1 {
                sheet.set_column_format(col, &text)?;
            }
        }
        sheet.set_row_height(0, 22.)?;
        sheet.set_freeze_panes(1, 1)?;
        if !d.cards.is_empty() {
            sheet.autofilter(0, 0, d.cards.len() as u32, (headers.len() - 1) as u16)?;
        }
        let styles = |back| {
            d.faces(back)
                .iter()
                .map(|t| {
                    (
                        t.id,
                        reference(t.id, d.faces(back).iter().map(|t| (t.id, t.name.as_str()))),
                    )
                })
                .collect::<HashMap<_, _>>()
        };
        let fronts = styles(false);
        let backs = styles(true);
        for (i, c) in d.cards.iter().enumerate() {
            let row = i as u32 + 1;
            // Always write user data as literal strings, including text beginning with '='.
            sheet.write_string(row, 0, &c.id)?;
            sheet.write_number(row, 1, c.count)?;
            for (j, s) in [
                &fronts[&c.template],
                &backs[&c.back],
                &c.name,
                &c.effect,
                &artwork[&c.art],
            ]
            .iter()
            .enumerate()
            {
                sheet.write_string(row, j as u16 + 2, s.as_str())?;
            }
            for (j, f) in d.fields.iter().enumerate() {
                let s = match &c.data[&f.id] {
                    Cell::Text(t) => t,
                    Cell::Image(Some(id)) => &artwork[id],
                    Cell::Image(None) => continue,
                };
                sheet.write_string(row, (HEADERS.len() + j) as u16, s)?;
            }
        }
    }
    book.save_to_buffer()
}
pub(crate) fn export(path: &Path, decks: &[Deck], images: &Names) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("xlsx"))
    {
        return Err("Choose an .xlsx filename".into());
    }
    if decks
        .iter()
        .any(|d| d.fields.len() + HEADERS.len() > 16384 || d.cards.len() > 1048575)
    {
        return Err("Deck exceeds the Excel row or column limit".into());
    }
    let bytes = workbook(decks, images).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("xlsx.{}.saving", std::process::id()));
    let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let written = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = written.and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(e.to_string());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Role {
    Id,
    Count,
    Front,
    Back,
    Name,
    Effect,
    Artwork,
    Text,
    Image,
    Ignore,
}
impl Role {
    const ALL: [Self; 10] = [
        Self::Id,
        Self::Name,
        Self::Count,
        Self::Effect,
        Self::Front,
        Self::Back,
        Self::Artwork,
        Self::Text,
        Self::Image,
        Self::Ignore,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Id => "Card ID",
            Self::Count => "Copies",
            Self::Front => "Front template",
            Self::Back => "Back template",
            Self::Name => "Name",
            Self::Effect => "Effect",
            Self::Artwork => "Artwork",
            Self::Text => "Text field",
            Self::Image => "Image field",
            Self::Ignore => "Ignore",
        }
    }
}
fn role(name: &str) -> Role {
    match name.to_ascii_lowercase().as_str() {
        "id" | "card id" => Role::Id,
        "count" | "copies" | "quantity" => Role::Count,
        "front" | "front template" | "front style" | "frontstyleid" => Role::Front,
        "back" | "back template" | "back style" | "backstyleid" => Role::Back,
        "name" | "card name" => Role::Name,
        "effect" => Role::Effect,
        "artwork" => Role::Artwork,
        _ => Role::Text,
    }
}
struct Column {
    header: String,
    role: Role,
    name: String,
}
struct Table {
    columns: Vec<Column>,
    rows: Vec<(usize, Vec<String>)>,
}
fn map_columns(headers: &[impl ToString], deck: &Deck) -> Vec<Column> {
    headers
        .iter()
        .enumerate()
        .map(|(j, cell)| {
            let raw = cell.to_string();
            let header = raw.trim();
            let (name, role) = if let Some(n) = header.strip_prefix("[Image] ") {
                (n, Role::Image)
            } else if let Some(n) = header.strip_prefix("[Text] ") {
                (n, Role::Text)
            } else if let Some(f) = deck
                .fields
                .iter()
                .find(|f| f.name.eq_ignore_ascii_case(header))
                && !HEADERS.iter().any(|n| n.eq_ignore_ascii_case(header))
            {
                (header, if f.image { Role::Image } else { Role::Text })
            } else {
                (header, role(header))
            };
            let name = if name.is_empty() {
                format!("Column {}", j + 1)
            } else {
                name.into()
            };
            Column {
                header: if header.is_empty() {
                    name.clone()
                } else {
                    header.into()
                },
                name,
                role,
            }
        })
        .collect()
}
fn text_table(rows: &[Vec<String>], deck: &Deck) -> Result<Table, String> {
    let mut iter = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.iter().any(|v| !v.trim().is_empty()));
    let (_, header) = iter.next().ok_or("No headers")?;
    let columns = map_columns(header, deck);
    let mut data = Vec::new();
    for (i, row) in iter {
        if row.len() > header.len() {
            return Err(format!("Row {} is wider than the header", i + 1));
        }
        let mut row = row.clone();
        row.resize(header.len(), String::new());
        data.push((i + 1, row));
    }
    Ok(Table {
        columns,
        rows: data,
    })
}
fn read_sheet(book: &mut Book, sheet: &str, deck: &Deck) -> Result<Table, String> {
    let range = book.worksheet_range(sheet).map_err(|e| e.to_string())?;
    let offset = range.start().ok_or("This sheet is empty")?.0 as usize;
    let mut rows = range
        .rows()
        .enumerate()
        .filter(|(_, r)| r.iter().any(|c| !c.to_string().trim().is_empty()));
    let (_, headers) = rows.next().ok_or("Missing header row")?;
    let columns = map_columns(headers, deck);
    let mut values = vec![];
    for (index, row) in rows {
        let n = index + offset + 1;
        if let Some(j) = row.iter().position(|v| matches!(v, Data::Error(_))) {
            return Err(format!("Excel error at row {n}, column {}", j + 1));
        }
        values.push((n, row.iter().map(ToString::to_string).collect()));
    }
    Ok(Table {
        columns,
        rows: values,
    })
}

fn slug(source: &str) -> String {
    source
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
fn template(deck: &mut Deck, back: bool, value: &str) -> Result<usize, String> {
    let name = value.trim();
    if name.is_empty() {
        return Ok(if back {
            deck.default_back
        } else {
            deck.default_front
        });
    }
    let faces = deck.faces_mut(back);
    if let Ok(id) = name.trim_start_matches('#').parse::<usize>() {
        if faces.iter().any(|t| t.id == id) {
            return Ok(id);
        }
        if name.starts_with('#') {
            return Err(format!("Unknown template ID {name}"));
        }
    }
    let mut matches = faces.iter().filter(|t| t.name.eq_ignore_ascii_case(name));
    if let Some(t) = matches.next() {
        if matches.next().is_some() {
            return Err(format!("Multiple templates named {name}. Use #ID."));
        }
        return Ok(t.id);
    }
    let id = next_id(faces.iter().map(|t| t.id));
    faces.push(Template::blank(id, name));
    Ok(id)
}
pub(super) fn image_id(images: &Names, value: &str) -> Result<Option<usize>, String> {
    let name = value.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if let Some(id) = name.strip_prefix('#').and_then(|s| s.parse().ok())
        && images.contains_key(&id)
    {
        return Ok(Some(id));
    }
    let mut matches = images.iter().filter(|(_, n)| n.eq_ignore_ascii_case(name));
    if let Some((&id, _)) = matches.next() {
        if matches.next().is_some() {
            return Err(format!("Ambiguous image {name}. Use #ID."));
        }
        return Ok(Some(id));
    }
    Err(format!(
        "Image “{name}” is missing. Import it in Library, or remap this column."
    ))
}
type SheetReview = (String, Result<Deck, String>, bool);
struct Plan {
    deck: Deck,
    updated: usize,
    kept: HashSet<String>,
    matched: HashSet<String>,
    removed: Vec<String>,
    new_templates: Vec<String>,
}
fn prepare(
    mut deck: Deck,
    table: &Table,
    generate: Option<usize>,
    images: &Names,
    merge: bool,
) -> Result<Plan, String> {
    let mut roles = HashSet::new();
    let mut used = HashSet::new();
    let mut fields = HashMap::new();
    let mut id_column = None;
    for (j, col) in table.columns.iter().enumerate() {
        match col.role {
            Role::Ignore => continue,
            Role::Text | Role::Image => {
                let name = col.name.trim();
                if !used.insert(name.to_ascii_lowercase()) {
                    return Err(format!(
                        "Duplicate field “{name}”. Rename one or ignore it."
                    ));
                }
                let image = col.role == Role::Image;
                let id = if let Some(field) = deck
                    .fields
                    .iter()
                    .find(|f| f.name.eq_ignore_ascii_case(name))
                {
                    if field.image != image {
                        return Err(format!(
                            "“{name}” has a different field type in this deck. Change the mapping."
                        ));
                    }
                    field.id
                } else {
                    if !deck.add_field(name, image) {
                        return Err(format!(
                            "Choose a unique custom field name for “{}”.",
                            col.header
                        ));
                    }
                    deck.fields.last().unwrap().id
                };
                fields.insert(j, id);
            }
            r => {
                if !roles.insert(r) {
                    return Err(format!("Only one column can map to {}.", r.label()));
                }
                if r == Role::Id {
                    id_column = Some(j);
                }
            }
        }
    }
    if roles.is_empty() && fields.is_empty() {
        return Err("Map at least one column.".into());
    }
    let fronts = deck.templates.len();
    let backs = deck.backs.len();
    let order: Vec<_> = deck.cards.iter().map(|c| c.id.clone()).collect();
    let mut old: BTreeMap<_, _> = std::mem::take(&mut deck.cards)
        .into_iter()
        .map(|c| (c.id.clone(), c))
        .collect();
    let reserved: HashSet<_> = table
        .rows
        .iter()
        .filter_map(|(_, r)| id_column.map(|j| r[j].trim()))
        .filter(|id| !id.is_empty())
        .collect();
    let mut suffixes = HashMap::new();
    let mut matched = HashSet::new();
    let mut ids = HashSet::new();
    let mut updated = 0;
    for (n, row) in &table.rows {
        if !row
            .iter()
            .zip(&table.columns)
            .any(|(value, col)| col.role != Role::Ignore && !value.trim().is_empty())
        {
            continue;
        }
        let mut id = id_column.map_or("", |j| row[j].trim()).to_owned();
        if id.is_empty() {
            let mut base = generate.map(|j| slug(&row[j])).unwrap_or_default();
            if base.is_empty() {
                base = format!("card-{}", deck.cards.len() + 1);
            }
            id = base.clone();
            let suffix = suffixes.entry(base.clone()).or_insert(2usize);
            while ids.contains(&id) || reserved.contains(id.as_str()) {
                id = format!("{base}-{suffix}");
                *suffix += 1;
            }
        }
        if !ids.insert(id.clone()) {
            return Err(format!(
                "Row {n} repeats ID “{id}”. Each ID must be unique."
            ));
        }
        let mut c = if let Some(card) = old.remove(&id) {
            matched.insert(id.clone());
            updated += 1;
            card
        } else {
            Card {
                name: id.clone(),
                id,
                count: 1,
                template: deck.default_front,
                back: deck.default_back,
                data: deck.fields.iter().map(|f| (f.id, f.empty())).collect(),
                ..Card::default()
            }
        };
        for (j, col) in table.columns.iter().enumerate() {
            let value = &row[j];
            let error = |msg: String| format!("Row {n} · {} · {msg}", col.header);
            match col.role {
                Role::Count => {
                    c.count = if value.trim().is_empty() {
                        1
                    } else {
                        value
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|n| *n > 0)
                            .ok_or_else(|| error("Expected a positive whole number".into()))?
                    }
                }
                Role::Name => c.name = value.clone(),
                Role::Effect => c.effect = value.clone(),
                Role::Front | Role::Back => {
                    let back = col.role == Role::Back;
                    *c.face_mut(back) = template(&mut deck, back, value).map_err(error)?;
                }
                Role::Artwork => c.art = image_id(images, value).map_err(error)?.unwrap_or(0),
                Role::Text | Role::Image => {
                    let cell = if col.role == Role::Image {
                        Cell::Image(image_id(images, value).map_err(error)?)
                    } else {
                        Cell::Text(value.clone())
                    };
                    c.data.insert(fields[&j], cell);
                }
                _ => {}
            }
        }
        deck.cards.push(c);
    }
    if deck.cards.is_empty() && !old.is_empty() {
        return Err("No mapped data rows. An empty sheet cannot clear an existing deck.".into());
    }
    let mut kept = HashSet::new();
    if merge {
        kept.extend(old.keys().cloned());
        ids.extend(old.keys().cloned());
        let positions: HashMap<_, _> = order.into_iter().enumerate().map(|(i, k)| (k, i)).collect();
        deck.cards.extend(std::mem::take(&mut old).into_values());
        deck.cards
            .sort_by_key(|c| positions.get(&c.id).copied().unwrap_or(usize::MAX));
    }
    for t in deck.templates.iter_mut().chain(&mut deck.backs) {
        for layer in &mut t.layers {
            layer.local.retain(|id, _| ids.contains(id));
            if let Kind::Image { ink, .. } = &mut layer.kind {
                ink.retain(|id, _| ids.contains(id));
            }
        }
    }
    let removed = old
        .into_values()
        .map(|c| format!("{} · {}", c.id, c.name))
        .collect();
    let new_templates = deck.templates[fronts..]
        .iter()
        .map(|t| format!("Front · {}", t.name))
        .chain(
            deck.backs[backs..]
                .iter()
                .map(|t| format!("Back · {}", t.name)),
        )
        .collect();
    Ok(Plan {
        kept,
        deck,
        updated,
        matched,
        removed,
        new_templates,
    })
}

pub struct Import {
    batch: Option<Vec<SheetReview>>,
    book: Option<Book>,
    text: Vec<Vec<String>>,
    merge: bool,
    sheets: Vec<String>,
    index: usize,
    new_deck: bool,
    table: Result<Table, String>,
    generate: Option<usize>,
    plan: Result<Plan, String>,
}
impl Import {
    fn open(bytes: Vec<u8>, app: &Studio) -> Result<Self, String> {
        let book =
            Book::new(Cursor::new(bytes)).map_err(|e| format!("Cannot open workbook · {e}"))?;
        let sheets = book.sheet_names();
        if sheets.is_empty() {
            return Err("No worksheets found".into());
        }
        let index = sheets
            .iter()
            .position(|name| name.eq_ignore_ascii_case(&app.state.deck().name))
            .unwrap_or(0);
        let mut import = Self {
            batch: None,
            book: Some(book),
            text: vec![],
            merge: false,
            sheets,
            index,
            new_deck: false,
            table: Err(String::new()),
            generate: None,
            plan: Err(String::new()),
        };
        import.load(app);
        Ok(import)
    }
    fn from_text(bytes: Vec<u8>, name: String, sep: char, app: &Studio) -> Result<Self, String> {
        let input = String::from_utf8(bytes).map_err(|_| "Save as UTF-8 before importing")?;
        let text = delimited::parse(&input, sep)?;
        let mut import = Self {
            batch: None,
            book: None,
            text,
            merge: false,
            sheets: vec![name],
            index: 0,
            new_deck: false,
            table: Err(String::new()),
            generate: None,
            plan: Err(String::new()),
        };
        import.load(app);
        Ok(import)
    }
    fn target(&self, app: &Studio) -> Deck {
        if self.new_deck {
            let mut deck = Deck::blank(next_id(app.state.game.decks.iter().map(|d| d.id)));
            deck.name = self.sheets[self.index].clone();
            deck
        } else {
            app.state.deck().clone()
        }
    }
    fn load(&mut self, app: &Studio) {
        let target = self.target(app);
        self.table = if let Some(book) = &mut self.book {
            read_sheet(book, &self.sheets[self.index], &target)
        } else {
            text_table(&self.text, &target)
        };
        self.generate = self
            .table
            .as_ref()
            .ok()
            .and_then(|t| t.columns.iter().position(|c| c.role == Role::Name));
        self.refresh(app);
    }
    fn refresh(&mut self, app: &Studio) {
        self.plan = match &self.table {
            Ok(t) => prepare(
                self.target(app),
                t,
                self.generate,
                &app.names(),
                self.merge && !self.new_deck,
            ),
            Err(e) => Err(e.clone()),
        };
    }
    fn review_sheets(&mut self, app: &Studio) {
        let Some(book) = &mut self.book else {
            return;
        };
        let images = app.names();
        let mut ids: Vec<_> = app.state.game.decks.iter().map(|d| d.id).collect();
        self.batch = Some(
            self.sheets
                .iter()
                .map(|name| {
                    let id = next_id(ids.iter().copied());
                    ids.push(id);
                    let mut d = Deck::blank(id);
                    d.name = name.clone();
                    let result = read_sheet(book, name, &d).and_then(|table| {
                        let generate = table.columns.iter().position(|c| c.role == Role::Name);
                        prepare(d, &table, generate, &images, false).map(|p| p.deck)
                    });
                    let enabled = result.is_ok();
                    (name.clone(), result, enabled)
                })
                .collect(),
        );
    }
    fn controls(&mut self, ui: &mut Ui, app: &Studio) -> bool {
        ui.heading("Import card data");
        if self.sheets.len() > 1
            && self.batch.is_none()
            && ui.button("Review multiple sheets…").clicked()
        {
            self.review_sheets(app);
        }
        if self.batch.is_some() && ui.button("Back to single-sheet mapping").clicked() {
            self.batch = None;
        }
        if let Some(batch) = &mut self.batch {
            ui.label("Each checked worksheet creates a new deck with automatic column mapping and blank designs. Existing decks stay unchanged.");
            for (name, result, enabled) in batch.iter_mut() {
                match result {
                    Ok(d) => {
                        ui.checkbox(
                            enabled,
                            format!(
                                "{name} · {} cards · {} custom columns",
                                d.cards.len(),
                                d.fields.len()
                            ),
                        );
                    }
                    Err(e) => {
                        ui.colored_label(Color32::LIGHT_RED, format!("{name} · {e}"));
                    }
                }
            }
            return batch.iter().any(|(_, _, selected)| *selected);
        }
        let old = (self.index, self.new_deck);
        ui.horizontal_wrapped(|ui| {
            ui.label("Worksheet");
            ComboBox::from_id_salt("worksheet")
                .width(185.)
                .selected_text(&self.sheets[self.index])
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, name) in self.sheets.iter().enumerate() {
                        ui.selectable_value(&mut self.index, i, name);
                    }
                });
            ui.label("Destination");
            ui.selectable_value(&mut self.new_deck, false, &app.state.deck().name);
            ui.selectable_value(&mut self.new_deck, true, "New deck");
        });
        if old != (self.index, self.new_deck) {
            self.load(app);
        }
        let mut change = !self.new_deck
            && ui
                .checkbox(
                    &mut self.merge,
                    "Merge by ID · keep omitted cards and existing order",
                )
                .changed();
        if let Ok(table) = &mut self.table {
            ui.horizontal_wrapped(|ui| {
                ui.label("Generate missing IDs from");
                ComboBox::from_id_salt("generate")
                    .selected_text(
                        self.generate
                            .map_or("Row number", |i| table.columns[i].header.as_str()),
                    )
                    .truncate()
                    .width(170.)
                    .show_ui(ui, |ui| {
                        change |= ui
                            .selectable_value(&mut self.generate, None, "Row number")
                            .changed();
                        for (i, c) in table.columns.iter().enumerate() {
                            change |= ui
                                .selectable_value(&mut self.generate, Some(i), &c.header)
                                .changed();
                        }
                    });
                ui.weak(format!("{} nonempty rows", table.rows.len()));
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt("mapping")
                .max_height(220.)
                .show(ui, |ui| {
                    Grid::new("map").striped(true).show(ui, |ui| {
                        for title in ["Excel column", "Example", "Import as", "Field name"] {
                            ui.strong(title);
                        }
                        ui.end_row();
                        for (j, col) in table.columns.iter_mut().enumerate() {
                            let example = table.rows.first().map_or("", |(_, r)| r[j].as_str());
                            for s in [col.header.as_str(), example] {
                                ui.add_sized([123., 24.], Label::new(s).truncate())
                                    .on_hover_text(s);
                            }
                            ComboBox::from_id_salt(("role", j))
                                .width(138.)
                                .selected_text(col.role.label())
                                .show_ui(ui, |ui| {
                                    for role in Role::ALL {
                                        change |= ui
                                            .selectable_value(&mut col.role, role, role.label())
                                            .changed();
                                    }
                                });
                            if matches!(col.role, Role::Image | Role::Text) {
                                change |= ui
                                    .add(TextEdit::singleline(&mut col.name).desired_width(130.))
                                    .changed();
                            }
                            ui.end_row();
                        }
                    });
                });
        }
        if change {
            self.refresh(app);
        }
        ui.separator();
        match &self.plan {
            Err(e) => {
                ui.colored_label(Color32::LIGHT_RED, e);
                false
            }
            Ok(plan) => {
                ui.strong(format!(
                    "{} cards   ·   {} new   ·   {} matched by ID   ·   {} kept   ·   {} removed",
                    plan.deck.cards.len(),
                    plan.deck.cards.len() - plan.updated - plan.kept.len(),
                    plan.updated,
                    plan.kept.len(),
                    plan.removed.len()
                ));
                if !self.new_deck && !self.merge {
                    ui.small("Sheet rows replace this deck’s card list. Matching IDs keep drawings and unmapped values.");
                }
                ui.collapsing("Preview imported rows", |ui| {
                    ScrollArea::vertical()
                        .id_salt("review rows")
                        .max_height(135.)
                        .show_rows(ui, 22., plan.deck.cards.len(), |ui, range| {
                            for i in range {
                                let c = &plan.deck.cards[i];
                                let face = |back| {
                                    &plan.deck.faces(back)[plan.deck.face_index(i, back)].name
                                };
                                ui.horizontal(|ui| {
                                    let action = if plan.kept.contains(&c.id) {
                                        "Keep"
                                    } else if plan.matched.contains(&c.id) {
                                        "Update"
                                    } else {
                                        "New"
                                    };
                                    ui.weak(action);
                                    let line = format!(
                                        "{}  ·  {}  ×{}  ·  {} / {}",
                                        c.id,
                                        c.name,
                                        c.count,
                                        face(false),
                                        face(true)
                                    );
                                    ui.add(Label::new(&line).truncate()).on_hover_text(line);
                                });
                            }
                        });
                });
                if !plan.new_templates.is_empty() {
                    ui.colored_label(
                        Color32::GOLD,
                        format!(
                            "Blank templates to create · {}",
                            plan.new_templates.join(", ")
                        ),
                    );
                }
                if !plan.removed.is_empty() {
                    ui.colored_label(
                        Color32::LIGHT_RED,
                        "These cards and their drawings will be removed",
                    );
                    ScrollArea::vertical()
                        .id_salt("removals")
                        .max_height(82.)
                        .show(ui, |ui| {
                            for card in &plan.removed {
                                ui.label(card);
                            }
                        });
                }
                true
            }
        }
    }
}

impl Studio {
    pub fn excel_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Excel", |ui| {
            let dialog = || rfd::FileDialog::new().add_filter("Excel workbook", &["xlsx"]);
            if ui.button("Import XLSX, CSV or TSV…").clicked() {
                ui.close();
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Card data", &["xlsx", "csv", "tsv"])
                    .pick_file()
                {
                    let result = fs::read(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| {
                            match path
                                .extension()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_lowercase()
                                .as_str()
                            {
                                ext @ ("csv" | "tsv") => Import::from_text(
                                    bytes,
                                    path.file_stem()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned(),
                                    if ext == "csv" { ',' } else { '\t' },
                                    self,
                                ),
                                _ => Import::open(bytes, self),
                            }
                        });
                    match result {
                        Ok(wizard) => {
                            self.columns_open = false;
                            self.excel = Some(wizard);
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            for (all, label) in [(false, "Export current deck…"), (true, "Export all decks…")] {
                if ui.button(label).clicked() {
                    ui.close();
                    let name = if all {
                        &self.state.game.name
                    } else {
                        &self.state.deck().name
                    };
                    let name =
                        name.replace(['/', '\u{5c}', ':', '*', '?', '"', '<', '>', '|'], "_");
                    if let Some(path) = dialog().set_file_name(format!("{name}.xlsx")).save_file() {
                        let decks = if all {
                            &self.state.game.decks[..]
                        } else {
                            std::slice::from_ref(self.state.deck())
                        };
                        self.status = match export(&path, decks, &self.names()) {
                            Ok(()) => format!("Exported {} · {}", decks.len(), path.display()),
                            Err(e) => format!("Excel export failed · {e}"),
                        };
                    }
                }
            }
            ui.separator();
            for (ext, sep) in [("csv", ','), ("tsv", '\t')] {
                if ui
                    .button(format!("Export deck as {}…", ext.to_uppercase()))
                    .clicked()
                {
                    ui.close();
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Delimited data", &[ext])
                        .set_file_name(format!("cards.{ext}"))
                        .save_file()
                    {
                        let contents = grid::export_text(self.state.deck(), &self.names(), sep);
                        self.status = match fs::write(&path, contents) {
                            Ok(()) => format!("Exported {}", path.display()),
                            Err(e) => e.to_string(),
                        };
                    }
                }
            }
            ui.weak("Card data only. Artwork and templates are referenced by name or ID.");
        });
    }
    pub fn excel_dialog(&mut self, ctx: &Context) {
        let Some(mut wizard) = self.excel.take() else {
            return;
        };
        let mut cancel = false;
        let mut apply = false;
        let modal = Modal::new(Id::unique("Excel import")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 70.).clamp(280., 635.));
            ScrollArea::both()
                .id_salt("excel dialog")
                .max_height((ctx.content_rect().height() - 150.).max(120.))
                .show(ui, |ui| {
                    ui.set_max_width(618.);
                    let valid = wizard.controls(ui, self);
                    ui.separator();
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancel").clicked();
                        let label = if wizard.batch.is_some() {
                            "Create selected decks"
                        } else if wizard.new_deck {
                            "Create deck"
                        } else if wizard.merge {
                            "Merge rows"
                        } else {
                            "Replace deck rows"
                        };
                        apply = ui.add_enabled(valid, Button::new(label)).clicked();
                    });
                });
        });
        if apply && let Some(batch) = wizard.batch.take() {
            self.finish();
            let before = self.state.clone();
            let first = self.state.game.decks.len();
            for (_, result, enabled) in batch {
                if enabled && let Ok(deck) = result {
                    self.state.game.decks.push(deck);
                    self.state.rows.push(0);
                }
            }
            if self.state.game.decks.len() > first {
                self.state.deck = first;
                self.end_preview();
                self.tab = Tab::Spreadsheet;
                self.panels[2] = true;
                self.tool = Tool::Card;
                self.review = false;
                self.column_edit = None;
                self.status = format!("Imported {} decks", self.state.game.decks.len() - first);
                self.editing = Some(before);
                self.finish();
                self.skip_history = true;
            }
        } else if apply && let Ok(plan) = wizard.plan {
            self.commit_excel(plan, wizard.new_deck);
        } else if !cancel && !modal.should_close() {
            self.excel = Some(wizard);
        }
    }
    fn commit_excel(&mut self, plan: Plan, new_deck: bool) {
        self.finish();
        let before = self.state.clone();
        let count = plan.deck.cards.len();
        if new_deck {
            self.state.deck = self.state.game.decks.len();
            self.state.game.decks.push(plan.deck);
            self.state.rows.push(0);
        } else {
            let selected = self.state.deck().cards.get(self.state.row()).map(|c| &c.id);
            let row = plan
                .deck
                .cards
                .iter()
                .position(|c| Some(&c.id) == selected)
                .unwrap_or(0);
            self.state.rows[self.state.deck] = row;
            self.state.game.decks[self.state.deck] = plan.deck;
        }
        self.end_preview();
        self.tab = Tab::Spreadsheet;
        self.panels[2] = true;
        self.review = false;
        self.tool = Tool::Card;
        self.status = format!("Imported {count} cards into {}", self.state.deck().name);
        self.editing = Some(before);
        self.finish();
        self.skip_history = true;
    }
}

pub fn smoke(app: &Studio, path: &Path) -> Result<(), String> {
    export(path, &app.state.game.decks, &app.names())?;
    let mut wizard = Import::open(fs::read(path).map_err(|e| e.to_string())?, app)?;
    wizard.load(app);
    let plan = wizard.plan.as_ref().map_err(Clone::clone)?;
    if plan.deck != *app.state.deck() {
        return Err("Excel round trip changed the deck".into());
    }
    Ok(())
}

pub(crate) fn exchange(
    app: &mut Studio,
    bytes: Vec<u8>,
    sheet: Option<&str>,
    new: bool,
    apply: bool,
    merge: bool,
) -> Reply {
    let mut wizard = Import::open(bytes, app)?;
    wizard.new_deck = new;
    wizard.merge = merge;
    if let Some(sheet) = sheet {
        wizard.index = wizard
            .sheets
            .iter()
            .position(|n| n == sheet)
            .ok_or_else(|| format!("Choose a worksheet from {:?}", wizard.sheets))?;
    }
    wizard.load(app);
    let plan = wizard.plan?;
    let data = serde_json::json!({"applied":apply,"sheets":wizard.sheets,"sheet":wizard.sheets[wizard.index],"deck_id":plan.deck.id,"rows":plan.deck.cards.len(),"matched":plan.matched.len(),"kept":plan.kept.len(),"updated":plan.updated,"removed":plan.removed,"created_templates":plan.new_templates});
    if apply {
        if new {
            app.state.deck = app.state.game.decks.len();
            app.state.game.decks.push(plan.deck);
            app.state.rows.push(0);
        } else {
            app.state.game.decks[app.state.deck] = plan.deck;
            app.state.rows[app.state.deck] = 0;
        }
    }
    Ok(data)
}
#[cfg(test)]
pub fn exchange_for_test(app: &mut Studio, edited: &Game) {
    let bytes = workbook(&edited.decks, &app.names()).unwrap();
    for (i, expected) in edited.decks.iter().enumerate().take(2) {
        app.state.deck = i;
        let wizard = Import::open(bytes.clone(), app).unwrap();
        app.commit_excel(wizard.plan.unwrap(), false);
        assert!(app.state.deck() == expected);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample(rows: &[&[&str]]) -> Vec<u8> {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet();
        for (i, row) in rows.iter().enumerate() {
            for (j, value) in row.iter().enumerate() {
                sheet.write_string(i as u32, j as u16, *value).unwrap();
            }
        }
        book.save_to_buffer().unwrap()
    }
    #[test]
    fn workbook_round_trip_preserves_real_deck_data() {
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        d.name = "Harbor / Islands".into();
        d.add_field("Badge", true);
        d.add_field("Count", false);
        d.add_field("Rules", false);
        d.backs.push(Template::blank(8, "Golden"));
        d.cards[0].id = "000037".into();
        d.cards[0].back = 8;
        d.cards[0].count = 15;
        d.cards[0].effect = "=SUM(A1:B3)".into();
        d.cards[0].data.insert(1, Cell::Image(Some(3)));
        d.cards[0].data.insert(2, Cell::Text("0042".into()));
        d.cards[0]
            .data
            .insert(3, Cell::Text("First line\nTwo · 三".into()));
        d.cards[1].name = d.cards[0].name.clone();
        d.cards[1].effect.clear();
        d.cards[1].id = "harbor-01".into();
        app.state.game.decks[1].name = "harbor  islands".into();
        app.state.game.decks[2].name = "A very very very long deck title \u{1f30a}".into();
        app.state.game.decks.push(Deck::blank(42));
        let path = std::env::temp_dir().join(format!(
            "cw-round-trip-{}-{}.xlsx",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        export(&path, &app.state.game.decks, &app.names()).unwrap();
        let bytes = fs::read(&path).unwrap();
        fs::remove_file(path).unwrap();
        let mut wizard = Import::open(bytes, &app).unwrap();
        assert_eq!(wizard.sheets.len(), 4);
        assert_ne!(
            wizard.sheets[0].to_lowercase(),
            wizard.sheets[1].to_lowercase()
        );
        assert!(
            wizard
                .sheets
                .iter()
                .all(|s| s.encode_utf16().count() <= 31 && !s.contains('/'))
        );
        for i in 0..4 {
            app.state.deck = i;
            let expected = app.state.deck().clone();
            app.state.game.decks[i].cards.clear();
            wizard.index = i;
            wizard.load(&app);
            let result = wizard.plan.as_ref().unwrap();
            assert!(
                result.deck == expected,
                "deck {} changed during xlsx round trip",
                i
            );
        }
    }
    #[test]
    fn remap_and_generate_ids_into_a_new_deck() {
        let mut app = Studio::new();
        let original = app.state.clone();
        let bytes = sample(&[
            &["Title", "Units", "Side", "Reverse", "Notes", "Photo"],
            &["Sun & Moon", "3", "Land", "Rare", "hello", "Sunpass"],
            &["Sun & Moon", "2", "land", "Rare", "", ""],
            &["", "", "", "", "", ""],
            &["River", "", "Land", "Blue", "", "Jade Falls"],
        ]);
        let mut wizard = Import::open(bytes, &app).unwrap();
        wizard.new_deck = true;
        wizard.load(&app);
        wizard.generate = Some(0);
        let table = wizard.table.as_mut().unwrap();
        for (c, r) in table.columns.iter_mut().zip([
            Role::Name,
            Role::Count,
            Role::Front,
            Role::Back,
            Role::Text,
            Role::Image,
        ]) {
            c.role = r;
        }
        wizard.refresh(&app);
        let plan = wizard.plan.unwrap();
        assert_eq!(plan.new_templates.len(), 3);
        assert_eq!(plan.deck.cards.len(), 3);
        assert_eq!(plan.deck.cards[1].id, "sun-moon-2");
        assert_eq!(plan.deck.cards[2].count, 1);
        assert_eq!(plan.deck.cards[0].template, plan.deck.cards[1].template);
        assert!(matches!(plan.deck.cards[1].data[&2], Cell::Image(None)));
        assert!(matches!(plan.deck.cards[2].data[&2], Cell::Image(Some(1))));
        app.commit_excel(plan, true);
        assert_eq!(app.state.deck, 3);
        assert!(app.state.game.valid(&HashSet::new()));
        app.history(true);
        assert!(app.state.same_document(&original));
        app.history(false);
        assert_eq!(app.state.deck().cards[0].count, 3);
    }
    #[test]
    fn matched_rows_preserve_ink_and_unmapped_values() {
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        d.cards[0].ink.push(Line {
            pressure: vec![],
            color: [1, 2, 3],
            width: 3.,
            points: vec![[1., 5.]],
        });
        d.cards[0].back_ink = d.cards[0].ink.clone();
        d.add_field("Cost", false);
        d.cards[0].data.insert(1, Cell::Text("Ten".into()));
        let before = app.state.clone();
        let bytes = sample(&[
            &["ID", "Count", "Front Style", "Back Style"],
            &["1", "7", "#1", "Default back"],
        ]);
        let plan = Import::open(bytes, &app).unwrap().plan.unwrap();
        assert_eq!(plan.updated, 1);
        assert_eq!(plan.removed.len(), 5);
        assert!(app.state.same_document(&before));
        app.commit_excel(plan, false);
        let mut expected = before.deck().cards[0].clone();
        expected.count = 7;
        expected.template = 1;
        assert!(app.state.deck().cards[0] == expected);
        app.history(true);
        assert!(app.state.same_document(&before));
    }
    #[test]
    fn generated_ids_leave_explicit_ids_available() {
        let app = Studio::new();
        let bytes = sample(&[&["ID", "Name"], &["", "Moon"], &["moon", "Sun"]]);
        let plan = Import::open(bytes, &app).unwrap().plan.unwrap();
        assert_eq!(plan.deck.cards[0].id, "moon-2");
        assert_eq!(plan.deck.cards[1].id, "moon");
    }
    #[test]
    fn invalid_imports_are_blocked_before_commit() {
        let app = Studio::new();
        for (header, value) in [
            ("Copies", "0"),
            ("Count", "3.5"),
            ("Artwork", "Missing.png"),
            ("Back Style", "#567"),
            ("ID", "1"),
        ] {
            let bytes = sample(&[&["ID", header], &["1", value]]);
            assert!(Import::open(bytes, &app).unwrap().plan.is_err());
        }
        let bytes = sample(&[&["ID", "Name"], &["007", "Name"], &["007", "Another"]]);
        assert!(
            Import::open(bytes, &app)
                .unwrap()
                .plan
                .err()
                .unwrap()
                .contains("Row 3")
        );
        assert!(Import::open(vec![0, 1], &app).is_err());
    }
    #[test]
    fn single_sheet_import_dialog_renders_without_editing_the_project() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        let bytes = workbook(std::slice::from_ref(app.state.deck()), &app.names()).unwrap();
        let wizard = Import::open(bytes, &app).unwrap();
        assert_eq!(wizard.sheets.len(), 1);
        app.excel = Some(wizard);
        let before = app.state.clone();
        for _ in 0..2 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 720.))),
                    ..Default::default()
                },
                |ui| app.excel_dialog(ui.ctx()),
            );
            output.textures_delta.clear();
        }
        assert!(app.excel.is_some() && before.same_document(&app.state));
    }
}

#[test]
fn import_delimited_merge_preserves_omitted_and_custom_values() {
    let mut app = Studio::new();
    let d = &mut app.state.game.decks[0];
    d.add_field("Tier", false);
    let field = d.fields.last().unwrap().id;
    d.cards[0]
        .data
        .insert(field, Cell::Text("one,\"two\"\r\nthree".into()));
    d.cards[0].id = "00023".into();
    for sep in [',', '\t'] {
        let data = grid::export_text(app.state.deck(), &app.names(), sep);
        let plan = Import::from_text(data.into_bytes(), "Round trip".into(), sep, &app)
            .unwrap()
            .plan
            .unwrap();
        assert!(plan.deck == *app.state.deck());
    }
    let mut import = Import::from_text(
        b"ID,Name\n00023,Change\n00024,Additional".to_vec(),
        "Merge".into(),
        ',',
        &app,
    )
    .unwrap();
    import.merge = true;
    import.refresh(&app);
    let plan = import.plan.unwrap();
    let d = app.state.deck();
    assert_eq!(plan.kept.len(), d.cards.len() - 1);
    assert!(plan.removed.is_empty());
    assert!(plan.deck.cards[1..d.cards.len()] == d.cards[1..]);
    assert_eq!(plan.deck.cards[0].name, "Change");
    assert_eq!(plan.deck.cards.last().unwrap().id, "00024");
    assert!(plan.deck.cards[0].data == d.cards[0].data);
}

#[test]
fn multi_sheet_review_keeps_destination_untouched() {
    let app = Studio::new();
    let book = workbook(&app.state.game.decks, &app.names()).unwrap();
    let mut wizard = Import::open(book, &app).unwrap();
    wizard.review_sheets(&app);
    let batch = wizard.batch.unwrap();
    assert_eq!(batch.len(), 3);
    for ((_, d, selected), original) in batch.into_iter().zip(app.state.game.decks.iter()) {
        let deck = d.unwrap();
        assert!(selected);
        assert_eq!(deck.cards.len(), original.cards.len());
        assert!(app.state.game.index_of(deck.id).is_err());
    }
}
