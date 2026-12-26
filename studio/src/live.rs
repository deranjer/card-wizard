use super::*;
use crate::transport::Link;
use commands::*;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    deck_id: usize,
    offset: Option<usize>,
    limit: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Select {
    deck_id: usize,
    card_id: String,
    #[serde(default)]
    back: bool,
}
fn parse<T: serde::de::DeserializeOwned>(input: Value) -> Result<T, String> {
    serde_json::from_value(input).map_err(|e| e.to_string())
}

impl Studio {
    pub fn toggle_live(&mut self, ctx: &Context) {
        if self.live.take().is_some() {
            self.status = "Live editing disconnected".into();
            return;
        }
        if let Err(e) = std::fs::create_dir_all(self.folder()) {
            self.status = format!("Cannot create exchange folder · {e}");
            return;
        }
        let ctx = ctx.clone();
        match Link::start(move || ctx.request_repaint()) {
            Ok(link) => {
                self.live = Some(link);
                self.status = "MCP enabled · Local edits are undoable".into();
            }
            Err(e) => self.status = format!("Cannot enable live editing · {e}"),
        }
    }
    pub fn poll_live(&mut self, ctx: &Context) {
        let Some(mut link) = self.live.take() else {
            return;
        };
        link.poll(|call, link, reply| {
            let busy = self.confirm.is_some()
                || self.job.is_some()
                || self.excel.is_some()
                || self.fill.is_some()
                || self.transfer.is_some()
                || self.library.busy()
                || self.columns_open
                || self.drag.is_some()
                || ctx.text_edit_focused()
                || ctx.input(|i| i.pointer.any_down() || i.viewport().close_requested());
            let revision = link.revision();
            if outputs::handles(&call.name) {
                let state = self.state.clone();
                let folder = self.folder();
                std::thread::spawn(move || {
                    let _ = reply.send(outputs::run(&state, call, &revision, &folder));
                });
            } else {
                let answer = self.dispatch(ctx, call, &revision, busy).map(|mut result| {
                    if result.changed {
                        link.changed();
                    }
                    result.data["revision"] = json!(link.revision());
                    result.data
                });
                let _ = reply.send(answer);
            }
        });
        self.live = Some(link);
    }
    fn summary(&self) -> Value {
        let s = &self.state;
        let faces = |ts: &[Template]| {
            ts.iter()
                .map(|t| json!({"id":t.id,"name":t.name,"layers":t.layers.len()}))
                .collect::<Vec<_>>()
        };
        let decks=s.game.decks.iter().map(|d|json!({"id":d.id,"name":d.name,"cards":d.cards.len(),"fields":d.fields,
 "fronts":faces(&d.templates),"backs":faces(&d.backs),"default_front":d.default_front,"default_back":d.default_back})).collect::<Vec<_>>();
        json!({"name":s.game.name,"file":self.path.as_ref().and_then(|p|p.file_name()).map(|v|v.to_string_lossy()),"exchange_folder":self.folder(),"unsaved":self.dirty,"decks":decks,"artwork":self.names(),
 "selection":{"deck_id":s.deck().id,"card_id":s.deck().cards.get(s.row()).map(|c|&c.id),"back":s.back,"preview":s.preview}})
    }
    fn page(&self, p: Page) -> Reply {
        let d = &self.state.game.decks[self.state.game.index_of(p.deck_id)?];
        let offset = p.offset.unwrap_or(0);
        let limit = p.limit.unwrap_or(50);
        if !(1..=200).contains(&limit) {
            return Err("Limit must be between 1 and 200".into());
        }
        let cards=d.cards.iter().skip(offset).take(limit).map(|c|{
 let fields=d.fields.iter().map(|f|(f.name.clone(),match &c.data[&f.id]{Cell::Text(t)=>json!(t),Cell::Image(id)=>json!(id)})).collect::<serde_json::Map<_,_>>();
 json!({"id":c.id,"name":c.name,"effect":c.effect,"front":c.template,"back":c.back,"art":c.art,"count":c.count,"fields":fields})
 }).collect::<Vec<_>>();
        Ok(json!({"deck_id":d.id,"offset":offset,"total":d.cards.len(),"cards":cards}))
    }
    fn focus_row(&mut self, index: usize, row: usize, back: bool) {
        self.state.deck = index;
        self.state.rows[index] = row;
        self.state.back = back;
        self.column_edit = None;
        self.end_preview();
        self.review = false;
        self.full = false;
        self.panels[1] = true;
        self.tool = Tool::Card;
    }
    #[cfg(test)]
    fn handle(&mut self, call: Call, rev: &str, busy: bool) -> Result<Outcome, String> {
        self.dispatch(&Context::default(), call, rev, busy)
    }
    fn dispatch(
        &mut self,
        ctx: &Context,
        call: Call,
        rev: &str,
        busy: bool,
    ) -> Result<Outcome, String> {
        catalog::validate(&call)?;
        let n = call.name.as_str();
        let a = &call.arguments;
        if let Some(data) = self.inspect(n, a)? {
            return Ok(Outcome::read(data));
        }
        if matches!(
            n,
            "get_project"
                | "list_cards"
                | "select_card"
                | "create_deck"
                | "rename_deck"
                | "add_column"
                | "add_cards"
                | "update_cards"
                | "update_cells"
        ) {
            let mut call = call;
            if call.name == "update_cells" {
                call.name = "update_cards".into();
            }
            return self.basic(call, rev, busy);
        }
        check_revision(a, rev)?;
        if busy {
            return Err("Finish the current edit or dialog before changing Studio.".into());
        }
        self.finish();
        match n {
            "undo" | "redo" => {
                let back = n == "undo";
                if (if back { &self.undo } else { &self.redo }).is_empty() {
                    return Err(format!("Nothing to {n}"));
                }
                self.history(back);
                self.status = format!("MCP · {n}");
                return Ok(Outcome {
                    changed: true,
                    data: self.summary(),
                });
            }
            "show_panel" | "focus_layer" => {
                self.workspace(n, a)?;
                return Ok(Outcome::read(self.selection()));
            }
            "open_project" | "create_project" => {
                if self.dirty {
                    return Err("Save the current project before switching.".into());
                }
                let root = self.folder();
                if n == "open_project" {
                    let path = exchange_path(&root, a, &["cwstudio"], false)?;
                    self.open_from(ctx, &path)?;
                } else {
                    self.swap_project(Self::with_game(Game {
                        name: label(a)?,
                        decks: vec![Deck::blank(1)],
                    }));
                    self.saved.game.decks.clear();
                    self.dirty = true;
                    self.tool = Tool::Card;
                }
                self.exchange = Some(root);
                return Ok(Outcome {
                    changed: true,
                    data: self.summary(),
                });
            }
            "save_project" => {
                let path = exchange_path(&self.folder(), a, &["cwstudio"], true)?;
                self.save_to(&path)?;
                return Ok(Outcome::read(json!({"saved":path})));
            }
            _ => {}
        }
        let original = self.state.clone();
        let dirty = self.dirty;
        let result=self.mutate(ctx,n,a).and_then(|data|{
 if self.state.game.valid(&self.state.assets.iter().map(|a|a.id).collect()){Ok(data)}
 else{Err("Invalid design or references. Check dimensions, artwork, field and template IDs, and polygon vertices.".into())}
 });
        match result {
            Err(e) => {
                self.state = original;
                self.dirty = dirty;
                Err(e)
            }
            Ok(data) => {
                let changed = !self.state.same_document(&original);
                if changed {
                    self.editing = Some(original);
                    self.finish();
                    self.column_edit = None;
                    self.extra.clear();
                    self.drag = None;
                    self.vertex = None;
                    self.copy_targets.clear();
                    self.state.check();
                    self.status = format!("MCP · {} · Ctrl+Z to undo", n.replace('_', " "));
                    if a.get("template_id").is_some()
                        && !matches!(n, "delete_template" | "assign_template")
                        || matches!(n, "create_template")
                    {
                        self.state.back = flag(a, "back");
                        self.state.preview = data["template_id"].as_u64().map(|v| v as usize);
                        self.tool = Tool::Frame;
                        if let Some(i) = data["index"].as_u64() {
                            self.state.selected = i as usize;
                            self.tool = Tool::Object;
                        }
                        self.review = false;
                        self.full = false;
                        self.panels[1] = true;
                    } else if a.get("deck_id").is_some() || n == "import_excel" {
                        self.focus_row(self.state.deck, self.state.row(), flag(a, "back"));
                        if n == "import_excel" {
                            self.tab = Tab::Spreadsheet;
                            self.panels[2] = true;
                        }
                    }
                    self.state.check();
                } else {
                    self.state = original;
                    self.dirty = dirty;
                }
                Ok(Outcome { changed, data })
            }
        }
    }
    fn basic(
        &mut self,
        Call {
            name,
            mut arguments,
        }: Call,
        revision: &str,
        busy: bool,
    ) -> Result<Outcome, String> {
        if name == "get_project" && arguments == json!({}) {
            return Ok(Outcome::read(self.summary()));
        }
        if name == "list_cards" {
            return Ok(Outcome::read(self.page(parse(arguments)?)?));
        }
        if busy {
            return Err(
                "Finish the current Studio edit or dialog, then refresh get_project.".into(),
            );
        }
        let args = arguments
            .as_object_mut()
            .ok_or("Expected object arguments")?;
        if args.remove("revision").as_ref().and_then(Value::as_str) != Some(revision) {
            return Err("Stale revision. Read get_project and recheck the intended cards.".into());
        }
        if name == "select_card" {
            let s: Select = parse(arguments)?;
            let i = self.state.game.index_of(s.deck_id)?;
            let row = self.state.game.decks[i]
                .cards
                .iter()
                .position(|c| c.id == s.card_id)
                .ok_or("Unknown card ID")?;
            self.focus_row(i, row, s.back);
            return Ok(Outcome::read(
                json!({"deck_id":s.deck_id,"card_id":s.card_id,"back":s.back}),
            ));
        }
        if args.insert("operation".into(), json!(name)).is_some() {
            return Err("Unexpected operation argument".into());
        }
        let edit: document::Edit = parse(arguments)?;
        let change = self
            .state
            .game
            .edited(edit, &self.state.assets.iter().map(|a| a.id).collect())?;
        let index = change.deck;
        let d = &change.game.decks[index];
        let ids = change
            .rows
            .iter()
            .map(|&row| d.cards[row].id.clone())
            .collect::<Vec<_>>();
        let data = json!({"deck_id":d.id,"deck":d.name,"card_ids":ids,"total":d.cards.len()});
        let changed = change.game != self.state.game;
        if changed {
            self.finish();
            self.editing = Some(self.state.clone());
            self.state.game = change.game;
            self.state.rows.resize(self.state.game.decks.len(), 0);
            let row = change
                .rows
                .first()
                .copied()
                .unwrap_or(self.state.rows[index]);
            self.focus_row(index, row, false);
            self.finish();
            self.status = format!("MCP · {} · Ctrl+Z to undo", name.replace('_', " "));
        }
        Ok(Outcome { changed, data })
    }
}
struct Outcome {
    changed: bool,
    data: Value,
}
impl Outcome {
    fn read(data: Value) -> Self {
        Self {
            changed: false,
            data,
        }
    }
}

