use super::*;
use crate::imposition::LayoutPlan;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Grid,
    Proof,
    Print,
    Statistics,
    Preflight,
}
pub struct PanelState {
    pub view: View,
    pub dpi: u32,
    pub(super) sheet: u64,
    pub(super) grid_zoom: f32,
    proof_zoom: f32,
    both_sides: bool,
    print_zoom: f32,
    pub batch: std::collections::BTreeSet<usize>,
}
impl Default for PanelState {
    fn default() -> Self {
        Self {
            view: View::Grid,
            dpi: 300,
            sheet: 0,
            grid_zoom: 1.,
            proof_zoom: 1.,
            both_sides: false,
            print_zoom: 1.,
            batch: Default::default(),
        }
    }
}
fn stats(d: &Deck) -> [u64; 4] {
    [
        d.cards.len() as u64,
        d.cards.iter().map(|c| c.count as u64).sum(),
        d.templates.len() as u64,
        d.backs.len() as u64,
    ]
}
impl Studio {
    pub fn output_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Export and print", |ui| {
            if ui.button("Print preview and PDF…").clicked() {
                self.review = true;
                self.output.view = View::Print;
                self.output.sheet = 0;
                self.state.back = false;
                ui.close();
            }
            self.png_menu(ui);
        });
    }
    fn png_menu(&mut self, ui: &mut Ui) {
        ui.label("Pixels per inch");
        resolution(ui, &mut self.output.dpi);
        for (all, label) in [(false, "PNG · current deck…"), (true, "PNG · all decks…")] {
            if ui
                .button(label)
                .on_hover_text("One front and back per unique card, in a new folder")
                .clicked()
            {
                ui.close();
                self.start_export(false, all);
            }
        }
    }
    pub fn review_panel(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            self.deck_picker(ui, 155.);
            ui.separator();
            for (view, title) in [
                (View::Grid, "Cards"),
                (View::Proof, "Proof"),
                (View::Print, "Print"),
                (View::Statistics, "Statistics"),
                (View::Preflight, "Preflight"),
            ] {
                ui.selectable_value(&mut self.output.view, view, title);
            }
            guides::PRINT.button(ui);
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if !matches!(self.output.view, View::Statistics | View::Preflight) {
                let proof = self.output.view == View::Proof;
                let both = proof && self.output.both_sides;
                let front = ui
                    .selectable_label(!both && !self.state.back, "Front")
                    .clicked();
                let back = ui
                    .selectable_label(!both && self.state.back, "Back")
                    .clicked();
                if proof
                    && ui
                        .selectable_label(both, "Both sides")
                        .on_hover_text("Front on the left, back on the right")
                        .clicked()
                {
                    self.output.both_sides = true;
                    self.end_preview();
                }
                if front || back {
                    if proof {
                        self.output.both_sides = false;
                    }
                    self.state.back = back;
                    self.end_preview();
                }
            }
            ui.menu_button("Export PNG", |ui| self.png_menu(ui));
            let scale = match self.output.view {
                View::Grid => &mut self.output.grid_zoom,
                View::Proof => &mut self.output.proof_zoom,
                View::Print => &mut self.output.print_zoom,
                _ => return,
            };
            ui.separator();
            let width = ui.max_rect().width().min(340.);
            ui.allocate_ui(vec2(width, 28.), |ui| {
                zoom(ui, scale, self.output.view == View::Grid)
            });
        });
        ui.separator();
        match self.output.view {
            View::Statistics => self.statistics(ui),
            View::Print => self.print_panel(ui),
            _ if self.state.deck().cards.is_empty() => {
                ui.label("This deck has no cards. Add a card in the editor.");
            }
            View::Grid => {
                ui.weak("Click a card to edit it, or choose Proof to inspect the selected card.");
                self.gallery(ui, true)
            }
            View::Proof => self.proof(ui),
            View::Preflight => self.preflight(ui),
        }
    }
    fn statistics(&self, ui: &mut Ui) {
        ui.add_space(8.);
        ui.heading(format!(
            "{}   ·   {} decks",
            self.state.game.name,
            self.state.game.decks.len()
        ));
        ui.add_space(12.);
        ScrollArea::both().show(ui, |ui| {
            Grid::new("game totals")
                .min_col_width(108.)
                .striped(true)
                .spacing(vec2(18., 12.))
                .show(ui, |ui| {
                    for title in [
                        "Deck",
                        "Unique cards",
                        "Copies",
                        "Front templates",
                        "Back templates",
                    ] {
                        ui.strong(title);
                    }
                    ui.end_row();
                    let mut total = [0u64; 4];
                    for d in &self.state.game.decks {
                        ui.label(&d.name);
                        for (j, n) in stats(d).iter().enumerate() {
                            total[j] += n;
                            ui.label(n.to_string());
                        }
                        ui.end_row();
                    }
                    ui.strong("All decks");
                    for n in total {
                        ui.strong(n.to_string());
                    }
                    ui.end_row();
                });
        });
    }
    fn proof(&mut self, ui: &mut Ui) {
        let total = self.state.deck().cards.len();
        let mut row = self.state.row();
        let shortcuts = !ui.ctx().text_edit_focused()
            && !Popup::is_any_open(ui.ctx())
            && self.help.is_none()
            && self.confirm.is_none()
            && self.job.is_none()
            && self.excel.is_none()
            && !ui.input(|i| i.pointer.any_down());
        if shortcuts {
            ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                    row = row.saturating_sub(1);
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                    row = (row + 1).min(total - 1);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(row > 0, Button::new("Previous"))
                .on_hover_text("Left arrow")
                .clicked()
            {
                row -= 1;
            }
            ui.label(format!("{} / {total}", row + 1));
            if ui
                .add_enabled(row + 1 < total, Button::new("Next"))
                .on_hover_text("Right arrow")
                .clicked()
            {
                row += 1;
            }
            ui.strong(&self.state.deck().cards[row].name);
            if ui.button("Edit card").clicked() {
                self.review = false;
                self.full = false;
                self.end_preview();
            }
        });
        self.state.rows[self.state.deck] = row;
        self.state.check();
        let d = self.state.deck();
        let both = self.output.both_sides;
        let size = vec2(if both { 2. * W + 18. } else { W }, d.height());
        paper(
            ui,
            if both { "proof-pair" } else { "proof" },
            size,
            self.output.proof_zoom,
            |p, r| {
                let draw =
                    |rect, back| paint::card(p, rect, d, row, back, &self.state.textures, None);
                if both {
                    let card = vec2(r.width() * W / size.x, r.height());
                    draw(Rect::from_min_size(r.min, card), false);
                    draw(Rect::from_min_size(r.max - card, card), true);
                } else {
                    draw(r, self.state.back);
                }
            },
        );
    }
    fn print_panel(&mut self, ui: &mut Ui) {
        let d = &mut self.state.game.decks[self.state.deck];
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut d.paper, Paper::Letter, "Letter");
            ui.selectable_value(&mut d.paper, Paper::A4, "A4");
            ui.checkbox(&mut d.cut_guides, "Cut guides");
            resolution(ui, &mut self.output.dpi);
        });
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Page setup…", |ui| {
                ui.set_width(260.);
                ui.strong("Millimeters");
                let settings = &mut d.print;
                let mut custom = settings.custom.is_some();
                if ui
                    .checkbox(&mut custom, "Manual margins and gaps")
                    .changed()
                {
                    settings.custom = custom.then_some([5., 2.]);
                }
                let control = |ui: &mut Ui,
                               label: &str,
                               value: &mut f32,
                               range: std::ops::RangeInclusive<f32>| {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        ui.add(DragValue::new(value).speed(0.1).range(range).suffix(" mm"));
                    });
                };
                if let Some([margin, gap]) = &mut settings.custom {
                    control(ui, "Minimum margin", margin, 0.0..=70.);
                    control(ui, "Gap after bleed", gap, 0.0..=40.);
                }
                control(ui, "Edge bleed", &mut settings.bleed, 0.0..=10.);
                control(ui, "Safe inset", &mut settings.safe, 0.0..=20.);
                ui.weak("PDF bleed extends edge pixels. Safe guides appear only in preview.");
                ui.separator();
                ui.strong("Duplex correction");
                ui.label("Viewed from the front, if back marks appear right, increase X. If they appear low, decrease Y. Reverse for left or high.");
                control(ui, "Back X · right on back", &mut settings.offset[0], -15.0..=15.);
                control(ui, "Back Y · down on back", &mut settings.offset[1], -15.0..=15.);
                if ui.button("Reset page settings").clicked() {
                    *settings = Default::default();
                }
                guides::CALIBRATION.link(ui);
            });
            if ui.button("Calibration PDF…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf"])
                    .set_file_name("Duplex-check.pdf")
                    .save_file()
            {
                self.status = match production::calibration(&path, d.paper, d.print.offset) {
                    Ok(()) => format!("Created {}", path.display()),
                    Err(e) => format!("Choose a new PDF filename · {e}"),
                };
            }
            ui.weak(format!(
                "Bleed {} mm · Safe {} mm",
                d.print.bleed, d.print.safe
            ));
        });
        let plan = match LayoutPlan::new(d) {
            Ok(p) => p,
            Err(e) => {
                ui.colored_label(Color32::LIGHT_RED, e);
                return;
            }
        };
        let sheets = plan.sheets();
        self.output.sheet = self.output.sheet.min(sheets - 1);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.output.sheet > 0, Button::new("Previous"))
                .clicked()
            {
                self.output.sheet -= 1;
            }
            ui.label(format!("Sheet {} / {sheets}", self.output.sheet + 1));
            if ui
                .add_enabled(self.output.sheet + 1 < sheets, Button::new("Next"))
                .clicked()
            {
                self.output.sheet += 1;
            }
            ui.label(format!(
                "{} copies   ·   {} × {} per sheet   ·   {} pages",
                plan.copies(),
                plan.cols,
                plan.rows,
                sheets * 2
            ));
            ui.menu_button("Batch PDF…", |ui| {
                ui.set_min_width(245.);
                if ui.button("Select populated decks").clicked() {
                    self.output.batch = self
                        .state
                        .game
                        .decks
                        .iter()
                        .filter(|d| !d.cards.is_empty())
                        .map(|d| d.id)
                        .collect();
                }
                ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                    for deck in &self.state.game.decks {
                        let mut active = self.output.batch.contains(&deck.id);
                        if ui
                            .add_enabled(
                                !deck.cards.is_empty(),
                                Checkbox::new(
                                    &mut active,
                                    format!(
                                        "{} · {} × {} mm",
                                        deck.name, deck.size_mm[0], deck.size_mm[1]
                                    ),
                                ),
                            )
                            .changed()
                        {
                            if active {
                                self.output.batch.insert(deck.id);
                            } else {
                                self.output.batch.remove(&deck.id);
                            }
                        }
                    }
                });
                if ui
                    .add_enabled(
                        !self.output.batch.is_empty(),
                        Button::new("Save selected PDFs…"),
                    )
                    .clicked()
                {
                    ui.close();
                    self.start_export(true, true);
                }
            });
            if ui.button("Save PDF…").clicked() {
                self.start_export(true, false);
            }
        });
        ui.weak("Print at actual size (100%), portrait, two-sided, flip on long edge. Backs are mirrored by column.");
        let d = self.state.deck();
        paper(
            ui,
            "print",
            vec2(plan.paper[0], plan.paper[1]),
            self.output.print_zoom,
            |p, r| {
                p.rect_filled(r, 0., Color32::WHITE);
                let scale = r.width() / plan.paper[0];
                let at = |pt: Pos2| r.min + pt.to_vec2() * scale;
                for (row, b) in plan.slots(self.output.sheet, self.state.back) {
                    let rect = Rect::from_min_max(at(b.min), at(b.max));
                    if p.clip_rect().intersects(rect) {
                        if plan.bleed > 0. {
                            p.rect_filled(
                                rect.expand(plan.bleed * scale),
                                0.,
                                Color32::from_rgb(248, 182, 147),
                            );
                        }
                        paint::card(p, rect, d, row, self.state.back, &self.state.textures, None);
                        if d.print.safe > 0. {
                            p.rect_stroke(
                                rect.shrink(d.print.safe * scale),
                                0.,
                                Stroke::new(1., Color32::from_rgb(10, 175, 175)),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }
                if d.cut_guides {
                    for line in plan.guides(self.state.back) {
                        p.line_segment(line.map(at), Stroke::new(1., Color32::DARK_GRAY));
                    }
                }
            },
        );
    }
}
fn resolution(ui: &mut Ui, dpi: &mut u32) {
    ComboBox::from_id_salt("resolution")
        .width(100.)
        .selected_text(format!("{dpi} dpi"))
        .show_ui(ui, |ui| {
            for n in [150, 300, 600] {
                ui.selectable_value(dpi, n, format!("{n} dpi"));
            }
        });
}
fn zoom(ui: &mut Ui, value: &mut f32, grid: bool) {
    const MIN: f32 = 0.5;
    const MAX: f32 = 5.;
    if !Popup::is_any_open(ui.ctx()) && ui.ctx().current_pass_index() == 0 {
        *value = (*value * ui.input(|i| i.zoom_delta())).clamp(MIN, MAX);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        ui.label("Zoom")
            .on_hover_text("Ctrl + mouse wheel or pinch to zoom");
        if ui
            .add_enabled(*value > MIN, Button::new("−").min_size(vec2(26., 24.)))
            .on_hover_text("Zoom out")
            .clicked()
        {
            *value = (*value - 0.25).max(MIN);
        }
        ui.spacing_mut().slider_width = (ui.available_width() - 156.).clamp(48., 112.);
        ui.add(
            Slider::new(value, MIN..=MAX)
                .logarithmic(true)
                .show_value(false),
        )
        .on_hover_text("Drag to zoom, or use Ctrl + mouse wheel");
        if ui
            .add_enabled(*value < MAX, Button::new("+").min_size(vec2(26., 24.)))
            .on_hover_text("Zoom in")
            .clicked()
        {
            *value = (*value + 0.25).min(MAX);
        }
        ui.add_sized([48., 24.], Label::new(format!("{:.0}%", *value * 100.)));
        if ui
            .button(if grid { "Reset" } else { "Fit" })
            .on_hover_text("Restore 100%")
            .clicked()
        {
            *value = 1.;
        }
    });
}
fn paper(ui: &mut Ui, id: &str, size: Vec2, zoom: f32, paint: impl FnOnce(&Painter, Rect)) {
    let available = ui.available_size();
    let factor = ((available.x - 48.) / size.x)
        .min((available.y - 48.) / size.y)
        .max(0.01);
    let scaled = size * factor * zoom;
    ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (r, _) =
                ui.allocate_exact_size(available.max(scaled + Vec2::splat(30.)), Sense::hover());
            paint(ui.painter(), Rect::from_center_size(r.center(), scaled));
        });
}

