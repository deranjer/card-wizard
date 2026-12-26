use super::*;

pub(super) enum Action {
    Insert(usize),
    Duplicate,
    Transfer,
    Delete,
    Change(String),
    Move(usize),
}
pub(super) struct Request {
    index: usize,
    action: Action,
}

pub(super) fn menu(
    response: &Response,
    index: usize,
    id: &str,
    len: usize,
    request: &mut Option<Request>,
) {
    use Action::*;
    response.context_menu(|ui| {
        ui.set_max_width(250.);
        ui.add(Label::new(RichText::new(id).strong()).truncate());
        ui.weak(format!("Card {} of {len}", index + 1));
        let mut result = None;
        if ui.button("Duplicate card").clicked() {
            result = Some(Duplicate);
        }
        if ui.button("Copy to another deck…").clicked() {
            result = Some(Transfer);
        }
        if ui.button("Insert before").clicked() {
            result = Some(Insert(index));
        }
        if ui.button("Insert after").clicked() {
            result = Some(Insert(index + 1));
        }
        ui.menu_button("Move to…", |ui| {
            let key = ui.make_persistent_id(("move", id));
            let mut dest = ui
                .data(|d| d.get_temp::<usize>(key))
                .unwrap_or(index + 1)
                .clamp(1, len);
            ui.label("Position in print order");
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut dest).range(1..=len));
                if ui.button("Move").clicked() {
                    result = Some(Move(dest - 1));
                }
            });
            ui.data_mut(|d| d.insert_temp(key, dest));
            for (name, to) in [
                ("First", 0),
                ("Previous", index.saturating_sub(1)),
                ("Next", (index + 1).min(len - 1)),
                ("Last", len - 1),
            ] {
                if ui.add_enabled(index != to, Button::new(name)).clicked() {
                    result = Some(Move(to));
                }
            }
        });
        ui.menu_button("Change ID…", |ui| {
            ui.set_width(225.);
            let key = ui.make_persistent_id(("rename", id));
            let mut draft = ui
                .data(|d| d.get_temp::<String>(key))
                .unwrap_or_else(|| id.to_owned());
            let field = ui.text_edit_singleline(&mut draft);
            ui.weak("Update existing workbook IDs to match before importing again.");
            if ui.button("Change ID").clicked()
                || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                result = Some(Change(draft));
                ui.data_mut(|d| d.remove::<String>(key));
            } else {
                ui.data_mut(|d| d.insert_temp(key, draft));
            }
        });
        ui.separator();
        ui.menu_button("Delete card…", |ui| {
            ui.set_max_width(210.);
            ui.label(format!("Remove {id} and its drawings from this deck?"));
            if ui.button("Delete card").clicked() {
                result = Some(Delete);
            }
        });
        if let Some(action) = result {
            *request = Some(Request { index, action });
            ui.close();
        }
    });
}

impl Studio {
    pub(super) fn apply_card_request(&mut self, request: Request) {
        use Action::*;
        let Request { index, action } = request;
        let di = self.state.deck;
        let current = self.state.rows[di];
        let deck = &mut self.state.game.decks[di];
        let next = match action {
            Transfer => {
                self.start_transfer(transfer::Source::Card(index));
                return;
            }
            Insert(at) => {
                deck.add_card();
                let new = deck.cards.pop().unwrap();
                deck.cards.insert(at, new);
                Ok(at)
            }
            Duplicate => Ok(deck.duplicate_card(index)),
            Delete => Ok(deck.delete_rows(&[index], current)),
            Change(id) => deck.change_card_id(index, &id).map(|_| current),
            Move(to) => deck.move_card(index, to, current),
        };
        match next {
            Ok(row) => {
                self.state.rows[di] = row;
                self.end_preview();
                self.tool = Tool::Card;
                self.status = "Card updated · Ctrl+Z to undo".into();
            }
            Err(message) => self.status = message,
        }
    }
}
