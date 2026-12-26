use super::*;
use std::collections::{HashMap, HashSet};

type Names = BTreeMap<usize, String>;
type Point = [usize; 2];

pub(super) fn value(d: &Deck, row: usize, col: usize, names: &Names) -> String {
    let c = &d.cards[row];
    let asset = |id| excel::reference(id, names.iter().map(|(&id, n)| (id, n.as_str())));
    match col {
        0 => c.id.clone(),
        1 => c.name.clone(),
        2 => c.count.to_string(),
        3 => c.effect.clone(),
        4 | 5 => excel::reference(
            c.face(col == 5),
            d.faces(col == 5).iter().map(|t| (t.id, t.name.as_str())),
        ),
        6 => asset(c.art),
        _ => match &c.data[&d.fields[col - 7].id] {
            Cell::Text(v) => v.clone(),
            Cell::Image(id) => id.map_or_else(String::new, asset),
        },
    }
}

pub(super) fn export_text(d: &Deck, names: &Names, sep: char) -> String {
    let mut headers: Vec<_> = d
        .sheet_columns()
        .into_iter()
        .take(7)
        .map(|(_, n, _)| n)
        .collect();
    for f in &d.fields {
        headers.push(format!(
            "[{}] {}",
            if f.image { "Image" } else { "Text" },
            f.name
        ));
    }
    let n = headers.len();
    delimited::encode(
        std::iter::once(headers)
            .chain((0..d.cards.len()).map(|i| (0..n).map(|j| value(d, i, j, names)).collect())),
        sep,
    )
}

fn set_value(d: &mut Deck, row: usize, j: usize, v: &str, names: &Names) -> Result<(), String> {
    if j == 4 || j == 5 {
        let back = j == 5;
        let mut matches = d.faces(back).iter().filter(|f| {
            if let Some(id) = v
                .trim()
                .strip_prefix('#')
                .and_then(|s| s.parse::<usize>().ok())
            {
                f.id == id
            } else {
                f.name.eq_ignore_ascii_case(v.trim())
            }
        });
        let id = matches
            .next()
            .ok_or("Unknown template. Use a name or #ID")?
            .id;
        if matches.next().is_some() {
            return Err("Ambiguous name. Use #ID".into());
        }
        d.assign(row, back, id);
        return Ok(());
    }
    let c = &mut d.cards[row];
    match j {
        0 => {
            if v.trim().is_empty() || v.contains(['\t', '\n', '\r']) {
                return Err("Invalid card ID".into());
            }
            c.id = v.trim().to_owned();
        }
        1 => c.name = v.into(),
        2 => {
            c.count = v
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or("Expected a positive copy count")?
        }
        3 => c.effect = v.into(),
        6 => c.art = excel::image_id(names, v)?.ok_or("Artwork is required")?,
        _ => {
            let f = &d.fields[j - 7];
            c.data.insert(
                f.id,
                if f.image {
                    Cell::Image(excel::image_id(names, v)?)
                } else {
                    Cell::Text(v.into())
                },
            );
        }
    }
    Ok(())
}

// Apply against a frozen list of visible rows. A sort or filter may depend on the edited cells.
fn paste(
    d: &mut Deck,
    rows: &[usize],
    start: Point,
    block: &[Vec<String>],
    names: &Names,
) -> Result<usize, String> {
    let [y, x] = start;
    let w = block.first().map_or(0, Vec::len);
    let cols = d.sheet_columns();
    if w == 0 || block.iter().any(|r| r.len() != w) {
        return Err("Choose a rectangular range".into());
    }
    if x + w > cols.len() || y + block.len() > rows.len() {
        return Err(
            "Paste exceeds visible rows or columns. Add cards or clear filters first.".into(),
        );
    }
    let mut next = d.clone();
    let mut ids = HashMap::new();
    for (dy, line) in block.iter().enumerate() {
        let i = rows[y + dy];
        for (dx, v) in line.iter().enumerate() {
            let j = x + dx;
            set_value(&mut next, i, j, v, names).map_err(|e| {
                format!(
                    "Row {} · {} · {} · {e}",
                    y + dy + 1,
                    d.cards[i].id,
                    cols[j].1
                )
            })?;
        }
        if x == 0 {
            ids.insert(d.cards[i].id.clone(), next.cards[i].id.clone());
        }
    }
    if !ids.is_empty() {
        let mut used = HashSet::new();
        for (row, c) in next.cards.iter().enumerate() {
            if !used.insert(&c.id) {
                return Err(format!(
                    "Duplicate card ID “{}” in ID column at deck row {}",
                    c.id,
                    row + 1
                ));
            }
        }
        for local in next.overrides() {
            for (key, v) in std::mem::take(local) {
                local.insert(ids.get(&key).cloned().unwrap_or(key), v);
            }
        }
        for ink in next.image_ink() {
            let old = std::mem::take(ink);
            for (key, lines) in old {
                ink.insert(ids.get(&key).cloned().unwrap_or(key), lines);
            }
        }
    }
    *d = next;
    Ok(w * block.len())
}