pub(crate) fn issues(p: &Painter, d: &Deck) -> Vec<(usize, bool, usize, &'static str)> {
    let mut result = vec![];
    for (row, c) in d.cards.iter().enumerate() {
        for back in [false, true] {
            let t = &d.faces(back)[d.face_index(row, back)];
            for (i, l) in t.layers.iter().enumerate() {
                if !l.visible(c) || l.alpha(c) == 0 {
                    continue;
                }
                let message = match &l.kind {
                    Kind::Image {
                        field: Some(id), ..
                    } if !matches!(c.data.get(id), Some(Cell::Image(Some(_)))) => "Missing artwork",
                    Kind::Text {
                        style,
                        bold,
                        italic,
                        field,
                        value,
                    } => {
                        let text = paint::bound_text(d, c, row, *field, value);
                        if text.is_empty() {
                            continue;
                        }
                        let (galley, size, _) = designer::measure(
                            p,
                            vec2(l.bounds[2], l.bounds[3]),
                            &text,
                            Color32::WHITE,
                            *style,
                            (*bold, *italic),
                        );
                        if galley.size().x <= size.x + 0.1 && galley.size().y <= size.y + 0.1 {
                            continue;
                        }
                        "Text overflows"
                    }
                    _ => continue,
                };
                result.push((row, back, i, message));
            }
        }
    }
    result
}
impl Studio {
    fn preflight(&mut self, ui: &mut Ui) {
        let d = self.state.deck();
        let mut warnings = issues(ui.painter(), d);
        production_issues(
            d,
            |id| self.state.textures.get(&id).map(|t| t.size()),
            &mut warnings,
        );
        ui.heading(format!(
            "{} warnings across {} cards",
            warnings.len(),
            d.cards.len()
        ));
        ui.label("Both faces · Overflow, missing images, artwork below 300 dpi and text outside the safe area. Click to edit.");
        if !warnings.is_empty() {
            guides::TROUBLESHOOTING.link(ui);
        }
        let mut edit = None;
        ScrollArea::vertical().show_rows(ui, 30., warnings.len(), |ui, range| {
            for &(row, back, i, msg) in &warnings[range] {
                let face = if back { "Back" } else { "Front" };
                let layer = &d.faces(back)[d.face_index(row, back)].layers[i];
                if ui
                    .button(format!(
                        "{msg}    ·    {}. {}    /    {face}    /    {}",
                        row + 1,
                        d.cards[row].name,
                        layer.name
                    ))
                    .clicked()
                {
                    edit = Some((row, back, i));
                }
            }
        });
        if let Some((row, back, i)) = edit {
            self.state.rows[self.state.deck] = row;
            self.state.back = back;
            self.end_preview();
            self.select_layer(i, false);
            self.review = false;
            self.full = false;
            self.panels[1] = true;
        }
    }
}

