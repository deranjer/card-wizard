//! Studio shares a repository with the original Wails app. Never offer its releases.
use super::*;
use semver::Version;
use serde::Deserialize;
use std::{
    sync::mpsc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/deranjer/card-wizard/releases";
const API: &str = "https://api.github.com/repos/deranjer/card-wizard/releases?per_page=100";
const DAY: u64 = 86400;

fn package() -> String {
    let (os, ext) = match std::env::consts::OS {
        "windows" => ("windows", "zip"),
        "macos" => ("macos", "zip"),
        other => (other, "tar.gz"),
    };
    format!("CardWizardStudio-{os}-{}.{ext}", std::env::consts::ARCH)
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}
fn newest(releases: Vec<Release>, asset: &str) -> Option<Version> {
    releases
        .into_iter()
        .filter(|r| {
            !r.draft
                && !r.prerelease
                && r.assets
                    .iter()
                    .any(|a| a.name == asset && a.state == "uploaded" && a.size > 0)
        })
        .filter_map(|r| Version::parse(r.tag_name.strip_prefix("studio-v")?).ok())
        .filter(|v| v.pre.is_empty() && v.build.is_empty())
        .max()
}
type Check = Result<Option<Version>, String>;
fn check() -> Check {
    let mut response = ureq::get(API)
        .header(
            "User-Agent",
            concat!("CardWizardStudio/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .config()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .call()
        .map_err(|e| format!("GitHub check failed · {e}"))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    let releases = serde_json::from_slice(&bytes).map_err(|_| "Unexpected response from GitHub")?;
    Ok(newest(releases, &package()))
}
#[derive(Default)]
pub(super) struct Updates {
    pending: Option<mpsc::Receiver<Check>>,
    result: Option<Check>,
    started: bool,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Updates {
    fn start(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(check());
            ctx.request_repaint();
        });
    }
    pub fn tick(&mut self, ctx: &Context, p: &mut preferences::Preferences) {
        if !self.started {
            self.started = true;
            if p.auto_updates && (p.checked > now() || now().saturating_sub(p.checked) >= DAY) {
                self.start(ctx);
            }
        }
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Update check interrupted".into()),
            };
            if let Ok(latest) = &result {
                p.checked = now();
                p.latest = latest.as_ref().map(ToString::to_string);
            }
            self.result = Some(result);
            self.pending = None;
        }
    }
    pub fn badge(&mut self, ui: &mut Ui, p: &mut preferences::Preferences) {
        let latest = p
            .latest
            .as_deref()
            .and_then(|s| Version::parse(s).ok())
            .filter(|v| {
                v.pre.is_empty() && v.build.is_empty() && *v > Version::parse(VERSION).unwrap()
            });
        let mut title = RichText::new(format!("v{VERSION}")).small();
        if latest.is_some() {
            title = RichText::new(format!("v{VERSION} · Update"))
                .color(Color32::from_rgb(120, 230, 183))
                .strong();
        }
        ui.menu_button(title, |ui| {
            ui.set_width(275.);
            ui.strong(format!("Card Wizard Studio v{VERSION}"));
            ui.weak(format!(
                "{} · {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ));
            ui.separator();
            if let Some(v) = &latest {
                ui.hyperlink_to(
                    format!("Update available · v{v}"),
                    format!("{RELEASES}/tag/studio-v{v}"),
                );
                ui.label(format!("Download {}", package()));
            }
            if self.pending.is_some() {
                ui.label("Checking GitHub…");
            } else {
                match &self.result {
                    Some(Err(e)) => {
                        ui.label(e);
                    }
                    Some(Ok(None)) => {
                        ui.label("No stable Studio package published for this platform yet.");
                    }
                    Some(Ok(Some(_))) if latest.is_none() => {
                        ui.label("Studio is up to date.");
                    }
                    _ => {}
                }
            }
            if ui
                .add_enabled(self.pending.is_none(), Button::new("Check for updates"))
                .clicked()
            {
                self.start(ui.ctx());
            }
            if ui
                .checkbox(&mut p.auto_updates, "Check GitHub on startup")
                .on_hover_text("At most once a day. Only checks release metadata.")
                .changed()
                && p.auto_updates
            {
                self.start(ui.ctx());
            }
            ui.hyperlink_to("View GitHub releases", RELEASES);
        })
        .response
        .on_hover_text(if latest.is_some() {
            "Studio update available"
        } else {
            "Version and updates"
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_filter_ignores_legacy_and_unusable_assets() {
        let mut items = Vec::new();
        for (tag, name, pre, draft, size) in [
            ("v9.9.9", "win", false, false, 3),
            ("studio-v3.0.0", "mac", false, false, 3),
            ("studio-v4.0.0", "win", true, false, 3),
            ("studio-v5.0.0", "win", false, true, 3),
            ("studio-v6.0.0-beta", "win", false, false, 3),
            ("studio-v7.0.0", "win", false, false, 0),
            ("studio-v0.10.0", "win", false, false, 3),
            ("studio-v0.9.0", "win", false, false, 3),
        ] {
            items.push(serde_json::json!({"tag_name":tag,"assets":[{"name":name,"state":"uploaded","size":size}],"prerelease":pre,"draft":draft}));
        }
        assert_eq!(
            newest(serde_json::from_value(items.into()).unwrap(), "win")
                .unwrap()
                .to_string(),
            "0.10.0"
        );
    }
    #[test]
    #[ignore = "network smoke test"]
    fn github_release_feed() {
        println!("{:?}", check().unwrap());
    }
}
