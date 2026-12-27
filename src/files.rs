use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{BufWriter, Write},
    path::Path,
};
#[derive(Serialize, Deserialize)]
pub struct Asset {
    pub id: usize,
    pub name: String,
    #[serde(with = "binary")]
    pub bytes: Vec<u8>,
}
#[derive(Clone, PartialEq)]
pub enum Action {
    New,
    Open,
    Recent(usize),
    Dropped(PathBuf),
    Recover,
    Save,
    SaveAs,
    Quit,
}
#[derive(Serialize, Deserialize)]
struct Project<G, A> {
    version: u32,
    game: G,
    assets: A,
}
impl Asset {
    pub fn texture(&self, ctx: &Context) -> Result<TextureHandle, String> {
        let image = image::load_from_memory(&self.bytes)
            .map_err(|e| e.to_string())?
            .into_rgba8();
        let pixels = ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        Ok(ctx.load_texture(&self.name, pixels, TextureOptions::LINEAR))
    }
}
fn validate<'a>(game: &Game, assets: impl Iterator<Item = &'a Asset>) -> Result<(), String> {
    let mut ids = HashSet::new();
    for asset in assets {
        let id = asset.id;
        if id < ART.len() || !ids.insert(id) {
            return Err("Duplicate or reserved project image ID".into());
        }
    }
    if !game.valid(&ids) {
        return Err("Invalid deck settings, layer geometry or references".into());
    }
    Ok(())
}
impl Studio {
    pub fn add_image(&mut self, ctx: &Context, name: String, bytes: Vec<u8>) -> Result<(), String> {
        let id = self
            .state
            .assets
            .last()
            .map_or(Some(ART.len()), |a| a.id.checked_add(1))
            .ok_or("No remaining image IDs")?;
        let name = self.image_name(&name, None);
        let asset = Asset { id, name, bytes };
        let texture = asset.texture(ctx)?;
        self.state.assets.push(Arc::new(asset));
        self.state.textures.insert(id, texture);
        self.dirty = true;
        Ok(())
    }
    pub fn remove_image(&mut self, id: usize) -> Result<(), String> {
        if self.state.game.asset_uses(id) > 0 {
            return Err("This image is still in use".into());
        }
        let slot = self
            .state
            .assets
            .iter()
            .position(|a| a.id == id)
            .ok_or("Unknown project image")?;
        self.state.sources.remove(&id);
        self.state.assets.remove(slot);
        self.state.textures.remove(&id);
        self.dirty = !self.state.same_document(&self.saved);
        Ok(())
    }
    fn snapshot(&self, path: &Path) -> Result<(), String> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("cwstudio"))
        {
            return Err("Choose a .cwstudio filename".into());
        }
        validate(&self.state.game, self.state.assets.iter().map(Arc::as_ref))?;
        let project = Project {
            version: 6,
            game: &self.state.game,
            assets: self
                .state
                .assets
                .iter()
                .map(Arc::as_ref)
                .collect::<Vec<_>>(),
        };
        // Stage beside the destination so replacement stays on one filesystem.
        let temp = path.with_extension(format!("cwstudio.{}.saving", std::process::id()));
        let file = fs::File::create_new(&temp).map_err(|e| format!("Cannot stage save: {e}"))?;
        let write = || -> std::io::Result<()> {
            let mut out = BufWriter::new(file);
            serde_json::to_writer(&mut out, &project)?;
            out.flush()?;
            out.get_ref().sync_all()
        };
        if let Err(e) = write().and_then(|_| fs::rename(&temp, path)) {
            let _ = fs::remove_file(temp);
            return Err(format!("Save failed: {e}"));
        }
        Ok(())
    }
    pub(crate) fn save_to(&mut self, path: &Path) -> Result<(), String> {
        self.snapshot(path)?;
        if self.recovery.as_deref() == Some(path) {
            self.recovery = None;
        }
        self.clear_recovery();
        self.finish();
        self.saved = self.state.clone();
        self.path = Some(path.to_owned());
        self.dirty = false;
        self.status = format!("Saved {}", path.display());
        Ok(())
    }
    pub(crate) fn open_from(&mut self, ctx: &Context, path: &Path) -> Result<(), String> {
        let bytes = fs::read(path).map_err(|e| format!("Open failed: {e}"))?;
        let project = decode(&bytes)?;
        let mut next = Self::with_game(project.game);
        for a in project.assets {
            let texture = a
                .texture(ctx)
                .map_err(|e| format!("Cannot load {}: {e}", a.name))?;
            next.state.textures.insert(a.id, texture);
            next.state.assets.push(Arc::new(a));
        }
        next.path = Some(path.to_owned());
        next.saved = next.state.clone();
        next.skip_history = true;
        next.status = format!("Opened {}", path.display());
        self.clear_recovery();
        self.swap_project(next);
        Ok(())
    }
    fn dialog() -> rfd::FileDialog {
        rfd::FileDialog::new().add_filter("Card Wizard Studio", &["cwstudio"])
    }
    fn save(&mut self, save_as: bool) -> Result<bool, String> {
        let mut path = self.path.clone().filter(|_| !save_as);
        if path.is_none() {
            let mut dialog = Self::dialog();
            if let Some(parent) = self.path.as_ref().and_then(|p| p.parent()) {
                dialog = dialog.set_directory(parent);
            }
            let name = self
                .state
                .game
                .name
                .replace(['/', '\u{5c}', ':', '*', '?', '"', '<', '>', '|'], "_");
            path = dialog
                .set_file_name(format!(
                    "{}.cwstudio",
                    if name.trim().is_empty() {
                        "Game"
                    } else {
                        name.trim()
                    }
                ))
                .save_file();
        }
        let Some(path) = path else { return Ok(false) };
        self.save_to(&path)?;
        Ok(true)
    }
    pub(super) fn handle_project_drop(&mut self, ctx: &Context) {
        let files = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if files.is_empty() {
            return;
        }
        ctx.request_repaint();
        if self.confirm.is_some()
            || self.job.is_some()
            || self.excel.is_some()
            || self.fill.is_some()
            || self.transfer.is_some()
            || self.library.busy()
            || self.columns_open
            || ctx.input(|i| i.viewport().close_requested())
        {
            self.status = "Finish the current operation before dropping a project.".into();
            return;
        }
        if let [file] = files.as_slice()
            && file
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("cwstudio"))
        {
            self.request(Action::Dropped(file.path().to_owned()), ctx);
        } else {
            self.status = "Drop one .cwstudio project at a time.".into();
        }
    }
    pub fn request(&mut self, action: Action, ctx: &Context) {
        if self.dirty && !matches!(action, Action::Save | Action::SaveAs) {
            self.confirm = Some(action);
            return;
        }
        if let Err(e) = self.perform(action, ctx) {
            self.status = e;
        }
    }
    fn perform(&mut self, action: Action, ctx: &Context) -> Result<(), String> {
        match action {
            Action::Quit => {
                self.clear_recovery();
                self.dirty = false;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            Action::Save | Action::SaveAs => {
                self.save(action == Action::SaveAs)?;
            }
            Action::New => {
                self.clear_recovery();
                self.swap_project(Self::with_game(Game {
                    name: "New game".into(),
                    decks: vec![Deck::blank(1)],
                }));
                self.tool = Tool::Card;
                self.skip_history = true;
            }
            Action::Recover => {
                let dir = recovery_dir();
                if !dir.is_dir() {
                    self.status = "No recovery files available".into();
                } else if let Some(path) = Self::dialog()
                    .set_directory(dir)
                    .set_title("Open an autosave as a new copy")
                    .pick_file()
                {
                    self.restore_copy(ctx, &path)?;
                }
            }
            Action::Dropped(path) => self.open_from(ctx, &path)?,
            Action::Recent(index) => {
                let path = self
                    .preferences
                    .recent
                    .get(index)
                    .ok_or("Unknown project")?
                    .clone();
                self.open_from(ctx, &path)?;
            }
            Action::Open => {
                if let Some(path) = Self::dialog().pick_file() {
                    self.open_from(ctx, &path)?;
                }
            }
        }
        Ok(())
    }
    pub fn confirm_dialog(&mut self, ctx: &Context) {
        if let Some(action) = self.confirm.clone() {
            Modal::new(Id::unique("unsaved")).show(ctx, |ui| {
                ui.heading(if action == Action::Quit {
                    "Save changes before closing?"
                } else {
                    "Save changes before continuing?"
                });
                ui.label(&self.state.game.name);
                if let Action::Dropped(path) = &action {
                    ui.label(format!("Opening {}", path.display()));
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = None;
                    }
                    let discard = ui.button("Discard").clicked();
                    let save = ui.button("Save").clicked();
                    if discard || save {
                        self.confirm = None;
                        let result = if discard { Ok(true) } else { self.save(false) };
                        match result {
                            Ok(true) => {
                                if let Err(e) = self.perform(action, ctx) {
                                    self.status = e;
                                }
                            }
                            Ok(false) => {}
                            Err(e) => self.status = e,
                        }
                    }
                });
            });
        }
    }
}

