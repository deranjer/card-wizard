// Only fixed public paths are opened. Project and selection data stay in Studio.
use eframe::egui::{OpenUrl, Ui};

const ROOT: &str = "https://deranjer.github.io/card-wizard/";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Guide(&'static str, &'static str);

pub(super) const HOME: Guide = Guide("", "Online documentation");
pub(super) const LAYERS: Guide = Guide("workspace/#layers", "Layers and workspace");
pub(super) const TEMPLATES: Guide = Guide("templates/", "Shared templates");
pub(super) const DATA: Guide = Guide("editing/", "Cards and spreadsheets");
pub(super) const IMAGES: Guide = Guide("artwork/", "Artwork and images");
pub(super) const FONTS: Guide = Guide("fonts/", "Fonts and typography");
pub(super) const PRINT: Guide = Guide("printing/", "Print and export");
pub(super) const CALIBRATION: Guide =
    Guide("printing/#calibrate-duplex-printing", "Duplex calibration");
pub(super) const RECOVERY: Guide = Guide("studio/#autosave-and-recovery", "Autosave and recovery");
pub(super) const MCP: Guide = Guide("live-editing/", "MCP setup");
pub(super) const TROUBLESHOOTING: Guide = Guide("troubleshooting/", "Troubleshooting");

impl Guide {
    fn url(self) -> String {
        format!("{ROOT}{}", self.0)
    }

    pub(super) fn link(self, ui: &mut Ui) {
        ui.hyperlink_to(self.1, self.url())
            .on_hover_text("Open online documentation in your browser");
    }

    pub(super) fn button(self, ui: &mut Ui) {
        if ui
            .small_button("?")
            .on_hover_text(format!("Open {} in your browser", self.1))
            .clicked()
        {
            ui.ctx().open_url(OpenUrl::new_tab(self.url()));
        }
    }
}
