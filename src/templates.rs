use super::*;
impl Studio {
    pub fn end_preview(&mut self) {
        self.state.preview = None;
        self.extra.clear();
        self.vertex = None;
        self.drag = None;
        self.filter.clear();
        self.copy_targets.clear();
        self.data_opacity = 1.;
        self.state.check();
    }
    pub fn browse(&mut self, id: usize) {
        self.end_preview();
        self.state.preview = Some(id);
        self.state.check();
        self.tool = Tool::Frame;
        self.panels[1] = true;
    }
    pub fn preview_bar(&mut self, ui: &mut Ui) {
        let Some(id) = self.state.preview else { return };
        let back = self.state.back;
        let row = self.state.row();
        ui.horizontal_wrapped(|ui| {
            let d = self.state.deck();
            let label = &d.faces(back)[self.state.template()].name;
            ui.colored_label(PURPLE, format!("Editing template · {label}"));
            if let Some(card) = d.cards.get(row) {
                let mut pick = row;
                ComboBox::from_id_salt("preview card")
                    .selected_text(&card.name)
                    .width(140.)
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.filter)
                                .hint_text("Find card")
                                .desired_width(150.),
                        );
                        let query = self.filter.to_lowercase();
                        for linked in [true, false] {
                            ui.strong(if linked {
                                "Linked cards"
                            } else {
                                "Other cards"
                            });
                            for (i, c) in d.cards.iter().enumerate().filter(|(_, c)| {
                                (c.face(back) == id) == linked
                                    && c.name.to_lowercase().contains(&query)
                            }) {
                                ui.selectable_value(&mut pick, i, format!("{} · {}", c.id, c.name));
                            }
                        }
                    });
                self.state.rows[self.state.deck] = pick;
                let assigned = self.state.deck().cards[pick].face(back) == id;
                if ui
                    .add_enabled(
                        !assigned,
                        Button::new(if assigned {
                            "Assigned"
                        } else {
                            "Assign to card"
                        }),
                    )
                    .clicked()
                {
                    self.state.assign(id);
                    self.end_preview();
                }
            }
            if ui.button("Exit preview").clicked() {
                self.end_preview();
            }
        });
    }
    pub fn manage_template(&mut self, ui: &mut Ui) {
        if ui.button("Copy design to deck…").clicked() {
            self.start_transfer(transfer::Source::Design(
                self.state.back,
                self.state.template(),
            ));
        }
        let back = self.state.back;
        let d = self.state.deck();
        let id = d.faces(back)[self.state.template()].id;
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("{} #{}", if back { "Back" } else { "Front" }, id));
            if ui
                .small_button("Copy reference")
                .on_hover_text("Copy #ID for Excel and compact cells")
                .clicked()
            {
                ui.ctx().copy_text(format!("#{id}"));
            }
        });
        let default = if back {
            d.default_back
        } else {
            d.default_front
        };
        let used = d.cards.iter().filter(|c| c.face(back) == id).count();
        let mut replacement = None;
        if d.faces(back).len() > 1 {
            ui.menu_button("Delete template…", |ui| {
                ui.set_max_width(240.);
                ui.label(format!(
                    "Delete this design and reassign {used} card{}{}.",
                    if used == 1 { "" } else { "s" },
                    if default == id {
                        " and the deck default"
                    } else {
                        ""
                    }
                ));
                ui.strong("Replace with");
                for t in d.faces(back).iter().filter(|t| t.id != id) {
                    if ui.button(format!("{} · {}", t.id, t.name)).clicked() {
                        replacement = Some(t.id);
                        ui.close();
                    }
                }
            });
        } else {
            ui.weak("Keep at least one template per face.");
        }
        let d = &mut self.state.game.decks[self.state.deck];
        if let Some(target) = replacement {
            if d.remove_template(back, id, target) {
                self.browse(target);
            }
            return;
        }
        if ui
            .add_enabled(
                default != id,
                Button::new(if default == id {
                    "Deck default"
                } else {
                    "Set as default"
                }),
            )
            .clicked()
        {
            if back {
                d.default_back = id
            } else {
                d.default_front = id
            }
        }
        if self.state.preview.is_some() {
            ui.label("Preview data opacity");
            ui.add(Slider::new(&mut self.data_opacity, 0.0..=1.).show_value(false))
                .on_hover_text("Fade linked text and images on the canvas only");
        } else if ui.button("Preview with card…").clicked() {
            self.browse(id);
        }
    }
    pub fn copy_layer_menu(&mut self, ui: &mut Ui) {
        let source = (
            self.state.back,
            self.state.deck().faces(self.state.back)[self.state.template()].id,
        );
        let d = self.state.deck();
        let mut apply = false;
        ui.menu_button("Copy to templates…", |ui| {
            for back in [false, true] {
                ui.strong(if back { "Backs" } else { "Fronts" });
                for t in d.faces(back) {
                    let key = (back, t.id);
                    if key == source {
                        continue;
                    }
                    let mut active = self.copy_targets.contains(&key);
                    if ui
                        .checkbox(&mut active, format!("{} · {}", t.id, t.name))
                        .changed()
                    {
                        self.copy_targets.retain(|k| *k != key);
                        if active {
                            self.copy_targets.push(key);
                        }
                    }
                }
            }
            if ui
                .add_enabled(
                    !self.copy_targets.is_empty(),
                    Button::new("Copy selected layer"),
                )
                .clicked()
            {
                apply = true;
                ui.close();
            }
        });
        if apply {
            let mut layer = self.state.layers()[self.state.selected].clone();
            layer.group = None;
            let d = &mut self.state.game.decks[self.state.deck];
            for (back, id) in self.copy_targets.drain(..) {
                if (back, id) != source
                    && let Some(t) = d.faces_mut(back).iter_mut().find(|t| t.id == id)
                {
                    t.layers.push(layer.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_is_independent_and_deletion_undo_restores_assignments() {
        let mut app = Studio::new();
        let initial = app.state.clone();
        app.browse(1);
        assert_eq!(app.state.template(), 1);
        assert!(initial.same_document(&app.state));
        app.end_preview();
        assert_eq!(app.state.template(), 0);
        app.editing = Some(initial.clone());
        let d = &mut app.state.game.decks[0];
        assert!(!d.remove_template(false, 0, 0));
        assert!(!d.remove_template(false, 0, 99));
        assert!(!d.remove_template(true, 0, 1));
        assert!(d.remove_template(false, 0, 1));
        assert_eq!(d.default_front, 1);
        assert!(d.cards.iter().all(|c| c.template == 1 && c.back == 0));
        assert!(!d.remove_template(false, 1, 0));
        app.finish();
        app.history(true);
        assert!(initial.same_document(&app.state));
        app.history(false);
        assert_eq!(app.state.deck().templates.len(), 1);
        assert_eq!(app.state.deck().default_front, 1);
    }
    #[test]
    fn preview_renders_with_unassigned_template_and_empty_deck() {
        let ctx = Context::default();
        setup(&ctx);
        let mut app = Studio::new();
        for empty in [false, true] {
            if empty {
                app.state.game.decks[0].cards.clear();
            }
            app.browse(1);
            app.data_opacity = 0.5;
            let before = app.state.clone();
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                    ..Default::default()
                },
                |ui| {
                    app.inspector_panel(ui);
                    CentralPanel::default().show(ui, |ui| app.editor(ui));
                },
            );
            out.textures_delta.clear();
            assert!(before.same_document(&app.state));
            assert_eq!(app.state.deck().face_id(0, false), 0);
        }
    }
}
