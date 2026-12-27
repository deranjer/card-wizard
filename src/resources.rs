use super::*;
use skrifa::raw::TableProvider;
use std::{fs, path::Path};

pub fn validate_font(bytes: &[u8]) -> Result<(), String> {
    let font = skrifa::FontRef::new(bytes).map_err(|_| "Invalid OpenType font")?;
    font.head().map_err(|_| "Missing font header")?;
    font.cmap().map_err(|_| "Missing character map")?;
    font.hhea().map_err(|_| "Missing horizontal metrics")?;
    if font.glyf().is_err() && font.cff().is_err() && font.cff2().is_err() {
        return Err("Font has no supported outlines".into());
    }
    Ok(())
}
fn font_data(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let data = match bytes.get(..4) {
        Some(b"wOFF") | Some(b"wOF2") => {
            let size = bytes.get(16..20).ok_or("Incomplete web font")?;
            if u32::from_be_bytes(size.try_into().unwrap()) > 64 * 1024 * 1024 {
                return Err("Web font exceeds 64 MB".into());
            }
            if &bytes[..4] == b"wOFF" {
                wuff::decompress_woff1(&bytes)
            } else {
                wuff::decompress_woff2(&bytes)
            }
            .map_err(|_| "Cannot decompress web font")?
        }
        _ => bytes,
    };
    validate_font(&data)?;
    Ok(data)
}
// Only the active deck's embedded faces belong in the UI font atlas.
pub fn sync_fonts(ctx: &Context, fonts: &[Arc<DeckFont>]) {
    let key = Id::unique("active deck fonts");
    let previous = ctx
        .data(|d| d.get_temp::<Vec<Arc<DeckFont>>>(key))
        .unwrap_or_default();
    if previous.len() == fonts.len() && previous.iter().zip(fonts).all(|(a, b)| Arc::ptr_eq(a, b)) {
        return;
    }
    let mut defs = ctx.fonts(|f| f.definitions().clone());
    for f in previous {
        defs.families
            .remove(&designer::family(Typeface::Imported(f.id), 0));
        defs.font_data.remove(&format!("embedded-{}", f.id));
    }
    for f in fonts {
        let key = format!("embedded-{}", f.id);
        let mut names = defs.families[&FontFamily::Proportional].clone();
        defs.font_data
            .insert(key.clone(), FontData::from_owned(f.bytes.clone()).into());
        names.insert(0, key);
        defs.families
            .insert(designer::family(Typeface::Imported(f.id), 0), names);
    }
    ctx.data_mut(|d| d.insert_temp(key, fonts.to_vec()));
    ctx.set_fonts(defs);
    ctx.request_repaint();
}
fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn images() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
}
impl Deck {
    pub fn import_font(&mut self, name: String, bytes: Vec<u8>) -> Result<(), String> {
        let bytes = font_data(bytes)?;
        if self.fonts.iter().any(|f| f.bytes == bytes) {
            return Err("This face is already embedded".into());
        }
        let id = next_id(self.fonts.iter().map(|f| f.id));
        let name = if self.fonts.iter().any(|f| f.name == name) {
            format!("{name} ({id})")
        } else {
            name
        };
        self.fonts.push(Arc::new(DeckFont { id, name, bytes }));
        Ok(())
    }
    pub(crate) fn font_uses(&self, id: usize) -> usize {
        self.templates
            .iter()
            .chain(&self.backs)
            .flat_map(|t| &t.layers)
            .filter(
                |l| matches!(l.kind,Kind::Text{style,..} if style.family==Typeface::Imported(id)),
            )
            .count()
    }
}
impl Studio {
    pub fn font_library(&mut self, ui: &mut Ui) {
        let d = self.state.deck();
        ui.weak(format!("Fonts embedded in {}", d.name));
        let mut remove = None;
        let mut apply = None;
        if d.fonts.is_empty() {
            ui.label("Import a TTF, OTF, WOFF or WOFF2 file to use it on this deck’s text layers.");
        }
        ui.spacing_mut().scroll.floating = false;
        ScrollArea::vertical()
            .id_salt("library fonts")
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                for f in &d.fonts {
                    let face = Typeface::Imported(f.id);
                    let uses = d.font_uses(f.id);
                    if (self.library.unused && uses > 0)
                        || !f
                            .name
                            .to_lowercase()
                            .contains(&self.library.query.to_lowercase())
                    {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&f.name);
                        if ui.small_button(format!("{uses} layers")).clicked() {
                            self.library.font_uses(f.id);
                        }
                        let selected = matches!(
                            self.state
                                .layers()
                                .get(self.state.selected)
                                .filter(|l| l.editable())
                                .map(|l| &l.kind),
                            Some(Kind::Text { .. })
                        ) && self.tool == Tool::Object;
                        if ui
                            .add_enabled(selected, Button::new("Apply to text"))
                            .on_disabled_hover_text("Select a text layer")
                            .clicked()
                        {
                            apply = Some(face);
                        }
                        if ui
                            .add_enabled(uses == 0, Button::new("Remove"))
                            .on_disabled_hover_text(
                                "Change linked text layers to another font first",
                            )
                            .clicked()
                        {
                            remove = Some(f.id);
                        }
                    });
                    if designer::available(ui.ctx(), face, 0) {
                        ui.label(
                            RichText::new("Wayfarers   Aa Bb Cc   0123456789")
                                .font(FontId::new(23., designer::family(face, 0))),
                        );
                    }
                    ui.separator();
                }
            });
        if let Some(id) = remove {
            self.state.game.decks[self.state.deck]
                .fonts
                .retain(|f| f.id != id);
        }
        if let Some(face) = apply {
            let i = self.state.selected;
            if let Kind::Text { style, .. } = &mut self.state.template_mut().layers[i].kind {
                style.family = face;
            }
        }
    }
    pub fn image_name(&self, name: &str, except: Option<usize>) -> String {
        let taken = |name: &str| {
            self.state
                .assets
                .iter()
                .any(|a| Some(a.id) != except && a.name.eq_ignore_ascii_case(name))
                || ART.iter().any(|n| n.eq_ignore_ascii_case(name))
        };
        if !taken(name) {
            return name.into();
        }
        (2..)
            .map(|i| format!("{i}-{name}"))
            .find(|n| !taken(n))
            .unwrap()
    }
    pub fn import_layer_image(&mut self, ctx: &Context) {
        if let Some(path) = images().pick_file() {
            let result = fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| self.add_image(ctx, filename(&path), bytes));
            match result {
                Err(e) => self.status = e,
                Ok(()) => {
                    let id = self.state.assets.last().unwrap().id;
                    self.state.sources.insert(id, path);
                    self.set_image(id);
                }
            }
        }
    }
    pub fn import(&mut self, ctx: &Context) {
        let dialog = if self.font_view {
            rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf", "woff", "woff2"])
        } else {
            images()
        };
        let Some(paths) = dialog.pick_files() else {
            return;
        };
        let mut added = 0;
        let mut errors = vec![];
        for path in paths {
            let name = filename(&path);
            let result = fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| {
                    if self.font_view {
                        self.state.game.decks[self.state.deck].import_font(name.clone(), bytes)
                    } else {
                        self.add_image(ctx, name.clone(), bytes)?;
                        self.state
                            .sources
                            .insert(self.state.assets.last().unwrap().id, path);
                        Ok(())
                    }
                });
            match result {
                Ok(()) => added += 1,
                Err(e) => errors.push(format!("{name} · {e}")),
            }
        }
        self.status = format!("Imported {added}  {}", errors.join(" · "));
    }
    pub fn replace_image(&mut self, ctx: &Context, id: usize, path: &Path) -> Result<(), String> {
        let slot = self
            .state
            .assets
            .iter()
            .position(|a| a.id == id)
            .ok_or("Unknown image")?;
        let bytes = fs::read(path)
            .map_err(|e| format!("{} · {e}. Choose Replace to relink.", filename(path)))?;
        let asset = files::Asset {
            id,
            name: self.image_name(&filename(path), Some(id)),
            bytes,
        };
        let texture = asset.texture(ctx)?;
        self.state.sources.insert(id, path.to_owned());
        if self.state.assets[slot].bytes != asset.bytes
            || self.state.assets[slot].name != asset.name
        {
            self.state.assets[slot] = Arc::new(asset);
            self.state.textures.insert(id, texture);
        }
        Ok(())
    }
    pub fn refresh_images(&mut self, ctx: &Context) {
        let mut count = 0;
        let mut errors = vec![];
        for (id, path) in self.state.sources.clone() {
            match self.replace_image(ctx, id, &path) {
                Ok(()) => count += 1,
                Err(e) => errors.push(e),
            }
        }
        self.status = format!("Reloaded {count} images  {}", errors.join(" · "));
    }
    pub fn image_actions(&mut self, ui: &mut Ui, id: usize) {
        let count = self.state.game.asset_uses(id);
        ui.label(format!("{count} references"));
        let source = self.state.sources.get(&id).cloned();
        if let Some(path) = &source {
            ui.add(Label::new(path.display().to_string()).wrap());
        } else {
            ui.weak("Embedded copy · Replace to link a local source");
        }
        let refresh = ui
            .add_enabled(source.is_some(), Button::new("Reload source"))
            .clicked();
        if refresh || ui.button("Replace everywhere…").clicked() {
            ui.close();
            let path = if refresh {
                source
            } else {
                images().pick_file()
            };
            if let Some(path) = path {
                self.status = self
                    .replace_image(ui.ctx(), id, &path)
                    .err()
                    .unwrap_or_else(|| format!("Updated {count} references"));
            }
        }
        if ui.button("Save image copy…").clicked() {
            ui.close();
            let a = self.state.assets.iter().find(|a| a.id == id).unwrap();
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(filename(Path::new(&a.name)))
                .save_file()
            {
                self.status = fs::write(&path, &a.bytes)
                    .err()
                    .map_or_else(|| format!("Saved {}", path.display()), |e| e.to_string());
            }
        }
        if ui
            .add_enabled(count == 0, Button::new("Remove from library"))
            .on_disabled_hover_text("Unlink this image first")
            .clicked()
        {
            ui.close();
            self.remove_library_image(id);
        }
    }
    pub fn remove_library_image(&mut self, id: usize) {
        self.status = match self.remove_image(id) {
            Ok(()) => "Image removed from project. Undo to restore it.".into(),
            Err(e) => e,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_font_bytes_are_preserved() {
        let defs = FontDefinitions::default();
        let font = defs
            .font_data
            .values()
            .find(|data| validate_font(data.bytes()).is_ok())
            .unwrap();
        let data = font.bytes().to_vec();
        assert_eq!(font_data(data.clone()).unwrap(), data);
    }
    #[test]
    fn web_font_loads_into_active_deck_and_unloads() {
        let mut app = Studio::new();
        let ctx = Context::default();
        setup(&ctx);
        let bytes = include_bytes!("../tests/fonts/nunito-v16-latin-regular.woff2").to_vec();
        let d = &mut app.state.game.decks[0];
        d.import_font("Nunito".into(), bytes.clone()).unwrap();
        assert!(d.import_font("Duplicate".into(), bytes).is_err());
        assert!(d.import_font("Bad font".into(), vec![1, 2, 3]).is_err());
        let face = Typeface::Imported(d.fonts[0].id);
        if let Kind::Text { style, .. } = &mut d.templates[0].layers[2].kind {
            style.family = face;
        }
        assert_eq!(d.font_uses(1), 1);
        let frame = |app: &mut Studio| {
            let mut available = false;
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                available = designer::available(ui.ctx(), face, 0);
                app.font_library(ui);
                sync_fonts(ui.ctx(), &app.state.deck().fonts);
            });
            output.textures_delta.clear();
            available
        };
        frame(&mut app);
        assert!(frame(&mut app));
        app.state.deck = 1;
        frame(&mut app);
        assert!(!frame(&mut app));
    }
}
