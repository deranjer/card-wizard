use super::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Topic {
    Design,
    Data,
    Assets,
    Print,
}
const PROMPT: &str = "Create a spreadsheet for my card game. Return tab-separated values with one header row and one row per unique card. Use these columns in order: ID, Count, Front Style, Back Style, Name, Effect. Use unique lowercase hyphenated text IDs, positive integer counts, and short rules text. Keep style cells blank for default templates. Put any extra text fields in separate columns after Effect. Do not include formulas or commentary. My game idea is ";
impl Topic {
    fn guide(self, fonts: bool) -> guides::Guide {
        match self {
            Self::Design => guides::LAYERS,
            Self::Data => guides::DATA,
            Self::Assets if fonts => guides::FONTS,
            Self::Assets => guides::IMAGES,
            Self::Print => guides::PRINT,
        }
    }
}

impl Studio {
    pub fn show_help(&mut self) {
        self.help = Some(if self.review {
            Topic::Print
        } else if self.panels[2] && self.tab == Tab::Library {
            Topic::Assets
        } else if self.tool == Tool::Card || self.tab == Tab::Spreadsheet {
            Topic::Data
        } else {
            Topic::Design
        });
    }
    pub fn help_dialog(&mut self, ctx: &Context) {
        if ctx.input(|i| i.key_pressed(Key::F1)) {
            self.show_help();
        }
        let Some(topic) = &mut self.help else { return };
        let mut open = true;
        Window::new("Studio help").open(&mut open).default_width(470.).show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{for t in [Topic::Design,Topic::Data,Topic::Assets,Topic::Print]{ui.selectable_value(topic,t,format!("{t:?}"));}});
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.weak("Online guides");
                topic.guide(self.font_view).link(ui);
                if *topic == Topic::Assets {
                    topic.guide(!self.font_view).link(ui);
                }
                guides::TROUBLESHOOTING.link(ui);
            });
            ui.separator();
            let entries=match topic{
                Topic::Design=>[
                    ("Shared templates","In Cards, adjust Thumbnail size or drag the panel’s top edge. Select a template to preview it. Editing a layer changes all linked cards. Duplicate the template and assign the copy to make a one-card variant."),
                    ("Canvas","Scroll to zoom. Middle-drag or hold Space and drag to pan. Open the percentage menu to fit or place guides. Use arrow keys to nudge. Use Layout to show panels or restore the workspace. Search the inspector by key or value. Choose a result to jump, press Enter for the first match or Esc to clear. Shift-click layers to move or resize together. Group in the inspector and reuse via Components. Hover a layer row to hide it with the eye or lock it with the padlock. Active icons stay visible. Right-click a layer name for stacking commands. Hold Alt to bypass snapping. Select a shape and use Edit points to adjust its outline. Escape exits point editing."),
                    ("Drawing","Select an image before Draw to anchor strokes to it. Choose Whole card for freehand marks. Drawings belong to this card and face. Erase stroke removes an entire line."),
                    ("Shortcuts","Drop a .cwstudio file onto Studio to open it. Ctrl+S saves. Ctrl+Shift+S saves a copy. Ctrl+Z and Ctrl+Y undo and redo. F1 opens help. File → Autosave controls recovery copies. The default is every minute. File → Recover autosave opens a copy.")],
                Topic::Data=>[
                    ("Card data","Set deck dimensions, defaults and paper in Card data. Set Copies to the quantity you want printed."),
                    ("Spreadsheet","Use Fill to copy one cell across a range. Add fields from Columns. Drag a header divider to resize, double-click it to fit one column, or choose Fit all. Right-click a thumbnail or ID to manage a card. Click a header to sort or right-click to filter. In Range, drag across cells, copy or paste a block, or fill down. F2 edits one cell. Use a field as the source of a text or image layer. Compact cells accept names or #IDs."),
                    ("Excel","Import XLSX, CSV or TSV. Merge by ID to keep omitted cards or replace to remove them. Matching IDs retain drawings. Inspect removals before applying."),
                    ("Generate sample data","Copy the prompt below, add a game idea, then paste the tab-separated result into Excel.")],
                Topic::Assets=>[
                    ("Images","Scroll the Library grid or use Previous and Next beside the tabs. Expand the panel to see more rows. Import multiple images in Library. A purple outline marks the selection. Click the use count to find references. Use the trash icon to remove unused imported images. Choose an image layer to change its fixed artwork, or Card data to change one card."),
                    ("Replacement","Replace everywhere updates all references. Reload uses local source paths during this session. Embedded images work after reopening."),
                    ("Fonts","Import TTF, OTF, WOFF or WOFF2 in Library → Fonts. Select a text layer and apply the face. Imported fonts belong to one deck."),
                    ("Portability","Save as .cwstudio to include artwork, imported fonts and layers. Excel carries data and names only.")],
                Topic::Print=>[
                    ("Review","Preflight checks text and image fields. In Proof, use Left and Right to switch cards. Both sides shows the front and back together. Cards, Proof and Print each have their own zoom. Use the slider, plus and minus buttons, Ctrl + wheel or pinch. Reset restores the gallery. Fit centers a proof or sheet. Switch faces or decks, then Edit card to return. Statistics shows unique cards and printed quantities."),
                    ("PNG","Choose Export PNG to create a new folder with two files per unique card. 300 dpi is a good starting point."),
                    ("Duplex PDF","Print uses deck dimensions and copy counts. Check both sides of the last sheet. Save PDF, then print portrait at 100% with long-edge duplex."),
                    ("Calibration","Print the Calibration PDF at actual size, portrait, long-edge duplex. Measure the 100 mm scale. Viewed from the back, adjust Page setup offsets right (+X) or down (+Y) to center the squares on the front crosses. Check the dimensions with a ruler and hold the sheet up to light to verify registration. Printer offsets can vary.")],
            };
            for (title,body) in entries{ui.strong(title);ui.label(body);ui.add_space(5.);}
            if *topic==Topic::Data && ui.button("Copy spreadsheet prompt").clicked(){ctx.copy_text(PROMPT.to_owned());}
        });
        if !open {
            self.help = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f1_opens_contextual_help_without_browser_commands() {
        let mut app = Studio::new();
        app.panels[2] = true;
        app.tool = Tool::Object;
        for (tab, review, expected) in [
            (Tab::Cards, false, Topic::Design),
            (Tab::Spreadsheet, false, Topic::Data),
            (Tab::Library, false, Topic::Assets),
            (Tab::Library, true, Topic::Print),
        ] {
            app.tab = tab;
            app.review = review;
            app.help = None;
            let input = RawInput {
                events: vec![Event::Key {
                    key: Key::F1,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            };
            let mut frame = Context::default().run_ui(input, |ui| app.help_dialog(ui.ctx()));
            frame.textures_delta.clear();
            assert_eq!(app.help, Some(expected));
            assert!(
                !frame
                    .platform_output
                    .commands
                    .iter()
                    .any(|command| matches!(command, OutputCommand::OpenUrl(_)))
            );
        }
    }
}
