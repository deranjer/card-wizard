use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub recent: Vec<PathBuf>,
    pub sizes: [f32; 5],
    panels: [bool; 3],
    restore: [bool; 3],
    tab: usize,
    snap: bool,
    compact: bool,
    #[serde(skip)]
    enabled: bool,
    #[serde(skip)]
    last: Vec<u8>,
    #[serde(skip)]
    current: Option<PathBuf>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            recent: vec![],
            sizes: [238., 278., 197., 270., 226.],
            panels: [true; 3],
            restore: [true; 3],
            tab: 0,
            snap: true,
            compact: false,
            enabled: false,
            last: vec![],
            current: None,
        }
    }
}
fn file() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("CardWizardStudio")
            .join("workspace.json"),
    )
}
impl Studio {
    pub(super) fn swap_project(&mut self, mut next: Self) {
        next.preferences = std::mem::take(&mut self.preferences);
        next.panels = self.panels;
        next.restore = self.restore;
        next.tab = self.tab;
        next.compact = self.compact;
        next.snap = self.snap;
        next.exchange = self.exchange.take();
        // A manual switch ends access to the previous document. During an
        // MCP switch poll_live owns the link and advances its revision.
        *self = next;
    }
    pub(super) fn load_preferences(&mut self) {
        if let Some(file) = file()
            && let Ok(bytes) = std::fs::read(file)
            && let Ok(p) = serde_json::from_slice::<Preferences>(&bytes)
        {
            self.panels = p.panels;
            self.restore = p.restore;
            self.snap = p.snap;
            self.compact = p.compact;
            self.tab = match p.tab {
                1 => Tab::Spreadsheet,
                2 => Tab::Library,
                _ => Tab::Cards,
            };
            self.preferences = p;
        }
        self.preferences.enabled = true;
    }
    pub(super) fn store_preferences(&mut self) {
        let p = &mut self.preferences;
        if !p.enabled {
            return;
        }
        if p.current != self.path {
            p.current.clone_from(&self.path);
            if let Some(path) = &self.path {
                p.recent.retain(|item| item != path);
                p.recent.insert(0, path.clone());
                p.recent.truncate(10);
            }
        }
        p.panels = self.panels;
        p.restore = self.restore;
        p.tab = self.tab as usize;
        p.snap = self.snap;
        p.compact = self.compact;
        let Ok(bytes) = serde_json::to_vec(p) else {
            return;
        };
        if p.last == bytes {
            return;
        }
        if let Some(path) = file()
            && std::fs::create_dir_all(path.parent().unwrap()).is_ok()
            && std::fs::write(path, &bytes).is_ok()
        {
            p.last = bytes;
        }
    }
}
