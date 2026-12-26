use super::*;
type RelinkEntry = (usize, String, Option<PathBuf>, bool);
#[derive(Default)]
pub struct Library {
    pub query: String,
    pub(super) browse: Browse,
    pub unused: bool,
    current: bool,
    unlinked: bool,
    uses: Option<Resource>,
    relink: Option<Vec<RelinkEntry>>,
}
#[derive(Clone, Copy)]
enum Resource {
    Image(usize),
    Font(usize),
}
#[derive(Clone, Copy)]
enum Target {
    Card(usize, usize),
    Layer(usize, bool, usize, usize),
}
impl Library {
    pub fn busy(&self) -> bool {
        self.relink.is_some() || self.uses.is_some()
    }
    pub fn font_uses(&mut self, id: usize) {
        self.uses = Some(Resource::Font(id));
    }
    pub fn image_uses(&mut self, id: usize) {
        self.uses = Some(Resource::Image(id));
    }
    fn targets(state: &State, resource: Resource) -> Vec<(String, Target)> {
        let mut results = Vec::new();
        for (di, d) in state.game.decks.iter().enumerate() {
            if matches!(resource, Resource::Font(_)) && di != state.deck {
                continue;
            }
            if let Resource::Image(id) = resource {
                for (n, c) in d.cards.iter().enumerate() {
                    let mut add = |label: &str| {
                        results.push((
                            format!("{} · {} · {label}", d.name, c.name),
                            Target::Card(di, n),
                        ))
                    };
                    if c.art == id {
                        add("Artwork");
                    }
                    for f in &d.fields {
                        if matches!(c.data.get(&f.id),Some(Cell::Image(Some(i))) if *i==id) {
                            add(&f.name);
                        }
                    }
                }
            }
            for back in [false, true] {
                for t in d.faces(back) {
                    for (i, l) in t.layers.iter().enumerate() {
                        let used = match (&l.kind, resource) {
                            (Kind::Image { asset: Some(a), .. }, Resource::Image(id)) => *a == id,
                            (Kind::Text { style, .. }, Resource::Font(id)) => {
                                style.family == Typeface::Imported(id)
                            }
                            _ => false,
                        };
                        if used {
                            results.push((
                                format!(
                                    "{} · {} · {} · {}",
                                    d.name,
                                    if back { "Back" } else { "Front" },
                                    t.name,
                                    l.name
                                ),
                                Target::Layer(di, back, t.id, i),
                            ));
                        }
                    }
                }
            }
        }
        results
    }
}
impl Studio {
    pub(super) fn library_toolbar(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.library.query)
                .desired_width(128.)
                .hint_text("Search library"),
        );
        ui.checkbox(&mut self.library.unused, "Unused");
        if !self.font_view {
            ui.menu_button("Filter", |ui| {
                ui.checkbox(&mut self.library.current, "Used in this deck");
                ui.checkbox(&mut self.library.unlinked, "Missing or unlinked sources");
            });
            if ui
                .button("Relink…")
                .on_hover_text("Match embedded image names to files in a folder")
                .clicked()
                && let Some(folder) = rfd::FileDialog::new().pick_folder()
            {
                let files = match std::fs::read_dir(folder) {
                    Err(e) => {
                        self.status = e.to_string();
                        return;
                    }
                    Ok(entries) => entries
                        .flatten()
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                        .map(|e| e.path())
                        .collect::<Vec<_>>(),
                };
                self.library.relink = Some(
                    self.state
                        .assets
                        .iter()
                        .map(|a| {
                            let mut matches = files.iter().filter(|p| {
                                p.file_name().is_some_and(|n| {
                                    n.to_string_lossy().eq_ignore_ascii_case(&a.name)
                                })
                            });
                            let path = matches.next().cloned().filter(|_| matches.next().is_none());
                            let selected = path.is_some();
                            (a.id, a.name.clone(), path, selected)
                        })
                        .collect(),
                );
            }
        }
    }
    pub(super) fn matches_image(&self, id: usize, name: &str) -> bool {
        let l = &self.library;
        name.to_lowercase().contains(&l.query.to_lowercase())
            && (!l.unused || self.state.game.asset_uses(id) == 0)
            && (!l.current || self.state.deck().image_uses(id) > 0)
            && (!l.unlinked
                || (id >= ART.len() && self.state.sources.get(&id).is_none_or(|p| !p.is_file())))
    }
    pub(super) fn library_dialog(&mut self, ctx: &Context) {
        if let Some(resource) = self.library.uses {
            let mut jump = None;
            let mut close = false;
            let dialog = Modal::new(Id::unique("usage")).show(ctx, |ui| {
                ui.set_width(420.);
                ui.heading("Used by");
                let targets = Library::targets(&self.state, resource);
                if targets.is_empty() {
                    ui.weak("No references");
                }
                ScrollArea::vertical().max_height(340.).show(ui, |ui| {
                    for (name, target) in targets {
                        if ui.button(name).clicked() {
                            jump = Some(target);
                        }
                    }
                });
                close = ui.button("Close").clicked();
            });
            if close || dialog.should_close() || jump.is_some() {
                self.library.uses = None;
            }
            if let Some(target) = jump {
                self.column_edit = None;
                self.full = false;
                self.review = false;
                self.panels[1] = true;
                self.inspector_query.clear();
                match target {
                    Target::Card(di, n) => {
                        self.state.deck = di;
                        self.state.rows[di] = n;
                        self.end_preview();
                        self.tool = Tool::Card;
                    }
                    Target::Layer(di, back, id, i) => {
                        self.state.deck = di;
                        self.state.back = back;
                        self.browse(id);
                        self.select_layer(i, false);
                    }
                }
            }
        }
        if let Some(mut entries) = self.library.relink.take() {
            let mut apply = false;
            let mut cancel = false;
            let dialog=Modal::new(Id::unique("relink")).show(ctx,|ui|{
                ui.set_width(430.);
                ui.heading("Relink image sources");
                ui.label("Checked files replace the embedded image everywhere. Missing matches keep the embedded copy.");
                ScrollArea::vertical().max_height(310.).show(ui,|ui|{
                    for (_,name,path,selected) in &mut entries{
                        if let Some(path)=path{ui.checkbox(selected,name.as_str()).on_hover_text(path.display().to_string());}
                        else{ui.weak(format!("{name} · No unique match"));}
                    }
                });
                let count=entries.iter().filter(|e|e.3).count();
                ui.horizontal(|ui|{apply=ui.add_enabled(count>0,Button::new(format!("Relink {count} images"))).clicked();cancel=ui.button("Cancel").clicked();});
            });
            if apply {
                let before = self.state.clone();
                for (id, _, path, selected) in entries {
                    if selected
                        && let Some(path) = path
                        && let Err(e) = self.replace_image(ctx, id, &path)
                    {
                        self.state = before;
                        self.status = format!("No images changed · {e}");
                        return;
                    }
                }
                self.status = "Relinked selected images".into();
            } else if !cancel && !dialog.should_close() {
                self.library.relink = Some(entries);
            }
        }
    }
}