/// Isolated in-memory session for batch jobs. No eframe window or live transport.
pub struct Headless {
    app: Studio,
    ctx: Context,
    session: u64,
    version: u64,
}
impl Headless {
    pub fn new(folder: PathBuf) -> std::io::Result<Self> {
        let root = folder.canonicalize()?;
        if !root.is_dir() {
            return Err(std::io::Error::other("Expected a directory"));
        }
        let mut app = Studio::with_game(Game {
            name: "New project".into(),
            decks: vec![Deck::blank(1)],
        });
        app.exchange = Some(root);
        let ctx = Context::default();
        setup(&ctx);
        Ok(Self {
            app,
            ctx,
            version: 0,
            session: getrandom::u64().map_err(|e| std::io::Error::other(e.to_string()))?,
        })
    }
    fn revision(&self) -> String {
        format!("{:016x}-{}", self.session, self.version)
    }
    pub fn call(&mut self, call: Call) -> Reply {
        let rev = self.revision();
        if outputs::handles(&call.name) {
            return outputs::run(&self.app.state, call, &rev, &self.app.folder());
        }
        if matches!(call.name.as_str(), "show_panel" | "focus_layer") {
            return Err("This operation requires a live window.".into());
        }
        let mut result = self.app.dispatch(&self.ctx, call, &rev, false)?;
        if result.changed {
            self.version += 1;
        }
        result.data["revision"] = json!(self.revision());
        Ok(result.data)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn call(name: &str, arguments: Value) -> Call {
        Call {
            name: name.into(),
            arguments,
        }
    }
    #[test]
    fn card_management_preserves_drawings_selection_and_history() {
        let mut app = Studio::new();
        let d = &mut app.state.game.decks[0];
        let line = Line {
            pressure: vec![],
            points: vec![[0.1, 0.1], [0.2, 0.2]],
            color: [12, 55, 98],
            width: 1.,
        };
        d.cards[0].ink.push(line.clone());
        d.cards[0].back_ink.push(line.clone());
        for back in [false, true] {
            let mut image = Layer::image(None);
            if let Kind::Image { ink, .. } = &mut image.kind {
                ink.insert("1".into(), vec![line.clone()]);
            }
            d.faces_mut(back)[0].layers.push(image);
        }
        let original = app.state.clone();
        let run = |app: &mut Studio, name: &str, mut args: Value| {
            args["deck_id"] = json!(1);
            args["revision"] = json!("r");
            app.handle(call(name, args), "r", false)
        };
        run(&mut app, "duplicate_card", json!({"card_id":"1"})).unwrap();
        assert_eq!(app.state.deck().cards[app.state.row()].id, "1-copy");
        assert!(
            run(
                &mut app,
                "change_card_id",
                json!({"card_id":"1-copy","new_id":"2"})
            )
            .is_err()
        );
        assert_eq!(app.undo.len(), 1);
        run(
            &mut app,
            "change_card_id",
            json!({"card_id":"1-copy","new_id":"001a"}),
        )
        .unwrap();
        run(&mut app, "move_card", json!({"card_id":"1","to":2})).unwrap();
        assert_eq!(app.state.row(), 0);
        run(&mut app, "delete_cards", json!({"card_ids":["1"]})).unwrap();
        assert_eq!(app.undo.len(), 4);
        let d = app.state.deck();
        assert_eq!(d.cards[0].id, "001a");
        assert!(d.cards[0].ink == vec![line.clone()] && d.cards[0].back_ink == d.cards[0].ink);
        for back in [false, true] {
            let Kind::Image { ink, .. } = &d.faces(back)[0].layers.last().unwrap().kind else {
                panic!()
            };
            assert_eq!(ink.len(), 1);
            assert!(ink["001a"] == vec![line.clone()]);
        }
        let path = std::env::temp_dir().join(format!(
            "card-actions-{}.cwstudio",
            getrandom::u64().unwrap()
        ));
        app.save_to(&path).unwrap();
        let mut loaded = Studio::new();
        loaded.open_from(&Context::default(), &path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(loaded.state.same_document(&app.state));
        for _ in 0..4 {
            app.history(true);
        }
        assert!(app.state.same_document(&original));
        for _ in 0..4 {
            app.history(false);
        }
        assert!(loaded.state.same_document(&app.state));
        let ids: Vec<_> = app
            .state
            .deck()
            .cards
            .iter()
            .map(|c| c.id.clone())
            .collect();
        run(&mut app, "delete_cards", json!({"card_ids":ids})).unwrap();
        assert!(app.state.deck().cards.is_empty());
        app.state.game.decks[0].add_card();
        assert_eq!(
            app.state.deck().cards[0].template,
            app.state.deck().default_front
        );
    }
    #[test]
    fn edits_are_atomic_and_use_native_history() {
        let mut app = Studio::new();
        let before = app.state.game.clone();
        for args in [
            json!({"deck_id":1,"revision":"old","cards":[{"id":"1","name":"stale"}]}),
            json!({"deck_id":1,"revision":"r","cards":[{"id":"1","name":"bad"},{"id":"404","name":"missing"}]}),
            json!({"deck_id":1,"revision":"r","cards":[{"id":"1","front":99}]}),
            json!({"deck_id":1,"revision":"r","cards":[{"id":"1","count":0}]}),
        ] {
            assert!(app.handle(call("update_cards", args), "r", false).is_err());
            assert!(app.state.game == before && app.undo.is_empty() && !app.dirty);
        }
        let changes = call(
            "update_cards",
            json!({"deck_id":1,"revision":"r","cards":[{"id":"2","name":"New name"},{"id":"1","count":7}]}),
        );
        assert!(app.handle(changes, "r", false).unwrap().changed);
        assert!(app.dirty && app.undo.len() == 1);
        assert_eq!(app.state.row(), 1);
        app.history(true);
        assert!(app.state.game == before && !app.dirty);
        app.history(false);
        assert_eq!(app.state.deck().cards[0].count, 7);
    }
    #[test]
    fn cloned_deck_custom_cells_and_navigation() {
        let mut app = Studio::new();
        for (name, args) in [
            (
                "create_deck",
                json!({"name":"Clone","copy_from":1,"revision":"r"}),
            ),
            (
                "add_column",
                json!({"deck_id":4,"name":"Cost","revision":"r"}),
            ),
            (
                "add_cards",
                json!({"deck_id":4,"revision":"r","cards":[{"id":"001","name":"Relic","fields":{"Cost":"7"}}]}),
            ),
            (
                "select_card",
                json!({"deck_id":4,"revision":"r","card_id":"001","back":true}),
            ),
        ] {
            app.handle(call(name, args), "r", false).unwrap();
        }
        assert!(app.state.back);
        assert_eq!(app.undo.len(), 3);
        let page = app
            .handle(call("list_cards", json!({"deck_id":4})), "r", true)
            .unwrap();
        assert_eq!(page.data["cards"][0]["fields"]["Cost"], "7");
        assert!(app.state.deck().templates == app.state.game.decks[0].templates);
    }
}