#[test]
fn preflight_handles_hidden_and_bound_layers() {
    let mut d = Game::demo().decks.remove(0);
    d.cards.truncate(1);
    d.add_field("Badge", true);
    let mut image = Layer::image(None);
    if let Kind::Image { field, .. } = &mut image.kind {
        *field = Some(d.fields.last().unwrap().id);
    }
    let mut text = Layer::text();
    text.bounds = [0., 0., 12., 12.];
    if let Kind::Text { style, .. } = &mut text.kind {
        style.shrink = false;
        style.size = Some(64.);
    }
    let i = d.face_index(0, false);
    d.templates[i].layers = vec![image, text];
    let ctx = Context::default();
    setup(&ctx);
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let check = issues(ui.painter(), &d);
        assert!(
            check.contains(&(0, false, 0, "Missing artwork"))
                && check.contains(&(0, false, 1, "Text overflows"))
        );
        d.templates[i].layers[1].hidden = true;
        assert!(!issues(ui.painter(), &d).iter().any(|v| !v.1 && v.2 == 1));
        d.templates[i].layers[1].hidden = false;
    });
    output.textures_delta.clear();
}

pub(super) fn production_issues(
    d: &Deck,
    size: impl Fn(usize) -> Option<[usize; 2]>,
    warnings: &mut Vec<(usize, bool, usize, &'static str)>,
) {
    let units_per_mm = W / d.size_mm[0];
    let card = Rect::from_min_size(Pos2::ZERO, vec2(W, d.height()));
    let safe = card.shrink(d.print.safe * units_per_mm);
    for (row, c) in d.cards.iter().enumerate() {
        for back in [false, true] {
            for (i, l) in d.faces(back)[d.face_index(row, back)]
                .layers
                .iter()
                .enumerate()
            {
                if !l.visible(c) || l.alpha(c) == 0 {
                    continue;
                }
                let rect = paint::at(card, l.bounds);
                if let Kind::Text { field, value, .. } = &l.kind
                    && !paint::bound_text(d, c, row, *field, value).is_empty()
                    && [
                        rect.left_top(),
                        rect.right_top(),
                        rect.left_bottom(),
                        rect.right_bottom(),
                    ]
                    .into_iter()
                    .any(|p| !safe.contains(canvas::turn(p, rect.center(), l.rotation)))
                {
                    warnings.push((row, back, i, "Text outside safe area"));
                }
                if let Kind::Image {
                    asset,
                    field,
                    style,
                    ..
                } = &l.kind
                {
                    let id = match field {
                        Some(field) => match c.data.get(field) {
                            Some(Cell::Image(id)) => *id,
                            _ => None,
                        },
                        None => Some(asset.unwrap_or(c.art)),
                    };
                    if let Some([w, h]) = id.and_then(&size) {
                        let fitted = designer::image_rect(rect, w as f32 / h as f32, *style);
                        let dpi = (w as f32 / fitted.width()).min(h as f32 / fitted.height())
                            * units_per_mm
                            * 25.4;
                        if dpi < 299.5 {
                            warnings.push((row, back, i, "Image below 300 dpi"));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod zoom_tests {
    use super::*;
    #[test]
    fn review_zoom_is_local_to_each_view_and_never_edits_cards() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        app.review = true;
        let original = app.state.game.clone();
        let mut frame = |view: View, events: Vec<Event>| {
            app.output.view = view;
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(950., 680.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    CentralPanel::default().show(ui, |ui| app.review_panel(ui));
                },
            );
            out.textures_delta.clear();
            [
                app.output.grid_zoom,
                app.output.proof_zoom,
                app.output.print_zoom,
            ]
        };
        let wheel = |modifiers| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., 8.),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers,
        };
        frame(View::Grid, vec![]);
        assert_eq!(frame(View::Grid, vec![wheel(Modifiers::NONE)]), [1.; 3]);
        assert_eq!(frame(View::Grid, vec![Event::Zoom(12.)]), [5., 1., 1.]);
        assert_eq!(frame(View::Proof, vec![Event::Zoom(0.1)]), [5., 0.5, 1.]);
        assert_eq!(frame(View::Print, vec![Event::Zoom(2.)]), [5., 0.5, 2.]);
        assert_eq!(frame(View::Grid, vec![Event::Zoom(0.5)]), [2.5, 0.5, 2.]);
        assert!(frame(View::Grid, vec![wheel(Modifiers::COMMAND)])[0] > 2.5);
        assert!(original == app.state.game);
        assert!(!app.dirty);
    }
}

#[test]
fn proof_arrows_stop_at_ends_and_leave_the_pair_selected() {
    let ctx = Context::default();
    setup(&ctx);
    let mut app = Studio::new();
    app.review = true;
    app.output.view = View::Proof;
    app.output.both_sides = true;
    let last = app.state.deck().cards.len() - 1;
    let mut press = |key| {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(980., 600.))),
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                CentralPanel::default().show(ui, |ui| app.review_panel(ui));
            },
        );
        out.textures_delta.clear();
        assert!(app.output.both_sides);
        app.state.row()
    };
    assert_eq!(press(Key::ArrowLeft), 0);
    for n in 1..=last {
        assert_eq!(press(Key::ArrowRight), n);
    }
    assert_eq!(press(Key::ArrowRight), last);
    assert_eq!(press(Key::ArrowLeft), last - 1);
}