#[derive(Default)]
pub(super) struct View {
    deck: Option<usize>,
    columns: Vec<usize>,
    row_key: Option<u64>,
    pub range: bool,
    query: String,
    filters: BTreeMap<usize, String>,
    sort: Option<(usize, bool)>,
    anchor: Option<Point>,
    cursor: Option<Point>,
    reveal: bool,
    dragging: bool,
    draft: Option<String>,
    focus: bool,
}

impl View {
    fn filtered(&self) -> bool {
        !self.query.is_empty() || !self.filters.is_empty()
    }
    pub fn transformed(&self) -> bool {
        self.filtered() || self.sort.is_some()
    }
    fn clear_selection(&mut self) {
        self.cursor = None;
        self.anchor = None;
        self.dragging = false;
        self.draft = None;
    }
    fn bounds(&self) -> Option<(Point, Point)> {
        let [a, b] = self.anchor?;
        let [c, d] = self.cursor?;
        Some(([a.min(c), b.min(d)], [a.max(c), b.max(d)]))
    }
    fn select(&mut self, p: Point, extend: bool) {
        if self.anchor.is_none() || !extend {
            self.anchor = Some(p);
        }
        self.cursor = Some(p);
        self.draft = None;
    }
    pub fn order(&self, d: &Deck, names: &Names) -> Vec<usize> {
        let mut rows: Vec<_> = (0..d.cards.len()).collect();
        if self.filtered() {
            let q = self.query.to_lowercase();
            rows.retain(|&i| {
                self.filters.iter().all(|(&j, v)| {
                    value(d, i, j, names)
                        .to_lowercase()
                        .contains(&v.to_lowercase())
                }) && (q.is_empty()
                    || (0..7 + d.fields.len())
                        .any(|j| value(d, i, j, names).to_lowercase().contains(&q)))
            });
        }
        if let Some((j, desc)) = self.sort {
            if j == 2 {
                rows.sort_by(|&a, &b| {
                    let cmp = d.cards[a].count.cmp(&d.cards[b].count);
                    if desc { cmp.reverse() } else { cmp }
                });
            } else {
                let keys: HashMap<_, _> = rows
                    .iter()
                    .map(|&i| (i, value(d, i, j, names).to_lowercase()))
                    .collect();
                rows.sort_by(|a, b| {
                    let cmp = keys[a].cmp(&keys[b]);
                    if desc { cmp.reverse() } else { cmp }
                });
            }
        }
        rows
    }

    pub fn sync(&mut self, d: &Deck) {
        if self.deck != Some(d.id) {
            *self = Self {
                deck: Some(d.id),
                ..Self::default()
            };
        }
        if !self
            .columns
            .iter()
            .copied()
            .eq(d.fields.iter().map(|f| f.id))
        {
            self.columns = d.fields.iter().map(|f| f.id).collect();
            self.filters.clear();
            self.sort = None;
            self.clear_selection();
        }
        let cols = d.fields.len() + 7;
        self.filters.retain(|&k, _| k < cols);
        self.sort = self.sort.filter(|(k, _)| *k < cols);
        if self
            .cursor
            .into_iter()
            .chain(self.anchor)
            .any(|[i, j]| i >= d.cards.len() || j >= cols)
        {
            self.clear_selection();
        }
    }

