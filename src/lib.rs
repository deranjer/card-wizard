mod canvas;
mod card_menu;
pub mod catalog;
mod commands;
mod decorations;
mod delimited;
mod designer;
mod document;
mod editor;
mod excel;
mod files;
mod grid;
mod guides;
mod help;
mod icons;
mod imposition;
mod ink;
mod inspector_search;
mod library;
mod live;
mod outputs;
mod transfer;
mod transport;
mod updates;
pub use live::Headless;
pub use transport::{Call, MAX, Reply, call_live};

mod polygon;
mod production;
mod raster;
mod resources;
mod review;
mod selection;
mod sheet;
mod snapping;
mod templates;
#[cfg(test)]
mod workflow;
use icons::Icon;
mod model;
mod paint;
mod panels;
mod picker;
mod preferences;
use eframe::egui::*;
use model::*;
use paint::PURPLE;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    Cards,
    Spreadsheet,
    Library,
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Object,
    Card,
    Frame,
    Draw,
}
#[derive(Clone)]
struct State {
    game: Game,
    assets: Vec<Arc<files::Asset>>,
    sources: BTreeMap<usize, PathBuf>,
    textures: BTreeMap<usize, TextureHandle>,
    back: bool,
    deck: usize,
    rows: Vec<usize>,
    selected: usize,
    preview: Option<usize>,
}
impl State {
    fn new(game: Game) -> Self {
        Self {
            rows: vec![0; game.decks.len()],
            game,
            assets: vec![],
            sources: BTreeMap::new(),
            textures: BTreeMap::new(),
            deck: 0,
            selected: 2,
            preview: None,
            back: false,
        }
    }
    fn same_document(&self, other: &Self) -> bool {
        self.game == other.game
            && self.assets.len() == other.assets.len()
            && self
                .assets
                .iter()
                .zip(&other.assets)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    }
    fn deck(&self) -> &Deck {
        &self.game.decks[self.deck]
    }
    fn row(&self) -> usize {
        self.rows[self.deck]
    }
    fn template(&self) -> usize {
        self.preview
            .and_then(|id| self.deck().faces(self.back).iter().position(|t| t.id == id))
            .unwrap_or_else(|| self.deck().face_index(self.row(), self.back))
    }
    fn assign(&mut self, id: usize) {
        self.preview = None;
        let row = self.row();
        self.game.decks[self.deck].assign(row, self.back, id);
        self.check();
    }
    fn strokes(&mut self) -> &mut Vec<Line> {
        let back = self.back;
        self.card_mut().strokes(back)
    }
    fn layers(&self) -> &[Layer] {
        &self.deck().faces(self.back)[self.template()].layers
    }
    fn template_mut(&mut self) -> &mut Template {
        let t = self.template();
        &mut self.game.decks[self.deck].faces_mut(self.back)[t]
    }
    fn card_mut(&mut self) -> &mut Card {
        let row = self.row();
        &mut self.game.decks[self.deck].cards[row]
    }
    fn check(&mut self) {
        self.selected = self.selected.min(self.layers().len().saturating_sub(1))
    }
}
struct Drag {
    members: Vec<(usize, [f32; 4])>,
    origin: Pos2,
    initial: [f32; 4],
    handle: [i8; 2],
}
struct Studio {
    exchange: Option<PathBuf>,
    live: Option<transport::Link>,
    state: State,
    undo: Vec<State>,
    redo: Vec<State>,
    editing: Option<State>,
    skip_history: bool,
    panels: [bool; 3],
    restore: [bool; 3],
    tab: Tab,
    tool: Tool,
    full: bool,
    review: bool,
    output: review::PanelState,
    job: Option<production::Job>,
    drag: Option<Drag>,
    vertex: Option<usize>,
    extra: Vec<usize>,
    canvas: canvas::View,
    snap: bool,
    inspector_query: String,
    inspector_jump: Option<inspector_search::Target>,
    filter: String,
    data_opacity: f32,
    copy_targets: Vec<(bool, usize)>,
    pen: [u8; 3],
    on_image: bool,
    brush: ink::Brush,
    erase: bool,
    help: Option<help::Topic>,
    width: f32,
    preferences: preferences::Preferences,
    updates: updates::Updates,
    path: Option<PathBuf>,
    saved: State,
    autosaved: Option<State>,
    recovery: Option<PathBuf>,
    next_save: Option<std::time::Instant>,
    field_name: String,
    column_edit: Option<(usize, String)>,
    grid: grid::View,
    compact: bool,
    fill: Option<sheet::Fill>,
    columns_open: bool,
    excel: Option<excel::Import>,
    library: library::Library,
    transfer: Option<transfer::CopyPlan>,
    font_view: bool,