// Version 1 used positions for front templates and had no backs or custom fields.
// Keep the original position as the permanent ID, including zero.
#[derive(Deserialize)]
struct LegacyGame {
    name: String,
    decks: Vec<LegacyDeck>,
}
#[derive(Deserialize)]
struct LegacyDeck {
    name: String,
    templates: Vec<LegacyTemplate>,
    cards: Vec<LegacyCard>,
}
#[derive(Deserialize)]
struct LegacyTemplate {
    name: String,
    frame: [u8; 3],
    layers: Vec<Layer>,
}
#[derive(Deserialize)]
struct LegacyCard {
    name: String,
    effect: String,
    art: usize,
    template: usize,
    ink: Vec<Line>,
}
impl From<LegacyGame> for Game {
    fn from(old: LegacyGame) -> Self {
        Self {
            name: old.name,
            decks: old
                .decks
                .into_iter()
                .enumerate()
                .map(|(i, d)| Deck {
                    name: d.name,
                    templates: d
                        .templates
                        .into_iter()
                        .enumerate()
                        .map(|(id, t)| Template {
                            id,
                            name: t.name,
                            frame: t.frame,
                            layers: t.layers,
                            decorated: true,
                        })
                        .collect(),
                    cards: d
                        .cards
                        .into_iter()
                        .enumerate()
                        .map(|(j, c)| Card {
                            id: (j + 1).to_string(),
                            count: 1,
                            name: c.name,
                            effect: c.effect,
                            art: c.art,
                            template: c.template,
                            ink: c.ink,
                            ..Card::default()
                        })
                        .collect(),
                    ..Deck::blank(i + 1)
                })
                .collect(),
        }
    }
}
fn decode(bytes: &[u8]) -> Result<Project<Game, Vec<Asset>>, String> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    let invalid = |e: serde_json::Error| format!("Invalid Studio file: {e}");
    let header: Header = serde_json::from_slice(bytes).map_err(invalid)?;
    let mut project: Project<Game, Vec<Asset>> = match header.version {
        1 => {
            #[derive(Deserialize)]
            struct LegacyAsset {
                name: String,
                pub(crate) bytes: Vec<u8>,
            }
            let old: Project<LegacyGame, Vec<LegacyAsset>> =
                serde_json::from_slice(bytes).map_err(invalid)?;
            Project {
                version: 2,
                game: old.game.into(),
                assets: old
                    .assets
                    .into_iter()
                    .enumerate()
                    .map(|(i, a)| Asset {
                        id: ART.len() + i,
                        name: a.name,
                        bytes: a.bytes,
                    })
                    .collect(),
            }
        }
        2..=6 => serde_json::from_slice(bytes).map_err(invalid)?,
        v => return Err(format!("Unsupported Studio version {v}")),
    };
    for deck in &project.game.decks {
        for font in &deck.fonts {
            resources::validate_font(&font.bytes).map_err(|e| format!("{}: {e}", font.name))?;
        }
    }
    project.assets.sort_by_key(|a| a.id);
    validate(&project.game, project.assets.iter())?;
    Ok(project)
}