    pub fn toolbar(&mut self, ui: &mut Ui, d: &Deck) {
        self.sync(d);
        if ui
            .toggle_value(&mut self.range, "Range")
            .on_hover_text("Select cell blocks for copy, paste and fill")
            .changed()
        {
            self.clear_selection();
        }
        if ui
            .add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Find cards")
                    .desired_width(108.),
            )
            .changed()
        {
            self.clear_selection();
        }
        if self.transformed() && ui.small_button("Reset view").clicked() {
            self.filters.clear();
            self.query.clear();
            self.sort = None;
            self.clear_selection();
        }
    }

    pub fn header(&mut self, ui: &mut Ui, j: usize, rect: Rect, name: &str) {
        if !rect.is_positive() {
            return;
        }
        let response = ui
            .interact(rect, ui.scope_id().with(("sort", j)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{name} · Click to sort or right-click to filter. Print order stays unchanged."
            ));
        if response.clicked() {
            self.sort = match self.sort {
                Some((k, false)) if j == k => Some((j, true)),
                Some((k, true)) if j == k => None,
                _ => Some((j, false)),
            };
            self.clear_selection();
        }
        response.context_menu(|ui| {
            ui.label(format!("Filter {name}"));
            let mut filter = self.filters.get(&j).cloned().unwrap_or_default();
            if ui
                .add(TextEdit::singleline(&mut filter).hint_text("Contains…"))
                .changed()
            {
                if filter.is_empty() {
                    self.filters.remove(&j);
                } else {
                    self.filters.insert(j, filter);
                }
                self.clear_selection();
            }
            if ui.button("Clear filter").clicked() {
                self.filters.remove(&j);
                self.clear_selection();
                ui.close();
            }
        });
        let suffix = match self.sort {
            Some((k, desc)) if k == j => {
                if desc {
                    " ▼"
                } else {
                    " ▲"
                }
            }
            _ => "",
        };
        let color = if self.filters.contains_key(&j) {
            PURPLE
        } else {
            Color32::LIGHT_GRAY
        };
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .text(
                rect.left_center() + vec2(1., 0.),
                Align2::LEFT_CENTER,
                format!("{name}{suffix}"),
                studio_font(13., true),
                color,
            );
    }
}

impl View {
    fn block(&self, d: &Deck, rows: &[usize], names: &Names) -> Vec<Vec<String>> {
        let Some(([y, x], [end, last])) = self.bounds() else {
            return vec![];
        };
        rows[y..=end]
            .iter()
            .map(|&i| (x..=last).map(|j| value(d, i, j, names)).collect())
            .collect()
    }

