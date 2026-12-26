use super::*;
use crate::{imposition::LayoutPlan, raster::Renderer};
use flate2::{Compression, write::ZlibEncoder};
use std::{
    fs,
    io::{self, BufWriter, Seek, Write},
    path::Path,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
};

#[derive(Default)]
pub struct Progress {
    done: AtomicUsize,
    cancel: AtomicBool,
}
impl Progress {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    fn check(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Relaxed) {
            Err("Export cancelled".into())
        } else {
            Ok(())
        }
    }
    fn tick(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }
}
pub struct Job {
    task: thread::JoinHandle<Result<PathBuf, String>>,
    progress: Arc<Progress>,
    total: usize,
}
impl Job {
    pub fn show(&self, ctx: &Context) {
        Modal::new(Id::unique("export progress")).show(ctx, |ui| {
            ui.set_width(320.);
            ui.heading("Exporting cards");
            let done = self.progress.done.load(Ordering::Relaxed);
            ui.add(
                ProgressBar::new(done as f32 / self.total.max(1) as f32)
                    .text(format!("{done} / {}", self.total)),
            );
            if ui.button("Cancel").clicked() {
                self.progress.stop();
            }
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}
impl Studio {
    pub fn start_export(&mut self, pdf: bool, all: bool) {
        if self.job.is_some() {
            return;
        }
        let d = self.state.deck();
        let path = if pdf && !all {
            rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name(format!("{}.pdf", safe(&d.name)))
                .save_file()
        } else {
            rfd::FileDialog::new()
                .set_title(if pdf {
                    "Choose a folder for the PDF collection"
                } else {
                    "Choose parent folder for a new PNG collection"
                })
                .pick_folder()
        };
        let Some(path) = path else { return };
        let assets = self.state.assets.clone();
        let decks = if pdf && all {
            self.state
                .game
                .decks
                .iter()
                .filter(|d| self.output.batch.contains(&d.id))
                .cloned()
                .collect()
        } else if all {
            self.state.game.decks.clone()
        } else {
            vec![d.clone()]
        };
        let name = if all {
            self.state.game.name.clone()
        } else {
            d.name.clone()
        };
        let dpi = self.output.dpi;
        let total = decks.iter().map(|d| d.cards.len() * 2).sum();
        let progress = Arc::new(Progress::default());
        let p = progress.clone();
        let task = thread::spawn(move || {
            if pdf && all {
                write_batch(&path, &name, &decks, &assets, dpi, &p)
            } else if pdf {
                write_pdf(&path, &decks[0], &assets, dpi, &p)?;
                Ok(path)
            } else {
                write_pngs(&path, &name, &decks, &assets, dpi, &p)
            }
        });
        self.job = Some(Job {
            task,
            progress,
            total,
        });
    }
    pub fn export_progress(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            if job.task.is_finished() {
                let result = self
                    .job
                    .take()
                    .unwrap()
                    .task
                    .join()
                    .unwrap_or_else(|_| Err("Export worker stopped unexpectedly".into()));
                self.status = match result {
                    Ok(path) => format!("Exported {}", path.display()),
                    Err(e) => e,
                };
            } else {
                job.show(ctx);
            }
        }
    }
}
fn safe(name: &str) -> String {
    let text: String = name
        .chars()
        .take(48)
        .map(|c| {
            if c.is_alphanumeric() || "-_ ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let text = text.trim();
    if text.is_empty() {
        "Cards".into()
    } else {
        text.into()
    }
}
pub fn write_pngs(
    parent: &Path,
    name: &str,
    decks: &[Deck],
    assets: &[Arc<files::Asset>],
    dpi: u32,
    progress: &Progress,
) -> Result<PathBuf, String> {
    if decks.iter().all(|d| d.cards.is_empty()) {
        return Err("No cards to export".into());
    }
    let folder = (1..)
        .map(|i| parent.join(format!("{} - PNG {i}", safe(name))))
        .find(|p| !p.exists())
        .unwrap();
    fs::create_dir(&folder).map_err(|e| format!("Cannot create collection: {e}"))?;
    let mut written = vec![];
    let result = (|| {
        for d in decks.iter().filter(|d| !d.cards.is_empty()) {
            let mut renderer = Renderer::new(d, assets)?;
            for (i, c) in d.cards.iter().enumerate() {
                for back in [false, true] {
                    progress.check()?;
                    let image = renderer.render(d, i, back, dpi)?;
                    let path = folder.join(format!(
                        "{}-{}-{:04}-{}-{}.png",
                        d.id,
                        safe(&d.name),
                        i + 1,
                        safe(&c.id),
                        if back { "back" } else { "front" }
                    ));
                    let file = fs::File::create_new(&path)
                        .map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
                    written.push(path);
                    let mut out = BufWriter::new(file);
                    let mut enc = png::Encoder::new(&mut out, image.width(), image.height());
                    enc.set_color(png::ColorType::Rgb);
                    enc.set_depth(png::BitDepth::Eight);
                    let ppm = (dpi as f32 / 0.0254).round() as u32;
                    enc.set_pixel_dims(Some(png::PixelDimensions {
                        xppu: ppm,
                        yppu: ppm,
                        unit: png::Unit::Meter,
                    }));
                    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
                    writer
                        .write_image_data(image.as_raw())
                        .map_err(|e| e.to_string())?;
                    writer.finish().map_err(|e| e.to_string())?;
                    out.flush().map_err(|e| e.to_string())?;
                    progress.tick();
                }
            }
        }
        progress.check()
    })();
    if let Err(e) = result {
        for path in written {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(&folder);
        return Err(e);
    }
    Ok(folder)
}

// PDF objects stream to a staged file. Every unique face is compressed once,
// then referenced from all of its print slots.
struct Pdf {
    out: BufWriter<fs::File>,
    offsets: Vec<u64>,
}
impl Pdf {
    fn object(&mut self, dict: &str, data: Option<&[u8]>) -> io::Result<()> {
        self.offsets.push(self.out.stream_position()?);
        writeln!(self.out, "{} 0 obj\n<<{dict}", self.offsets.len())?;
        if let Some(bytes) = data {
            writeln!(self.out, "/Length {} >>\nstream", bytes.len())?;
            self.out.write_all(bytes)?;
            writeln!(self.out, "\nendstream")?;
        } else {
            writeln!(self.out, ">>")?
        }
        writeln!(self.out, "endobj")
    }
    fn image(&mut self, image: &image::RgbImage) -> io::Result<()> {
        let mut zip = ZlibEncoder::new(Vec::new(), Compression::fast());
        zip.write_all(image.as_raw())?;
        self.object(&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode",image.width(),image.height()),Some(&zip.finish()?))
    }
    fn finish(mut self) -> io::Result<()> {
        let start = self.out.stream_position()?;
        let size = self.offsets.len() + 1;
        writeln!(self.out, "xref\n0 {size}\n0000000000 65535 f ")?;
        for offset in self.offsets {
            if offset > 9_999_999_999 {
                return Err(io::Error::other("PDF exceeds 10 GB. Reduce resolution."));
            }
            writeln!(self.out, "{offset:010} 00000 n ")?;
        }
        writeln!(
            self.out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
        )?;
        self.out.flush()?;
        self.out.get_ref().sync_all()
    }
    fn page(&mut self, layout: &LayoutPlan, page: u64, guides: bool) -> io::Result<()> {
        let pt = 72. / 25.4;
        let [pw, ph] = layout.paper.map(|x| x * pt);
        let back = page % 2 == 1;
        let mut objects = std::collections::BTreeSet::new();
        let mut body = String::new();
        for (index, r) in layout.slots(page / 2, back) {
            let r = r.expand(layout.bleed);
            let id = 3 + index * 2 + usize::from(back);
            objects.insert(id);
            body += &format!(
                "q {:.5} 0 0 {:.5} {:.5} {:.5} cm /I{id} Do Q\n",
                r.width() * pt,
                r.height() * pt,
                r.left() * pt,
                ph - r.bottom() * pt
            );
        }
        if guides {
            body += "0.35 G 0.35 w\n";
            for [a, b] in layout.guides(back) {
                body += &format!(
                    "{:.4} {:.4} m {:.4} {:.4} l S\n",
                    a.x * pt,
                    ph - a.y * pt,
                    b.x * pt,
                    ph - b.y * pt
                );
            }
        }
        let refs: String = objects
            .into_iter()
            .map(|id| format!("/I{id} {id} 0 R "))
            .collect();
        let content_id = self.offsets.len() + 2;
        self.object(&format!("/Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.5} {ph:.5}] /Resources << /XObject << {refs} >> >> /Contents {content_id} 0 R"),None)?;
        self.object("", Some(body.as_bytes()))
    }
}
pub fn write_pdf(
    path: &Path,
    d: &Deck,
    assets: &[Arc<files::Asset>],
    dpi: u32,
    progress: &Progress,
) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        return Err("Choose a .pdf filename".into());
    }
    let layout = LayoutPlan::new(d)?;
    let pages = layout.sheets() * 2;
    if pages > 100_000 {
        return Err("More than 100,000 pages. Check card counts before exporting.".into());
    }
    let temp = path.with_extension(format!("pdf.{}.saving", std::process::id()));
    let file = fs::File::create_new(&temp).map_err(|e| format!("Cannot create PDF: {e}"))?;
    let result = (|| -> io::Result<()> {
        let mut pdf = Pdf {
            out: BufWriter::new(file),
            offsets: vec![],
        };
        pdf.out.write_all(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")?;
        pdf.object("/Type /Catalog /Pages 2 0 R", None)?;
        let first = 3 + d.cards.len() * 2;
        let kids: String = (0..pages as usize)
            .map(|i| format!("{} 0 R ", first + i * 2))
            .collect();
        pdf.object(&format!("/Type /Pages /Count {pages} /Kids [{kids}]"), None)?;
        let mut renderer = Renderer::new(d, assets).map_err(io::Error::other)?;
        for i in 0..d.cards.len() {
            for back in [false, true] {
                progress.check().map_err(io::Error::other)?;
                let img = renderer.render(d, i, back, dpi).map_err(io::Error::other)?;
                let pad = (layout.bleed * dpi as f32 / 25.4).round() as u32;
                if pad == 0 {
                    pdf.image(&img)?;
                } else {
                    let (w, h) = img.dimensions();
                    let padded = image::RgbImage::from_fn(w + 2 * pad, h + 2 * pad, |x, y| {
                        *img.get_pixel(
                            x.saturating_sub(pad).min(w - 1),
                            y.saturating_sub(pad).min(h - 1),
                        )
                    });
                    pdf.image(&padded)?;
                }
                progress.tick();
            }
        }
        for page in 0..pages {
            progress.check().map_err(io::Error::other)?;
            pdf.page(&layout, page, d.cut_guides)?;
        }
        pdf.finish()?;
        progress.check().map_err(io::Error::other)?;
        fs::rename(&temp, path)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(temp);
        return Err(format!("PDF · {e}"));
    }
    Ok(())
}

fn write_batch(
    parent: &Path,
    name: &str,
    decks: &[Deck],
    assets: &[Arc<files::Asset>],
    dpi: u32,
    progress: &Progress,
) -> Result<PathBuf, String> {
    if decks.is_empty() {
        return Err("Select decks to export".into());
    }
    for d in decks {
        LayoutPlan::new(d).map_err(|e| format!("{} · {e}", d.name))?;
    }
    let folder = (1..)
        .map(|n| parent.join(format!("{} - PDFs {n}", safe(name))))
        .find(|p| !p.exists())
        .unwrap();
    fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let mut made = Vec::new();
    for d in decks {
        let path = folder.join(format!("{}-{}.pdf", d.id, safe(&d.name)));
        if let Err(e) = write_pdf(&path, d, assets, dpi, progress) {
            for p in made {
                let _ = fs::remove_file(p);
            }
            let _ = fs::remove_dir(&folder);
            return Err(format!("{} · {e}", d.name));
        }
        made.push(path);
    }
    Ok(folder)
}

pub fn calibration(path: &Path, paper: Paper, offset: [f32; 2]) -> io::Result<()> {
    let [w, h] = if paper == Paper::Letter {
        [215.9, 279.4]
    } else {
        [210., 297.]
    };
    let pt = 72.0 / 25.4;
    let mut pdf = Pdf {
        out: BufWriter::new(fs::File::create_new(path)?),
        offsets: vec![],
    };
    writeln!(pdf.out, "%PDF-1.4")?;
    pdf.object("/Type /Catalog /Pages 2 0 R", None)?;
    pdf.object("/Type /Pages /Count 2 /Kids [3 0 R 5 0 R]", None)?;
    for back in [false, true] {
        let side = if back { "BACK" } else { "FRONT" };
        let [dx, dy] = if back { offset } else { [0., 0.] };
        let mut body = format!(
            "q {pt:.8} 0 0 {pt:.8} {:.5} {:.5} cm 0.2 w 0 G ",
            dx * pt,
            -dy * pt
        );
        for x in [25., w - 25., w / 2.] {
            for y in [25., h - 25., h / 2.] {
                if (x == w / 2.) != (y == h / 2.) {
                    continue;
                }
                body += &format!(
                    "{} {y} m {} {y} l S {x} {} m {x} {} l S ",
                    x - 7.,
                    x + 7.,
                    y - 7.,
                    y + 7.
                );
                if back {
                    body += &format!("{} {} 6 6 re S ", x - 3., y - 3.);
                }
            }
        }
        let x = w / 2. - 50.;
        for i in 0..=100 {
            let px = x + i as f32;
            let end = if i % 10 == 0 { 96 } else { 93 };
            body += &format!("{px} 90 m {px} {end} l S ");
        }
        body += &format!("{x} 90 m {} 90 l S Q ", x + 100.);
        for (y, size, text) in [
            (h - 60., 18, format!("CARD WIZARD    /    {side}")),
            (
                h - 70.,
                11,
                format!(
                    "Back correction in mm    X {:+.2}    Y {:+.2}",
                    offset[0], offset[1]
                ),
            ),
            (80., 11, "100 mm from first tick to last".into()),
            (
                61.,
                10,
                "Print portrait at actual size, duplex, long-edge flip.".into(),
            ),
            (
                55.,
                10,
                "Hold against a light. The front and back crosses should coincide.".into(),
            ),
            (
                49.,
                10,
                "Viewed from the back, shift the squares toward the front crosses.".into(),
            ),
            (
                43.,
                10,
                "On the back, positive X moves right. Positive Y moves down.".into(),
            ),
            (
                37.,
                10,
                "Viewed from the front, correct back marks to the right with +X, low marks with -Y.".into(),
            ),
        ] {
            body += &format!("BT /F {size} Tf {} {} Td ({text}) Tj ET ", 35. * pt, y * pt);
        }
        pdf.object(&format!("/Type /Page /Parent 2 0 R /MediaBox [0 0 {:.5} {:.5}] /Resources << /Font << /F 7 0 R >> >> /Contents {} 0 R",w*pt,h*pt,if back{6}else{4}),None)?;
        pdf.object("", Some(body.as_bytes()))?;
    }
    pdf.object("/Type /Font /Subtype /Type1 /BaseFont /Helvetica", None)?;
    pdf.finish()
}

#[test]
fn batch_separates_papers_offsets_and_calibration() {
    let dir = std::env::temp_dir().join(format!("batch-{}", getrandom::u64().unwrap()));
    fs::create_dir(&dir).unwrap();
    let mut game = Game::demo();
    let decks = &mut game.decks[..2];
    for (index, d) in decks.iter_mut().enumerate() {
        d.cards.truncate(1);
        d.paper = if index == 0 { Paper::Letter } else { Paper::A4 };
        d.print.custom = Some([7., 3.]);
        d.print.bleed = 2.;
        d.print.offset = [1., -0.5];
        d.print.safe = 3.;
        let plan = LayoutPlan::new(d).unwrap();
        assert_eq!(plan.gap, 7.);
        let f = plan.slots(0, false).next().unwrap().1;
        let b = plan.slots(0, true).next().unwrap().1;
        assert!((plan.paper[0] - f.left() - b.right() + 1.).abs() < 0.001);
        assert!((b.top() - f.top() + 0.5).abs() < 0.001);
        assert!(f.left() >= 8.99);
        let mut issues = vec![];
        d.templates[0].layers[1].bounds[0] = 0.;
        review::production_issues(d, |_| Some([30, 30]), &mut issues);
        assert!(issues.iter().any(|issue| issue.3 == "Image below 300 dpi"));
        assert!(
            issues
                .iter()
                .any(|issue| issue.3 == "Text outside safe area")
        );
    }
    let folder = write_batch(&dir, "Proof", decks, &[], 72, &Progress::default()).unwrap();
    let files: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 2);
    for path in files {
        let data = fs::read(&path).unwrap();
        let pdf = String::from_utf8_lossy(&data);
        assert!(pdf.contains("/Count 2"));
        assert!(
            pdf.contains(
                if path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("1-")
                {
                    "/MediaBox [0 0 612"
                } else {
                    "/MediaBox [0 0 595"
                }
            )
        );
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(folder).unwrap();
    let check = dir.join("check.pdf");
    calibration(&check, Paper::Letter, [0., 0.]).unwrap();
    let data = fs::read(&check).unwrap();
    let pdf = String::from_utf8_lossy(&data);
    assert!(pdf.contains("FRONT") && pdf.contains("BACK") && pdf.contains("100 mm"));
    fs::remove_file(check).unwrap();
    fs::remove_dir(dir).unwrap();
}
