use super::*;
use production::{Progress, write_pdf, write_pngs};
use std::{fs, path::Path};
pub fn run(dir: &Path) -> Result<(), String> {
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    let mut app = Studio::new();
    let defs = FontDefinitions::default();
    let font = defs.font_data[&defs.families[&FontFamily::Proportional][0]]
        .bytes()
        .to_vec();
    app.state.game.decks[0].import_font("Bundled".into(), font)?;
    if let Kind::Text { style, .. } = &mut app.state.template_mut().layers[2].kind {
        style.family = Typeface::Imported(1);
    }
    let file = dir.join("Studio.cwstudio");
    app.save_to(&file)?;
    let ctx = Context::default();
    setup(&ctx);
    let mut check = Studio::new();
    check.open_from(&ctx, &file)?;
    if check.state.game != app.state.game {
        return Err("Project did not round trip".into());
    }
    excel::smoke(&check, &dir.join("Studio.xlsx"))?;
    let progress = Progress::default();
    let d = check.state.deck();
    write_pdf(&dir.join("Studio.pdf"), d, &[], 150, &progress)?;
    let folder = write_pngs(dir, "Studio", std::slice::from_ref(d), &[], 150, &progress)?;
    let mut count = 0;
    for path in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let img =
            image::open(path.map_err(|e| e.to_string())?.path()).map_err(|e| e.to_string())?;
        if img.width() != 375 || img.height() != 525 {
            return Err("Wrong PNG dimensions".into());
        }
        count += 1;
    }
    if count != 2 * d.cards.len() {
        return Err("Missing PNG files".into());
    }
    fs::write(
        dir.join("passed.txt"),
        "Embedded font, project, workbook, PDF, PNG",
    )
    .map_err(|e| e.to_string())
}