    pub fn controls(
        &mut self,
        ui: &mut Ui,
        d: &mut Deck,
        names: &Names,
        rows: &[usize],
        row: &mut usize,
        status: &mut String,
    ) -> Id {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut key = DefaultHasher::new();
        for &i in rows {
            d.cards[i].id.hash(&mut key);
        }
        let fingerprint = key.finish();
        if self
            .row_key
            .replace(fingerprint)
            .is_some_and(|old| old != fingerprint)
        {
            self.clear_selection();
        }
        let id = ui.make_persistent_id(("cell range", d.id));
        if self
            .cursor
            .into_iter()
            .chain(self.anchor)
            .any(|[i, _]| i >= rows.len())
        {
            self.clear_selection();
        }
        if !self.range {
            if self.transformed() {
                ui.weak(format!(
                    "{} of {} cards · View only · Right-click a header to filter",
                    rows.len(),
                    d.cards.len()
                ));
            }
            return id;
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = false;
        }
        let mut copy = false;
        let mut fill = false;
        let mut incoming = None;
        let mut editing = self.draft.take();
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!(
                "{} visible · {} hidden",
                rows.len(),
                d.cards.len() - rows.len()
            ));
            if let Some(([y, x], [end, last])) = self.bounds() {
                if let Some(draft) = &mut editing {
                    let field = ui.add(TextEdit::singleline(draft).desired_width(220.));
                    if self.focus {
                        field.request_focus();
                        self.focus = false;
                    }
                    if ui.button("Apply").clicked()
                        || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                    {
                        incoming = Some(Ok(vec![vec![draft.clone()]]));
                    }
                    cancel =
                        ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape));
                } else {
                    ui.label(format!("{} × {}", end - y + 1, last - x + 1));
                    copy = ui.small_button("Copy").clicked();
                    if ui.small_button("Edit").clicked() {
                        let [r, c] = self.cursor.unwrap();
                        editing = Some(value(d, rows[r], c, names));
                        self.focus = true;
                    }
                    fill = ui
                        .add_enabled(
                            y != end && x != 0,
                            Button::new(format!("Fill down · {} cards", end - y)),
                        )
                        .on_hover_text("Repeat the top row across visible selected rows")
                        .clicked();
                    ui.weak("Ctrl+V to paste");
                }
            } else {
                ui.weak("Drag or Shift-click to select · Double-click to edit");
            }
        });
        let focus = ui.interact(
            ui.available_rect_before_wrap(),
            id,
            Sense::focusable_noninteractive(),
        );
        if focus.has_focus()
            && editing.is_none()
            && let Some([mut r, mut c]) = self.cursor
        {
            let cols = d.fields.len() + 7;
            for event in ui.input(|i| i.events.clone()) {
                match event {
                    Event::Copy => copy = true,
                    Event::Paste(text) => incoming = Some(delimited::parse(&text, '\t')),
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        let extend = modifiers.shift;
                        match key {
                            Key::Escape => {
                                self.clear_selection();
                                focus.surrender_focus();
                                break;
                            }
                            Key::F2 => {
                                editing = Some(value(d, rows[r], c, names));
                                self.focus = true;
                                break;
                            }
                            Key::ArrowUp => r = r.saturating_sub(1),
                            Key::ArrowDown => r = (r + 1).min(rows.len() - 1),
                            Key::ArrowLeft => c = c.saturating_sub(1),
                            Key::ArrowRight => c = (c + 1).min(cols - 1),
                            Key::Enter => {
                                r = if extend {
                                    r.saturating_sub(1)
                                } else {
                                    (r + 1).min(rows.len() - 1)
                                }
                            }
                            Key::Tab => {
                                let i = r * cols + c;
                                let next = if extend {
                                    i.saturating_sub(1)
                                } else {
                                    (i + 1).min(rows.len() * cols - 1)
                                };
                                r = next / cols;
                                c = next % cols;
                            }
                            _ => continue,
                        }
                        self.select([r, c], extend && !matches!(key, Key::Tab | Key::Enter));
                        self.reveal = true;
                        *row = rows[r];
                    }
                    _ => {}
                }
            }
        }
        if copy {
            ui.ctx()
                .copy_text(delimited::encode(self.block(d, rows, names), '\t'));
        }
        if let Some((start, end)) = self.bounds() {
            if fill {
                let block = self.block(d, rows, names);
                incoming = Some(Ok(vec![block[0].clone(); block.len()]));
            }
            if let Some(incoming) = incoming {
                let origin = if editing.is_some() {
                    self.cursor.unwrap()
                } else {
                    start
                };
                let result = incoming.and_then(|mut values| {
                    if editing.is_none()
                        && values.len() == 1
                        && values[0].len() == 1
                        && start != end
                    {
                        values = vec![
                            vec![values[0][0].clone(); end[1] - start[1] + 1];
                            end[0] - start[0] + 1
                        ];
                    }
                    paste(d, rows, origin, &values, names)
                });
                match result {
                    Ok(n) => {
                        *status = format!("{n} cells applied · Ctrl+Z to undo");
                        editing = None;
                        Self::focus_grid(ui, id);
                        if self.transformed() {
                            self.clear_selection();
                        }
                    }
                    Err(e) => *status = e,
                }
            }
        }
        self.draft = if cancel {
            Self::focus_grid(ui, id);
            None
        } else {
            editing
        };
        id
    }
    fn focus_grid(ui: &Ui, id: Id) {
        ui.memory_mut(|m| {
            m.request_focus_with_filter(
                id,
                EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            )
        });
    }
    pub fn range_cell(&mut self, ui: &mut Ui, id: Id, p: Point, text: &str) -> Response {
        let rect = ui.max_rect();
        let response = ui
            .interact(
                rect,
                ui.scope_id().with("range cell"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::Cell);
        if response.clicked() || response.drag_started() {
            Self::focus_grid(ui, id);
            self.select(p, ui.input(|i| i.modifiers.shift));
            self.dragging = response.drag_started();
            if response.double_clicked() {
                self.draft = Some(text.into());
                self.focus = true;
            }
        }
        if self.dragging && ui.rect_contains_pointer(rect) {
            self.select(p, true);
        }
        if let Some(([a, b], [c, d])) = self.bounds()
            && (a..=c).contains(&p[0])
            && (b..=d).contains(&p[1])
        {
            ui.painter()
                .rect_filled(rect, 2., Color32::from_rgba_unmultiplied(150, 110, 255, 60));
            if self.cursor == Some(p) {
                ui.painter()
                    .rect_stroke(rect, 2., Stroke::new(2., PURPLE), StrokeKind::Inside);
            }
        }
        ui.painter().text(
            rect.left_center() + vec2(5., 0.),
            Align2::LEFT_CENTER,
            text.lines().next().unwrap_or_default(),
            studio_font(14., false),
            ui.visuals().text_color(),
        );
        response.on_hover_text(text)
    }
    pub fn scroll_to_selection(
        &mut self,
        ui: &Ui,
        origin: Pos2,
        widths: &[f32],
        height: f32,
        header: f32,
    ) {
        if std::mem::take(&mut self.reveal)
            && let Some([r, c]) = self.cursor
        {
            let left = widths[..c].iter().sum::<f32>();
            let right = left + widths[c];
            ui.scroll_to_rect(
                Rect::from_min_max(
                    origin + vec2((left - widths[0]).max(0.), height * r as f32),
                    origin + vec2(right, height * (r + 1) as f32 + header),
                ),
                None,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtered_sorted_paste_is_atomic_and_print_order_is_stable() {
        let app = Studio::new();
        let mut d = app.state.deck().clone();
        let names = app.names();
        d.cards[0].name = "Bronze Z".into();
        d.cards[2].name = "Bronze A".into();
        let before = d.clone();
        let view = View {
            filters: BTreeMap::from([(1, "bronze".into())]),
            sort: Some((1, false)),
            ..View::default()
        };
        let rows = view.order(&d, &names);
        assert_eq!(rows, vec![2, 0]);
        let block = delimited::parse("001\talpha\t1\t\"A\nB\"\r\n002\tbeta\t2\tC", '\t').unwrap();
        for (col, invalid) in [(0, "001"), (2, "0"), (4, "Unknown face"), (6, "#999999")] {
            let mut bad = block.clone();
            if col > 3 {
                bad = vec![vec![value(&d, 2, col, &names)], vec![invalid.to_string()]];
            } else {
                bad[1][col] = invalid.into();
            }
            assert!(
                paste(
                    &mut d,
                    &rows,
                    [0, if col > 3 { col } else { 0 }],
                    &bad,
                    &names
                )
                .is_err()
            );
            assert!(before == d);
        }
        paste(&mut d, &rows, [0, 0], &block, &names).unwrap();
        assert!(d.cards[1] == before.cards[1]);
        assert_eq!(d.cards[2].id, "001");
        assert_eq!(d.cards[0].id, "002");
        assert_eq!(d.cards[2].effect, "A\nB");
    }
    #[test]
    fn keyboard_range_selection_paste_and_cancel() {
        let mut app = Studio::new();
        app.grid.sync(app.state.deck());
        app.grid.range = true;
        let ctx = Context::default();
        setup(&ctx);
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(980., 450.))),
                    ..Default::default()
                },
                |ui| app.spreadsheet(ui, &app.names()),
            );
            output.textures_delta.clear();
            (
                app.grid.cursor,
                app.state.deck().cards[0].name.clone(),
                app.state.deck().cards[1].name.clone(),
            )
        };
        let key = |key, shift| Event::Key {
            key,
            pressed: true,
            physical_key: None,
            repeat: false,
            modifiers: Modifiers {
                shift,
                ..Default::default()
            },
        };
        let pos = pos2(125., 74.);
        for pressed in [None, Some(true), Some(false)] {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                });
            }
            frame(events);
        }
        assert_eq!(frame(vec![]).0, Some([0, 1]));
        assert_eq!(frame(vec![key(Key::ArrowDown, true)]).0, Some([1, 1]));
        let (_, one, two) = frame(vec![Event::Paste("Edited".into())]);
        assert_eq!((one, two), ("Edited".into(), "Edited".into()));
        assert_eq!(frame(vec![key(Key::Tab, false)]).0, Some([1, 2]));
        assert_eq!(frame(vec![key(Key::Enter, false)]).0, Some([2, 2]));
        assert_eq!(frame(vec![key(Key::Escape, false)]).0, None);
    }
}