#[test]
fn usage_links_cover_card_fields_and_both_faces() {
    let mut state = Studio::new().state;
    let d = &mut state.game.decks[0];
    d.add_field("Portrait", true);
    let id = d.fields.last().unwrap().id;
    d.cards[0].data.insert(id, Cell::Image(Some(0)));
    for back in [true, false] {
        d.faces_mut(back)[0].layers.push(Layer::image(Some(0)));
    }
    let targets = Library::targets(&state, Resource::Image(0));
    assert_eq!(targets.len(), state.game.asset_uses(0));
    assert!(targets.iter().any(|(s, _)| s.contains("Portrait")));
    for side in [false, true] {
        assert!(
            targets
                .iter()
                .any(|(_, t)| matches!(t,Target::Layer(_,b,_,_) if *b==side))
        );
    }
}

#[derive(Default)]
pub(super) struct Browse {
    ids: Vec<usize>,
    offset: f32,
    step: f32,
    max: f32,
    first: usize,
    last: usize,
    jump: Option<f32>,
}
impl Browse {
    pub fn controls(&mut self, ui: &mut Ui) {
        ui.separator();
        if ui
            .add_enabled(self.offset > 0.5, Button::new("Previous"))
            .clicked()
        {
            self.jump = Some((self.offset - self.step).max(0.));
        }
        let label = if self.ids.is_empty() {
            "0 images".into()
        } else {
            format!("{}–{} of {}", self.first, self.last, self.ids.len())
        };
        ui.add_sized([96., 24.], Label::new(label))
            .on_hover_text("Scroll over the images or page through matching assets");
        if ui
            .add_enabled(self.offset + 0.5 < self.max, Button::new("Next"))
            .clicked()
        {
            self.jump = Some((self.offset + self.step).min(self.max));
        }
    }
    pub fn prepare(&mut self, ids: &[usize]) -> Option<f32> {
        if ids != self.ids {
            self.ids = ids.to_vec();
            self.jump = Some(0.);
        }
        self.jump.take()
    }
    pub fn record(
        &mut self,
        offset: f32,
        viewport: f32,
        content: f32,
        stride: f32,
        cols: usize,
    ) -> bool {
        let old = (
            self.first,
            self.last,
            self.offset > 0.5,
            self.offset + 0.5 < self.max,
        );
        self.max = (content - viewport).max(0.);
        self.offset = offset.clamp(0., self.max);
        self.step = if viewport < stride - 1. {
            viewport.max(1.)
        } else {
            (viewport / stride).floor() * stride
        };
        self.first = ((self.offset / stride).floor() as usize * cols + 1).min(self.ids.len());
        self.last =
            (((self.offset + viewport) / stride).ceil() as usize * cols).min(self.ids.len());
        old != (
            self.first,
            self.last,
            self.offset > 0.5,
            self.offset + 0.5 < self.max,
        )
    }
}
#[test]
fn library_pages_cover_partial_last_row_and_reset_on_filter() {
    let mut b = Browse::default();
    let ids: Vec<_> = (0..43).collect();
    assert_eq!(b.prepare(&ids), Some(0.));
    b.record(0., 120., 720., 120., 8);
    assert_eq!((b.first, b.last), (1, 8));
    b.record(b.step, 120., 720., 120., 8);
    assert_eq!((b.first, b.last), (9, 16));
    b.record(b.max, 120., 720., 120., 8);
    assert_eq!((b.first, b.last), (41, 43));
    assert_eq!(b.prepare(&ids[..2]), Some(0.));
    b.record(0., 120., 120., 120., 8);
    assert_eq!((b.first, b.last, b.max), (1, 2, 0.));
}