fn recovery_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_STATE_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .unwrap_or_else(std::env::temp_dir)
        .join("CardWizardStudio")
        .join("Recovery")
}
impl Studio {
    pub fn recovery_notice(&mut self) {
        if fs::read_dir(recovery_dir()).is_ok_and(|items| {
            items
                .flatten()
                .any(|entry| entry.path().extension().is_some_and(|e| e == "cwstudio"))
        }) {
            self.status = "Autosaves available · File → Recover autosave".into();
        }
    }
    fn restore_copy(&mut self, ctx: &Context, path: &Path) -> Result<(), String> {
        if self.recovery.as_deref() == Some(path) {
            return Err("This autosave belongs to the current session".into());
        }
        self.open_from(ctx, path)?;
        self.path = None;
        self.saved.game.decks.clear();
        self.dirty = true;
        self.status = "Recovered a copy · Save As to keep it".into();
        Ok(())
    }
    fn clear_recovery(&mut self) {
        if let Some(path) = self.recovery.take() {
            let _ = fs::remove_file(path);
        }
        self.autosaved = None;
        self.next_save = None;
    }
    pub(super) fn autosave_settings(&mut self, ui: &mut Ui) {
        let p = &mut self.preferences;
        let enabled = ui.checkbox(&mut p.autosave, "Save recovery copies");
        let interval = ui.add_enabled(
            p.autosave,
            DragValue::new(&mut p.autosave_seconds)
                .range(10..=3600)
                .prefix("Every ")
                .suffix(" seconds"),
        );
        if enabled.changed() || interval.changed() {
            self.next_save = None;
        }
        ui.weak("Use Save to update the project file.");
        guides::RECOVERY.link(ui);
    }
    pub fn autosave(&mut self, ctx: &Context) {
        use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
        if !self.dirty {
            self.clear_recovery();
            return;
        }
        if !self.preferences.autosave {
            self.next_save = None;
            return;
        }
        let now = Instant::now();
        let interval = Duration::from_secs(self.preferences.autosave_seconds);
        let due = *self.next_save.get_or_insert(now + interval);
        ctx.request_repaint_after(due.saturating_duration_since(now));
        if now < due {
            return;
        }
        self.next_save = Some(now + interval);
        ctx.request_repaint_after(interval);
        if self
            .autosaved
            .as_ref()
            .is_some_and(|s| s.same_document(&self.state))
        {
            return;
        }
        let dir = recovery_dir();
        let file = self.recovery.clone().unwrap_or_else(|| {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            format!(
                "{}-{stamp}-{}.cwstudio",
                self.state
                    .game
                    .name
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .take(42)
                    .collect::<String>(),
                std::process::id()
            )
            .into()
        });
        let path = dir.join(file);
        match fs::create_dir_all(&dir)
            .map_err(|e| e.to_string())
            .and_then(|()| self.snapshot(&path))
        {
            Ok(()) => {
                self.recovery = Some(path);
                self.autosaved = Some(self.state.clone());
            }
            Err(e) => self.status = format!("Autosave failed · {e}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug)]
    struct TestDrop(PathBuf);
    impl DroppedFile for TestDrop {
        fn path(&self) -> &Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    fn drop_files(app: &mut Studio, ctx: &Context, paths: &[&Path]) {
        let input = RawInput {
            dropped_files: paths
                .iter()
                .map(|p| Arc::new(TestDrop(p.to_path_buf())) as DroppedFileHandle)
                .collect(),
            ..Default::default()
        };
        ctx.run_ui(input, |_| app.handle_project_drop(ctx))
            .textures_delta
            .clear();
    }

    #[test]
    fn drop_opens_one_project_and_preserves_thumbnail_size() {
        let ctx = Context::default();
        let mut app = Studio::new();
        let path = test_path("drop").with_extension("CWSTUDIO");
        app.snapshot(&path).unwrap();
        app.preferences.thumbnail_percent = 75;
        drop_files(&mut app, &ctx, &[&path, &path]);
        assert!(app.path.is_none());
        drop_files(&mut app, &ctx, &[Path::new("image.png")]);
        assert!(app.status.contains(".cwstudio"));
        drop_files(&mut app, &ctx, &[&path]);
        assert_eq!(app.path.as_ref(), Some(&path));
        assert_eq!(app.preferences.thumbnail_percent, 75);
        assert!(!app.dirty);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn dropped_project_waits_for_save_discard_or_cancel() {
        for choice in ["Cancel", "Save", "Discard"] {
            let ctx = Context::default();
            let mut app = Studio::new();
            let current = test_path("current");
            let next = test_path("next");
            app.snapshot(&next).unwrap();
            app.save_to(&current).unwrap();
            let original = fs::read(&current).unwrap();
            app.state.game.name = "Edited".into();
            app.dirty = true;
            drop_files(&mut app, &ctx, &[&next]);
            drop_files(&mut app, &ctx, &[&current]);
            assert!(app.confirm == Some(Action::Dropped(next.clone())));
            assert_eq!(app.path.as_ref(), Some(&current));
            let mut pos = Pos2::ZERO;
            for step in 0..6 {
                let mut events = vec![Event::PointerMoved(pos)];
                if step >= 4 {
                    events.push(Event::PointerButton {
                        pos,
                        pressed: step == 4,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    });
                }
                let mut out = ctx.run_ui(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |_| app.confirm_dialog(&ctx),
                );
                out.textures_delta.clear();
                if step == 2 {
                    pos = out
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            epaint::Shape::Text(t) if t.galley.text() == choice => {
                                Some(t.pos + vec2(8., 6.))
                            }
                            _ => None,
                        })
                        .unwrap();
                }
            }
            assert!(app.confirm.is_none(), "{choice}");
            assert_eq!(app.dirty, choice == "Cancel");
            assert_eq!(
                app.path.as_ref(),
                Some(if app.dirty { &current } else { &next })
            );
            let saved = fs::read(&current).unwrap();
            if choice == "Save" {
                assert_eq!(decode(&saved).unwrap().game.name, "Edited");
            } else {
                assert_eq!(saved, original);
            }
            fs::remove_file(current).unwrap();
            fs::remove_file(next).unwrap();
        }
    }
    #[test]
    fn autosave_preferences_and_close_warning() {
        let ctx = Context::default();
        let mut app = Studio::new();
        app.preferences = serde_json::from_str("{}").unwrap();
        assert!(app.preferences.autosave);
        assert_eq!(app.preferences.autosave_seconds, 60);
        app.dirty = true;
        app.preferences.autosave = false;
        app.preferences.autosave_seconds = 15;
        app.preferences =
            serde_json::from_slice(&serde_json::to_vec(&app.preferences).unwrap()).unwrap();
        app.next_save = Some(std::time::Instant::now());
        app.autosave(&ctx);
        assert!(app.next_save.is_none() && app.recovery.is_none());
        app.request(Action::Quit, &ctx);
        assert!(app.confirm == Some(Action::Quit));
        app.confirm = None;
        app.preferences.autosave = true;
        let start = std::time::Instant::now();
        app.autosave(&ctx);
        assert_eq!(app.next_save.unwrap().duration_since(start).as_secs(), 15);
        app.dirty = false;
        app.autosave(&ctx);
        assert!(app.next_save.is_none());
    }
    #[test]
    fn crash_copy_is_independent_and_reopens_unsaved() {
        let mut app = Studio::new();
        let original = test_path("original");
        let crash = test_path("crash");
        app.save_to(&original).unwrap();
        let before = fs::read(&original).unwrap();
        app.state.game.name = "Recovered".into();
        let layer = &mut app.state.template_mut().layers[1];
        layer.hidden = true;
        layer.locked = true;
        layer.group = Some(55);
        layer.rule = Some(Rule {
            source: Binding::Name,
            equals: "First".into(),
            color: [1, 2, 3],
        });
        app.recovery = Some(crash.clone());
        app.dirty = true;
        app.next_save = Some(std::time::Instant::now());
        app.autosave(&Context::default());
        assert!(app.dirty && app.path.as_ref() == Some(&original));
        let mut restored = Studio::new();
        restored.restore_copy(&Context::default(), &crash).unwrap();
        assert!(restored.dirty && restored.path.is_none() && restored.state.game == app.state.game);
        assert_eq!(fs::read(&original).unwrap(), before);
        fs::remove_file(original).unwrap();
        app.clear_recovery();
        assert!(!crash.exists());
    }
    #[test]
    fn v1_preserves_art_strokes_and_front() {
        let old = serde_json::json!({
            "version":1,"assets":[{"name":"art","bytes":[1,2]}],
            "game":{"name":"Old","decks":[{"name":"Test",
            "templates":[{"name":"A","frame":[1,2,3],"layers":[]},
            {"name":"B","frame":[4,5,6],"layers":[{"name":"Art","bounds":[0,0,300,420],"color":[0,0,0],"opacity":255,"kind":{"Image":{"asset":null}}}]}],
            "cards":[{"name":"Test","effect":"Hello","template":1,"art":6,"ink":[{"width":1,"color":[255,255,255],"points":[[3,4]]}]}]}]}
        });
        let project = decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        let d = &project.game.decks[0];
        assert_eq!(project.assets[0].id, d.cards[0].art);
        assert_eq!(d.cards[0].ink[0].points, [[3., 4.]]);
        assert_eq!(d.cards[0].count, 1);
        assert!(d.templates[1].decorated && !d.backs[0].decorated);
        assert_eq!(d.templates[d.face_index(0, false)].name, "B");
        assert!(project.game == decode(&serde_json::to_vec(&project).unwrap()).unwrap().game);
    }
    #[test]
    fn typed_fields_and_faces_round_trip() {
        let mut game = Game::demo();
        let d = &mut game.decks[0];
        assert!(d.add_field("Cost", false));
        assert!(d.add_field("Badge", true));
        assert!(!d.add_field(" cost ", false));
        d.cards[0].data.insert(1, Cell::Text("5".into()));
        d.cards[0].data.insert(2, Cell::Image(Some(2)));
        d.cards[0].count = 4;
        d.paper = Paper::A4;
        d.cut_guides = true;
        let mut t = Template::blank(44, "Alternate");
        let mut text = Layer::text();
        if let Kind::Text { field, .. } = &mut text.kind {
            *field = Binding::Field(1);
        }
        t.layers.push(text);
        t.layers.push(Layer {
            kind: Kind::Image {
                asset: None,
                field: Some(2),
                style: ImageStyle::default(),
                ink: BTreeMap::new(),
            },
            ..Layer::image(None)
        });
        d.backs.push(t);
        d.default_back = 44;
        d.add_card();
        d.backs.reverse();
        assert_eq!(d.face_index(d.cards.len() - 1, true), 0);
        assert_eq!(d.face_index(0, true), 1);
        d.resize([76.2, 76.2]);
        game.decks.push(Deck::blank(99));
        let bytes = serde_json::to_vec(&Project {
            version: 2,
            game: &game,
            assets: Vec::<Asset>::new(),
        })
        .unwrap();
        assert!(decode(&bytes).unwrap().game == game);
    }
    #[test]
    fn invalid_data_rejected() {
        assert!(decode(br#"{"version":7}"#).is_err());
        for mutate in [
            (|d: &mut Deck| d.cards[0].back = 99) as fn(&mut Deck),
            |d| d.cards[0].count = 0,
            |d| d.default_front = 55,
            |d| d.cards[1].id = d.cards[0].id.clone(),
            |d| d.templates[1].id = d.templates[0].id,
            |d| d.size_mm[0] = 0.,
            |d| d.cards[0].art = ART.len(),
            |d| {
                d.add_field("Cost", false);
                d.cards[0].data.insert(1, Cell::Image(None));
            },
            |d| d.backs.clear(),
        ] {
            let mut game = Game::demo();
            mutate(&mut game.decks[0]);
            assert!(!game.valid(&HashSet::new()));
        }
    }

    fn png() -> Vec<u8> {
        let mut data = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(4, 3, image::Rgba([15, 80, 190, 255]))
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        data.into_inner()
    }
    fn test_path(label: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "Studio {label} {} {stamp}.cwstudio",
            std::process::id()
        ))
    }
    #[test]
    fn native_project_disk_workflow() {
        let ctx = Context::default();
        let mut app = Studio::new();
        app.request(Action::New, &ctx);
        assert!(app.state.deck().cards.is_empty());
        app.state.game.name = "Expedition".into();
        app.add_image(&ctx, "unused.png".into(), png()).unwrap();
        app.add_image(&ctx, "shared.png".into(), png()).unwrap();
        let shared = ART.len() + 1;
        let d = &mut app.state.game.decks[0];
        d.add_field("Cost", false);
        d.add_field("Badge", true);
        d.widths.insert("field-1".to_string(), 211);
        d.import_font(
            "Nunito".into(),
            include_bytes!("../tests/fonts/nunito-v16-latin-regular.woff2").to_vec(),
        )
        .unwrap();
        d.backs.push(Template::blank(7, "Rare"));
        d.backs[1].layers.push(Layer::image(Some(shared)));
        d.templates[0].layers.push(Layer::image(None));
        let mut title = Layer::text();
        if let Kind::Image { style, .. } = &mut d.templates[0].layers[0].kind {
            style.fit = Fit::Contain;
            style.vertical = Placement::End;
        }
        if let Kind::Text { field, style, .. } = &mut title.kind {
            style.family = Typeface::Imported(1);
            style.size = Some(18.5);
            style.horizontal = Placement::Start;
            style.shrink = false;
            style.underline = true;
            *field = Binding::Field(1);
        }
        d.templates[0].layers.push(title);
        d.add_card();
        d.default_back = 7;
        d.add_card();
        for c in &mut d.cards {
            c.name = "Harbor".into();
            c.art = shared;
        }
        d.cards[1].count = 4;
        d.cards[1].data.insert(1, Cell::Text("£3".into()));
        d.cards[1].data.insert(2, Cell::Image(Some(shared)));
        for back in [false, true] {
            d.cards[1].strokes(back).push(Line {
                pressure: vec![],
                color: [80, 120, 200],
                width: 3.,
                points: vec![[8., 5.], [60., if back { 66. } else { 72. }]],
            });
        }
        let mut other = Deck::blank(2);
        other.resize([72., 72.]);
        other.cut_guides = true;
        other.paper = Paper::A4;
        other.add_card();
        other.cards[0].art = shared;
        app.state.game.decks.extend([other, Deck::blank(3)]);
        assert_eq!(app.state.game.asset_uses(shared), 5);
        assert!(app.remove_image(shared).is_err());
        app.remove_image(ART.len()).unwrap();
        let path = test_path("original");
        let copy = test_path("copy");
        app.save_to(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let mut reopened = Studio::new();
        reopened.open_from(&ctx, &path).unwrap();
        assert!(app.state.game == reopened.state.game);
        assert_eq!(reopened.state.textures[&shared].size(), [4, 3]);
        assert_eq!(reopened.state.assets[0].bytes, png());
        assert!(!reopened.dirty && reopened.undo.is_empty());
        reopened.state.game.decks[0].templates[0].layers[1].name = "Price".into();
        reopened.state.game.decks[0].cards[0].effect = "Collect 2".into();
        reopened.save_to(&copy).unwrap();
        reopened.state.game.decks[0].cards[1].count = 12;
        reopened.request(Action::Save, &ctx);
        assert_eq!(fs::read(&path).unwrap(), original);
        app.open_from(&ctx, &copy).unwrap();
        assert!(app.state.game == reopened.state.game);
        assert_eq!(app.state.deck().cards[1].count, 12);
        app.tab = Tab::Spreadsheet;
        for back in [false, true] {
            app.state.back = back;
            app.state.rows[0] = 1;
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                Panel::bottom("sheet").show(ui, |ui| app.bottom(ui));
                CentralPanel::default().show(ui, |ui| app.editor(ui));
            });
            out.textures_delta.clear();
        }
        fs::remove_file(path).unwrap();
        fs::remove_file(copy).unwrap();
    }
    #[test]
    fn failed_open_and_save_preserve_the_current_document() {
        let ctx = Context::default();
        let mut app = Studio::new();
        let path = test_path("valid");
        let broken = test_path("invalid");
        app.save_to(&path).unwrap();
        let bytes = fs::read(&path).unwrap();
        app.state.game.name = "Unsaved work".into();
        app.dirty = true;
        app.request(Action::New, &ctx);
        assert!(app.confirm == Some(Action::New));
        app.confirm = None;
        let before = app.state.clone();
        fs::write(&broken, b"{").unwrap();
        assert!(app.open_from(&ctx, &broken).is_err());
        let mut project: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        project["assets"] = serde_json::json!([{"id":6,"name":"broken.png","bytes":[0]}]);
        fs::write(&broken, serde_json::to_vec(&project).unwrap()).unwrap();
        assert!(app.open_from(&ctx, &broken).is_err());
        assert!(app.state.same_document(&before) && app.dirty);
        assert_eq!(app.path.as_ref(), Some(&path));
        app.state.game.decks[0].cards[0].art = ART.len() + 1;
        assert!(app.save_to(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(app.dirty);
        fs::remove_file(path).unwrap();
        fs::remove_file(broken).unwrap();
    }
    #[test]
    fn image_history_tracks_saved_state() {
        let ctx = Context::default();
        let mut app = Studio::new();
        app.editing = Some(app.state.clone());
        app.add_image(&ctx, "tile.png".into(), png()).unwrap();
        let path = test_path("library");
        app.save_to(&path).unwrap();
        app.editing = Some(app.state.clone());
        app.remove_image(ART.len()).unwrap();
        app.finish();
        assert!(app.dirty && app.state.assets.is_empty());
        app.history(true);
        assert!(!app.dirty && app.state.textures.contains_key(&ART.len()));
        app.history(true);
        assert!(app.dirty && app.state.textures.is_empty());
        app.history(false);
        assert!(!app.dirty && app.state.assets.len() == 1);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn replacing_shared_art_preserves_ids_and_undo() {
        let ctx = Context::default();
        let mut app = Studio::new();
        app.add_image(&ctx, "art.png".into(), png()).unwrap();
        app.add_image(&ctx, "art.png".into(), png()).unwrap();
        assert_eq!(app.state.assets[1].name, "2-art.png");
        let id = ART.len();
        app.state.game.decks[0].cards[0].art = id;
        app.state.game.decks[1].backs[0]
            .layers
            .push(Layer::image(Some(id)));
        let mut gif = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(5, 4, image::Rgba([255, 255, 0, 255]))
            .write_to(&mut gif, image::ImageFormat::Gif)
            .unwrap();
        let source = test_path("new").with_extension("gif");
        fs::write(&source, gif.into_inner()).unwrap();
        app.editing = Some(app.state.clone());
        app.replace_image(&ctx, id, &source).unwrap();
        app.finish();
        assert_eq!(app.state.game.asset_uses(id), 2);
        assert_eq!(app.state.textures[&id].size(), [5, 4]);
        fs::remove_file(&source).unwrap();
        assert!(app.replace_image(&ctx, id, &source).is_err());
        assert_eq!(app.state.textures[&id].size(), [5, 4]);
        app.history(true);
        assert_eq!(app.state.textures[&id].size(), [4, 3]);
        app.history(false);
        assert_eq!(app.state.textures[&id].size(), [5, 4]);
    }
    #[test]
    fn legacy_v2_reads_without_new_properties() {
        let mut game = serde_json::to_value(Game::demo()).unwrap();
        for d in game["decks"].as_array_mut().unwrap() {
            let obj = d.as_object_mut().unwrap();
            for (i, card) in obj["cards"].as_array_mut().unwrap().iter_mut().enumerate() {
                card["id"] = serde_json::json!(i + 1);
            }
            obj.remove("fonts");
            obj.remove("widths");
        }
        let project = serde_json::json!({"version":2,"assets":[],"game":game});
        assert!(decode(&serde_json::to_vec(&project).unwrap()).unwrap().game == Game::demo());
    }
}

pub(super) mod binary {
    use base64::prelude::*;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64_STANDARD.encode(bytes))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Bytes {
            Text(String),
            Legacy(Vec<u8>),
        }
        match Bytes::deserialize(d)? {
            Bytes::Legacy(bytes) => Ok(bytes),
            Bytes::Text(encoded) => BASE64_STANDARD
                .decode(encoded)
                .map_err(serde::de::Error::custom),
        }
    }
}

#[test]
fn v5_integer_bytes_and_defaults_migrate_to_v6() {
    let legacy = serde_json::json!({"version":5,"game":Game::demo(),"assets":[{"id":100,"name":"logo","bytes":[0,1,255]}]});
    let mut legacy = legacy;
    let d = legacy["game"]["decks"][0].as_object_mut().unwrap();
    d.remove("print");
    d.remove("guides");
    let layer = d.get_mut("templates").unwrap()[0]["layers"][0]
        .as_object_mut()
        .unwrap();
    for key in ["rotation", "gradient", "visibility", "local", "mask"] {
        layer.remove(key);
    }
    let project = decode(&serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert_eq!(project.assets[0].bytes, vec![0, 1, 255]);
    assert_eq!(project.game.decks[0].templates[0].layers[0].rotation, 0.);
    assert_eq!(
        serde_json::to_value(&project.assets[0]).unwrap()["bytes"],
        "AAH/"
    );
}