    field_image: bool,
    status: String,
    dirty: bool,
    confirm: Option<files::Action>,
}
impl Studio {
    fn new() -> Self {
        Self::with_game(Game::demo())
    }
    fn with_game(game: Game) -> Self {
        let mut state = State::new(game);
        state.check();
        Self {
            exchange: None,
            live: None,
            state: state.clone(),
            undo: vec![],
            redo: vec![],
            editing: None,
            skip_history: false,
            panels: [true; 3],
            restore: [true; 3],
            tool: Tool::Object,
            tab: Tab::Cards,
            full: false,
            review: false,
            output: review::PanelState::default(),
            job: None,
            drag: None,
            vertex: None,
            extra: vec![],
            canvas: canvas::View::default(),
            snap: true,
            inspector_query: String::new(),
            inspector_jump: None,
            filter: String::new(),
            data_opacity: 1.,
            copy_targets: vec![],
            pen: [255, 244, 185],
            on_image: false,
            brush: ink::Brush::default(),
            erase: false,
            help: None,
            width: 4.,
            preferences: preferences::Preferences::default(),
            updates: Default::default(),
            path: None,
            saved: state,
            autosaved: None,
            recovery: None,
            next_save: None,
            field_name: String::new(),
            column_edit: None,
            grid: grid::View::default(),
            compact: false,
            fill: None,
            columns_open: false,
            excel: None,
            library: library::Library::default(),
            transfer: None,
            font_view: false,
            field_image: false,
            status: String::new(),
            dirty: false,
            confirm: None,
        }
    }
    fn finish(&mut self) {
        if let Some(old) = self.editing.take()
            && !old.same_document(&self.state)
        {
            if self.undo.len() >= 60 {
                self.undo.remove(0);
            }
            self.undo.push(old);
            self.redo.clear();
            self.dirty = !self.state.same_document(&self.saved);
        }
    }
    fn history(&mut self, back: bool) {
        self.finish();
        let (src, dst) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(old) = src.pop() {
            dst.push(std::mem::replace(&mut self.state, old));
            self.tool = Tool::Object;
            self.skip_history = true;
            self.dirty = !self.state.same_document(&self.saved);
            self.drag = None;
            self.vertex = None;
            self.extra.clear();
            self.copy_targets.clear();
        }
    }
    fn add(&mut self, mut layer: Layer) {
        let height = self.state.deck().height();
        layer.bounds[3] = layer.bounds[3].min(height);
        layer.bounds[1] = layer.bounds[1].min(height - layer.bounds[3]);
        self.vertex = None;
        self.extra.clear();
        self.state.template_mut().layers.push(layer);
        self.state.selected = self.state.layers().len() - 1;
        self.tool = Tool::Object;
        self.panels[1] = true;
    }
    fn toggle_canvas(&mut self) {
        if self.full {
            self.full = false;
        } else if self.panels == [false; 3] {
            self.panels = self.restore;
        } else {
            self.restore = self.panels;
            self.panels = [false; 3];
        }
    }
    fn layout_controls(&mut self, ui: &mut Ui) {
        ui.menu_button((Icon::Layout.atom(), "Layout", Icon::Down.atom()), |ui| {
            ui.set_min_width(162.);
            if ui
                .add(Icon::Expand.toggle("Canvas only", self.panels == [false; 3] && !self.full))
                .clicked()
            {
                self.full = false;
                self.toggle_canvas();
                ui.close();
            }
            ui.separator();
            ui.weak("Show panels");
            for (index, (icon, name)) in [
                (Icon::LeftPanel, "Project"),
                (Icon::RightPanel, "Inspector"),
                (Icon::BottomPanel, "Bottom panel"),
            ]
            .into_iter()
            .enumerate()
            {
                if ui.add(icon.toggle(name, self.panels[index])).clicked() {
                    self.full = false;
                    self.panels[index] = !self.panels[index];
                }
            }
            ui.separator();
            if ui.add(Icon::Restore.action("Show all panels")).clicked() {
                self.full = false;
                self.panels = [true; 3];
                ui.close();
            }
        });
        let hidden = self.panels == [false; 3];
        let (icon, hint) = if self.full || hidden {
            (Icon::Restore, "Restore workspace")
        } else {
            (Icon::Expand, "Canvas only")
        };
        if icon.compact(ui, true, hint).clicked() {
            self.toggle_canvas();
        }
        ui.separator();
    }
    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(
                Button::new(Icon::Brand.atom())
                    .frame(false)
                    .sense(Sense::hover()),
            );
            if ui.max_rect().width()>920. {ui.label(
                RichText::new("Card Wizard")
                    .font(studio_font(17., true))
                    .strong(),
            );}
            self.updates.badge(ui,&mut self.preferences);
            ui.separator();
            ui.menu_button((Icon::File.atom(), "File", Icon::Down.atom()), |ui| {
                for (label, action) in [
                    ("New game", files::Action::New),
                    ("Open Studio…", files::Action::Open),
                    ("Recover autosave…", files::Action::Recover),
                    ("Save", files::Action::Save),
                    ("Save As…", files::Action::SaveAs),
                ] {
                    if ui.button(label).clicked() {
                        ui.close();
                        self.request(action, ui.ctx());
                    }
                }
                ui.separator();
                ui.menu_button("Autosave", |ui| self.autosave_settings(ui));
                if !self.preferences.recent.is_empty(){
                    ui.menu_button("Open recent",|ui|{
                        for (index,path) in self.preferences.recent.clone().iter().enumerate(){
                            if ui.button(path.file_name().unwrap_or_default().to_string_lossy()).on_hover_text(path.display().to_string()).clicked(){
                                self.request(files::Action::Recent(index),ui.ctx());ui.close();break;
                            }
                        }
                        ui.separator();
                        if ui.button("Clear recent list").clicked(){self.preferences.recent.clear();ui.close();}
                    });
                }
                ui.separator();
                ui.weak("MCP server · Codex Desktop");
                let label=if self.live.is_some(){"Disable MCP live editing"}else{"Enable MCP live editing"};
                if ui.button(label).on_hover_text("Connect the Card Wizard MCP server to this window for live editing in Codex Desktop.").clicked(){
                    self.toggle_live(ui.ctx());
                    ui.close();
                }
                if self.live.is_some() && ui.button("MCP file folder…").on_hover_text(self.folder().display().to_string()).clicked(){
                    ui.close();
                    if let Some(p)=rfd::FileDialog::new().pick_folder(){
                        self.exchange=Some(p);
                        if let Some(link)=&mut self.live{link.changed();}
                    }
                }
                guides::MCP.link(ui);
                ui.separator();
                self.excel_menu(ui);
                self.output_menu(ui);
                if ui.button("Help   F1").clicked() {
                    self.show_help();
                    ui.close();
                }
                guides::HOME.link(ui);
                if let Some(path) = &self.path {
                    ui.add(
                        Label::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .truncate(),
                    )
                    .on_hover_text(path.display().to_string());
                }
                ui.label("Game name");
                ui.text_edit_singleline(&mut self.state.game.name);
            });
            let title = format!("{}{}", self.state.game.name,if self.dirty {" *"} else {""});
            let reserve = if self.live.is_some(){510.}else{420.};
            ui.allocate_ui(vec2((ui.available_width()-reserve).clamp(50.,360.),26.),|ui|{ui.add(Label::new(&title).truncate()).on_hover_text(title);});
            if self.live.is_some() && ui.selectable_label(true,"MCP live").on_hover_text("Local tools can edit this project. Click to disconnect.").clicked(){
                self.toggle_live(ui.ctx());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.review {
                    "Back to editor"
                } else {
                    "Review deck"
                };
                if ui.add(Icon::Review.toggle(label, self.review)).clicked() {
                    self.full=false; self.review = !self.review;
                    self.output.view = review::View::Grid;
                }
                ui.separator();
                if !self.review {
                    self.layout_controls(ui);
                }
                if Icon::Redo
                    .compact(ui, !self.redo.is_empty(), "Redo (Ctrl+Y)")
                    .clicked()
                {
                    self.history(false)
                }
                if Icon::Undo
                    .compact(
                        ui,
                        !self.undo.is_empty() || self.editing.is_some(),
                        "Undo (Ctrl+Z)",
                    )
                    .clicked()
                {
                    self.history(true)
                }
            });
        });
    }
}
impl Studio {
    fn inspector_panel(&mut self, ui: &mut Ui) {
        Panel::right("inspector")
            .resizable(true)
            .default_size(self.preferences.sizes[1])
            .size_range(173.0..=(ui.available_width() - 250.).clamp(175., 480.))
            .show(ui, |ui| {
                self.preferences.sizes[1] = ui.available_width() + 16.;
                self.searchable_inspector(ui);
            });
    }
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.updates.tick(&ctx, &mut self.preferences);
        self.poll_live(&ctx);
        let before = self.state.clone();
        self.skip_history = false;
        if self.job.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.status = "Cancel or finish export before closing.".into();
        }
        if self.job.is_none() && ctx.input(|i| i.viewport().close_requested()) && self.dirty {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(files::Action::Quit);
        }
        if self.job.is_none()
            && self.excel.is_none()
            && self.fill.is_none()
            && self.confirm.is_none()
            && !ctx.text_edit_focused()
        {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.review {
                    self.review = false
                } else if self.full {
                    self.full = false;
                } else if self.vertex.is_some() {
                    self.vertex = None;
                } else {
                    self.end_preview();
                }
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                self.history(!ctx.input(|i| i.modifiers.shift))
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Y)) {
                self.history(false)
            }
        }
        if self.job.is_none()
            && self.excel.is_none()
            && self.fill.is_none()
            && self.confirm.is_none()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S))
        {
            let action = if ctx.input(|i| i.modifiers.shift) {
                files::Action::SaveAs
            } else {
                files::Action::Save
            };
            self.request(action, &ctx);
        }
        self.state.check();
        Panel::top("header")
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(27, 29, 38))
                    .inner_margin(Margin::symmetric(13, 9)),
            )
            .show(ui, |ui| self.header(ui));
        Panel::bottom("status").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let d = self.state.deck();
                let t = self.state.template();
                let face = &d.faces(self.state.back)[t];
                ui.label(format!(
                    "{}  /  {}  /  {}",
                    d.name,
                    face.name,
                    if self.state.back { "Back" } else { "Front" }
                ));
                ui.separator();
                let count = d
                    .cards
                    .iter()
                    .filter(|c| c.face(self.state.back) == face.id)
                    .count();
                ui.colored_label(
                    PURPLE,
                    if matches!(self.tool, Tool::Card | Tool::Draw) {
                        "This card only".to_owned()
                    } else {
                        format!(
                            "Template · {count} card{}",
                            if count == 1 { "" } else { "s" }
                        )
                    },
                );
                ui.separator();
                self.deck_size_link(ui);
                if !self.status.is_empty() {
                    ui.label(&self.status);
                    if ui.small_button("×").clicked() {
                        self.status.clear()
                    }
                }
            });
        });
        if self.review {
            CentralPanel::default().show(ui, |ui| self.review_panel(ui));
        } else if self.full {
            CentralPanel::default().show(ui, |ui| self.bottom(ui));
        } else {
            if self.panels[2] {
                let min = if self.tab == Tab::Library {
                    216.
                } else if self.tab == Tab::Spreadsheet
                    && (self.grid.range || self.grid.transformed())
                {
                    202.
                } else {
                    148.
                };
                let max = (ui.available_height() - 255.).max(min);
                Panel::bottom(("bottom", self.tab as u8))
                    .resizable(true)
                    .default_size(self.preferences.sizes[2 + self.tab as usize])
                    .size_range(min..=max)
                    .show(ui, |ui| {
                        self.preferences.sizes[2 + self.tab as usize] = ui.available_height() + 4.;
                        self.bottom(ui);
                    });
            }
            if self.panels[0] {
                Panel::left("project")
                    .resizable(true)
                    .default_size(self.preferences.sizes[0])
                    .size_range(162.0..=(ui.available_width() * 0.36).max(170.))
                    .show(ui, |ui| {
                        self.preferences.sizes[0] = ui.available_width() + 16.;
                        self.project(ui);
                    });
            }
            self.state.check();
            if self.panels[1] {
                self.inspector_panel(ui);
            }
            self.state.check();
            CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(21, 22, 30))
                        .inner_margin(10),
                )
                .show(ui, |ui| self.editor(ui));
        }
        self.library_dialog(&ctx);
        self.transfer_dialog(&ctx);
        self.fill_dialog(&ctx);
        if self.columns_open {
            self.columns_dialog(&ctx);
        }
        if self.confirm.is_none() {
            self.excel_dialog(&ctx);
        }
        self.confirm_dialog(&ctx);
        self.help_dialog(&ctx);
        self.export_progress(&ctx);
        resources::sync_fonts(&ctx, &self.state.deck().fonts);
        if before.deck != self.state.deck
            || before.back != self.state.back
            || before.template() != self.state.template()
        {
            self.extra.clear();
            self.vertex = None;
            self.drag = None;
        }
        let changed = !before.same_document(&self.state);
        if changed && let Some(link) = &mut self.live {
            link.changed();
        }
        if !self.skip_history && changed {
            self.editing.get_or_insert(before);
            self.dirty = !self.state.same_document(&self.saved);
            self.redo.clear();
        }
        if !ctx.input(|i| i.pointer.any_down())
            && (!ctx.text_edit_focused() || ctx.input(|i| i.pointer.any_released()))
        {
            self.finish()
        }
        // Include edits committed on the drop frame in the save decision.
        self.handle_project_drop(&ctx);
        self.autosave(&ctx);
        self.store_preferences();
    }
}
// Keep UI fonts separate from card typography. Fall back to the bundled
// proportional faces when the system font isn't installed.
fn studio_font(size: f32, bold: bool) -> FontId {
    FontId::new(
        size,
        FontFamily::Name(if bold { "Studio Semibold" } else { "Studio" }.into()),
    )
}

fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    #[cfg_attr(not(windows), allow(unused_variables, unused_mut))]
    for (bold, file) in [(false, "segoeui.ttf"), (true, "seguisb.ttf")] {
        let family = studio_font(14., bold).family;
        let mut faces = fonts.families[&FontFamily::Proportional].clone();
        #[cfg(windows)]
        if let Some(bytes) = std::env::var_os("WINDIR").and_then(|dir| {
            std::fs::read(std::path::PathBuf::from(dir).join("Fonts").join(file)).ok()
        }) {
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(bytes).into());
            faces.insert(0, file.into());
        }
        fonts.families.insert(family, faces);
    }
    designer::install_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, studio_style);
}

fn studio_style(s: &mut Style) {
    s.spacing.item_spacing = vec2(7., 6.);
    s.spacing.window_margin = Margin::same(12);
    s.text_styles
        .insert(TextStyle::Body, studio_font(14., false));
    s.text_styles
        .insert(TextStyle::Button, studio_font(14., false));
    let v = &mut s.visuals;
    v.panel_fill = Color32::from_rgb(33, 36, 46);
    v.window_fill = Color32::from_rgb(37, 40, 51);
    v.extreme_bg_color = Color32::from_rgb(23, 26, 35);
    v.text_edit_bg_color = Some(v.extreme_bg_color);
    v.weak_text_color = Some(Color32::from_rgb(173, 180, 201));
    v.selection.bg_fill = Color32::from_rgb(68, 56, 104);
    v.selection.stroke = Stroke::new(1., Color32::from_rgb(223, 211, 255));
    let edge = Stroke::new(1., Color32::from_rgb(69, 75, 92));
    v.window_stroke = edge;
    v.widgets.noninteractive.bg_stroke = edge;
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(219, 224, 237);
    for (state, fill) in [
        (&mut v.widgets.inactive, [47, 52, 66]),
        (&mut v.widgets.hovered, [65, 72, 91]),
        (&mut v.widgets.active, [77, 67, 121]),
        (&mut v.widgets.open, [68, 56, 104]),
    ] {
        state.weak_bg_fill = paint::rgb(fill);
        state.bg_fill = paint::rgb(fill);
        state.bg_stroke = edge;
        state.fg_stroke.color = Color32::from_rgb(235, 238, 250);
        state.corner_radius = 5.into();
        state.expansion = 0.;
    }
    v.widgets.hovered.bg_stroke = Stroke::new(1., PURPLE);
    s.spacing.button_padding = vec2(9., 5.);
    s.spacing.interact_size.y = 28.;
    s.text_styles
        .insert(TextStyle::Small, studio_font(12., false));
}

