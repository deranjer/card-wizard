use super::*;
use crate::{
    commands::*,
    imposition::LayoutPlan,
    production::{Progress, write_pdf, write_pngs},
    raster::Renderer,
};
use base64::prelude::*;
use serde_json::{Value, json};
use std::path::Path;

pub fn handles(name: &str) -> bool {
    matches!(
        name,
        "validate_project"
            | "check_text_overflow"
            | "get_deck_statistics"
            | "render_card"
            | "render_deck_preview"
            | "export_png"
            | "export_pdf"
            | "export_excel"
    )
}
pub fn run(s: &State, call: Call, revision: &str, root: &Path) -> Reply {
    catalog::validate(&call)?;
    let n = call.name.as_str();
    let a = &call.arguments;
    let decks = if a.get("deck_id").is_some() {
        std::slice::from_ref(deck(s, a)?)
    } else {
        &s.game.decks
    };
    let d = &decks[0];
    let mut data = match n {
        "render_card" | "render_deck_preview" => preview(d, &s.assets, n, a)?,
        "validate_project" | "check_text_overflow" | "get_deck_statistics" => report(s, decks, n)?,
        _ => {
            check_revision(a, revision)?;
            let dpi = a["dpi"].as_u64().unwrap_or(300);
            if !(36..=600).contains(&dpi) {
                return Err("DPI must be 36 through 600".into());
            }
            let dpi = dpi as u32;
            let progress = Progress::default();
            let output = match n {
                "export_excel" => {
                    let path = exchange_path(root, a, &["xlsx"], true)?;
                    let names = ART
                        .iter()
                        .enumerate()
                        .map(|(i, n)| (i, n.to_string()))
                        .chain(s.assets.iter().map(|a| (a.id, a.name.clone())))
                        .collect();
                    excel::export(&path, decks, &names)?;
                    path
                }
                "export_pdf" => {
                    let path = exchange_path(root, a, &["pdf"], true)?;
                    write_pdf(&path, d, &s.assets, dpi, &progress)?;
                    path
                }
                "export_png" => {
                    let path = exchange_path(root, a, &[], true)?;
                    write_pngs(
                        &path,
                        if a.get("deck_id").is_some() {
                            &d.name
                        } else {
                            &s.game.name
                        },
                        decks,
                        &s.assets,
                        dpi,
                        &progress,
                    )?
                }
                _ => return Err("Unknown export".into()),
            };
            json!({"path":output,"decks":decks.len()})
        }
    };
    data["revision"] = json!(revision);
    Ok(data)
}

fn preview(d: &Deck, assets: &[Arc<files::Asset>], n: &str, a: &Value) -> Reply {
    let single = n == "render_card";
    let start = if single { row(d, a)? } else { id(a, "offset") };
    let limit = if single {
        1
    } else {
        a["limit"].as_u64().unwrap_or(6) as usize
    };
    if !(1..=12).contains(&limit) || start >= d.cards.len() {
        return Err("Choose an existing row and a limit of 1 to 12".into());
    }
    let back = flag(a, "back");
    let mut alternate;
    let d = if a.get("template_id").is_some() {
        let tid = id(a, "template_id");
        if !d.faces(back).iter().any(|t| t.id == tid) {
            return Err("Unknown template".into());
        }
        alternate = d.clone();
        alternate.assign(start, back, tid);
        &alternate
    } else {
        d
    };
    let count = limit.min(d.cards.len() - start);
    let cols = count.min(3);
    let rows = count.div_ceil(cols);
    let dpi = a["dpi"].as_u64().unwrap_or(if single { 120 } else { 96 });
    if !(12..=600).contains(&dpi) {
        return Err("Preview DPI must be 12 to 600".into());
    }
    let [w, h] = d.size_mm.map(|mm| (mm * dpi as f32 / 25.4).round() as u32);
    let gap = if single { 0 } else { 8 };
    let width = (w + gap) * cols as u32 - gap;
    let height = (h + gap) * rows as u32 - gap;
    if width as u64 * height as u64 > 3_000_000 {
        return Err("Preview exceeds 3 megapixels. Lower dpi or use export_png.".into());
    }
    let mut image = image::RgbImage::from_pixel(width, height, image::Rgb([34, 36, 46]));
    let mut renderer = Renderer::new(d, assets)?;
    for i in 0..count {
        let card = renderer.render(d, start + i, back, dpi as u32)?;
        image::imageops::replace(
            &mut image,
            &card,
            ((i % cols) as u32 * (w + gap)).into(),
            ((i / cols) as u32 * (h + gap)).into(),
        );
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(
        json!({"deck_id":d.id,"back":back,"width":width,"height":height,"card_ids":d.cards[start..start+count].iter().map(|c|&c.id).collect::<Vec<_>>(),"_png":BASE64_STANDARD.encode(buf.into_inner())}),
    )
}
fn report(s: &State, decks: &[Deck], n: &str) -> Reply {
    let valid = s.game.valid(&s.assets.iter().map(|a| a.id).collect());
    if !valid {
        return Ok(json!({"valid":false,"error":"Invalid project references or geometry"}));
    }
    let mut results = vec![];
    for d in decks {
        let plan = LayoutPlan::new(d);
        let layout = match plan {
            Ok(plan) => {
                json!({"sheets":plan.sheets(),"pages":plan.sheets()*2,"columns":plan.cols,"rows":plan.rows})
            }
            Err(e) => json!({"error":e}),
        };
        let mut issues = vec![];
        if n != "get_deck_statistics" {
            let ctx = Context::default();
            setup(&ctx);
            let mut first = ctx.run_ui(Default::default(), |ui| {
                resources::sync_fonts(ui.ctx(), &d.fonts)
            });
            first.textures_delta.clear();
            let mut frame=ctx.run_ui(Default::default(),|ui|{
 let mut checks=review::issues(ui.painter(),d);
 if n=="validate_project"{
 let sizes:BTreeMap<_,_>=s.assets.iter().filter_map(|a|{let (w,h)=image::ImageReader::new(std::io::Cursor::new(&a.bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;Some((a.id,[w as usize,h as usize]))}).collect();
 review::production_issues(d,|id|sizes.get(&id).copied(),&mut checks);
 }
 issues=checks.into_iter().filter(|(_,_,_,m)|n!="check_text_overflow"||*m=="Text overflows").map(|(r,b,i,m)|json!({"card_id":d.cards[r].id,"back":b,"template_id":d.cards[r].face(b),"index":i,"message":m})).collect();
 });
            frame.textures_delta.clear();
        }
        results.push(json!({"deck_id":d.id,"name":d.name,"cards":d.cards.len(),"copies":d.cards.iter().map(|c|u64::from(c.count)).sum::<u64>(),"fronts":d.templates.len(),"backs":d.backs.len(),"layout":layout,"issues":issues}));
    }
    Ok(json!({"valid":valid,"decks":results}))
}