mod smoke;
pub fn run() -> eframe::Result {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--smoke-test")) {
        let dir = PathBuf::from(
            std::env::args_os()
                .nth(2)
                .expect("New output folder required"),
        );
        if let Err(e) = smoke::run(&dir) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }

    eframe::run_native(
        concat!("Card Wizard Studio v", env!("CARGO_PKG_VERSION")),
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_drag_and_drop(true)
                .with_inner_size([1380., 920.])
                .with_min_inner_size([860., 620.]),
            ..Default::default()
        },
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            let mut app = Studio::new();
            app.load_preferences();
            app.recovery_notice();
            if let Some(path) = std::env::args_os().nth(1)
                && let Err(e) = app.open_from(&cc.egui_ctx, &PathBuf::from(path))
            {
                app.status = e;
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_populated_decks_render_both_faces() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        app.state = State::new(Game {
            name: "Blank".into(),
            decks: vec![Deck::blank(1)],
        });
        app.state.check();
        app.tab = Tab::Spreadsheet;
        app.tool = Tool::Card;
        for populated in [false, true] {
            if populated {
                let d = &mut app.state.game.decks[0];
                d.add_field("Cost", false);
                d.add_field("Badge", true);
                d.add_card();
                d.add_card();
            }
            for back in [false, true] {
                app.state.back = back;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                        ..Default::default()
                    },
                    |ui| {
                        Panel::bottom("sheet")
                            .default_size(200.)
                            .show(ui, |ui| app.bottom(ui));
                        Panel::left("project").show(ui, |ui| app.project(ui));
                        app.inspector_panel(ui);
                        CentralPanel::default().show(ui, |ui| app.editor(ui));
                    },
                );
                output.textures_delta.clear();
            }
        }
    }
    #[test]
    fn inspector_keeps_released_width() {
        for (tool, selection) in [
            (Tool::Object, 2),
            (Tool::Object, 0),
            (Tool::Object, 3),
            (Tool::Draw, 0),
            (Tool::Card, 0),
            (Tool::Frame, 0),
        ] {
            let ctx = Context::default();
            setup(&ctx);
            let mut app = Studio::new();
            app.add(Layer::shape());
            app.state.selected = selection;
            app.tool = tool;
            let mut frame = |x: f32, pressed: Option<bool>| {
                let pos = pos2(x, 120.);
                let mut events = vec![Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
                let mut width = 0.;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 650.))),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        app.inspector_panel(ui);
                        width = 1000. - ui.available_rect_before_wrap().right();
                    },
                );
                output.textures_delta.clear();
                width
            };
            for target in [202., 340., 173.] {
                let edge = 1000. - frame(500., None);
                frame(edge, Some(true));
                frame(1000. - target, None);
                let released = frame(1000. - target, Some(false));
                assert!(
                    (released - target).abs() < 1.,
                    "expected {target}, got {released}"
                );
                for x in [420., 380., 900., 660.] {
                    assert_eq!(released, frame(x, None));
                }
            }
        }
    }
}
