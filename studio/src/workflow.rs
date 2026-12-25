use super::*;
use crate::production::{Progress, write_pdf, write_pngs};
use std::fs;

fn example() -> Deck {
    let mut d = Game::demo().decks.remove(0);
    d.cut_guides = true;
    d.cards[0].count = 5;
    let mut back = Template::blank(1, "Expedition");
    let mut panel = Layer::shape();
    panel.bounds = [0., 0., W, H];
    panel.color = [30, 48, 66];
    if let Kind::Shape { form, border, .. } = &mut panel.kind {
        *form = Form::Rectangle;
        *border = 0.;
    }
    let mut title = Layer::text();
    title.color = [255, 210, 135];
    title.bounds = [15., 155., 270., 110.];
    if let Kind::Text { value, .. } = &mut title.kind {
        *value = "WAYFARERS".into();
    }
    back.layers = vec![panel, title];
    d.backs[0] = back.clone();
    d.backs[0].id = 0;
    back.name = "Special".into();
    back.layers[0].color = [131, 44, 65];
    if let Kind::Text { value, .. } = &mut back.layers[1].kind {
        *value = "FROSTLAKE".into();
    }
    d.backs.push(back);
    d.cards[5].back = 1;
    d
}
fn test_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "studio-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}
#[test]
fn export_raster_and_pdf_use_both_faces() {
    let dir = test_dir();
    let mut deck = example();
    deck.cards.truncate(1);
    let mut other = deck.clone();
    other.id = 2;
    let folder = write_pngs(
        &dir,
        "Test",
        &[deck.clone(), other],
        &[],
        72,
        &Progress::default(),
    )
    .unwrap();
    let files = fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(files.len(), 4);
    for file in files {
        let pixels = image::open(&file).unwrap().to_rgb8();
        assert_eq!(pixels.dimensions(), (180, 252));
        if file.ends_with("back.png") || file.to_string_lossy().ends_with("-back.png") {
            assert_eq!(pixels.get_pixel(30, 30).0, [30, 48, 66]);
        }
        assert!(
            pixels
                .pixels()
                .any(|v| v[0] > 185 && v[1] > 100 && v[2] < 195)
        );
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(folder).unwrap();
    let pdf = dir.join("test.pdf");
    write_pdf(&pdf, &deck, &[], 72, &Progress::default()).unwrap();
    let before = fs::read(&pdf).unwrap();
    assert!(before.starts_with(b"%PDF-1.4"));
    let cancel = Progress::default();
    cancel.stop();
    assert!(write_pdf(&pdf, &deck, &[], 72, &cancel).is_err());
    assert_eq!(fs::read(&pdf).unwrap(), before);
    assert!(write_pngs(&dir, "Cancel", &[deck], &[], 72, &cancel).is_err());
    fs::remove_file(pdf).unwrap();
    fs::remove_dir(dir).unwrap();
}
#[test]
#[ignore = "Writes release verification artifacts to a new directory"]
fn produce_proofs() {
    let dir = PathBuf::from(std::env::var_os("STUDIO_PROOFS").unwrap());
    fs::create_dir(&dir).unwrap();
    let mut d = example();
    for (paper, file) in [
        (Paper::Letter, "Calibration-Letter.pdf"),
        (Paper::A4, "Calibration-A4.pdf"),
    ] {
        production::calibration(&dir.join(file), paper, [0.; 2]).unwrap();
    }
    let pdf = dir.join("Wayfarers-Letter.pdf");
    let t = std::time::Instant::now();
    write_pdf(&pdf, &d, &[], 300, &Progress::default()).unwrap();
    println!("12 unique faces at 300 dpi in {:?}", t.elapsed());
    d.paper = Paper::A4;
    write_pdf(
        &dir.join("Wayfarers-A4.pdf"),
        &d,
        &[],
        300,
        &Progress::default(),
    )
    .unwrap();
    let mut app = Studio::new();
    app.state.game.decks[0] = d;
    write_pngs(
        &dir,
        "Wayfarers",
        &app.state.game.decks,
        &[],
        300,
        &Progress::default(),
    )
    .unwrap();
    app.save_to(&dir.join("Wayfarers.cwstudio")).unwrap();
    excel::smoke(&app, &dir.join("Wayfarers.xlsx")).unwrap();
}

#[test]
fn artwork_ink_survives_resize_clips_and_erases() {
    let mut app = Studio::new();
    let d = &mut app.state.game.decks[0];
    d.templates[0].decorated = false;
    d.templates[0].layers.truncate(1);
    d.templates[0].layers[0].bounds = [25., 50., 200., 200.];
    if let Kind::Image { style, .. } = &mut d.templates[0].layers[0].kind {
        style.arch = true;
    }
    app.state.selected = 0;
    app.on_image = true;
    app.pen = [0, 255, 0];
    app.width = 10.;
    app.mark([40., 150.], true);
    app.mark([210., 150.], false);
    let mut renderer = raster::Renderer::new(app.state.deck(), &[]).unwrap();
    let img = renderer.render(app.state.deck(), 0, false, 120).unwrap();
    assert_eq!(img.get_pixel(30, 55).0, [255; 3]);
    assert_eq!(img.get_pixel(125, 150).0, [0, 255, 0]);
    let other = renderer.render(app.state.deck(), 1, false, 120).unwrap();
    assert_ne!(other.get_pixel(125, 150).0, [0, 255, 0]);
    app.state.template_mut().layers[0].bounds = [80., 100., 110., 150.];
    let img = renderer.render(app.state.deck(), 0, false, 120).unwrap();
    assert_eq!(img.get_pixel(135, 175).0, [0, 255, 0]);
    app.erase = true;
    app.mark([135., 175.], true);
    let img = renderer.render(app.state.deck(), 0, false, 120).unwrap();
    assert_ne!(img.get_pixel(135, 175).0, [0, 255, 0]);
}
#[test]
fn review_and_help_surfaces_render() {
    let mut app = Studio::new();
    let ctx = Context::default();
    setup(&ctx);
    app.review = true;
    for view in [
        review::View::Grid,
        review::View::Proof,
        review::View::Statistics,
        review::View::Preflight,
        review::View::Print,
    ] {
        app.output.view = view;
        app.show_help();
        for back in [false, true] {
            app.state.back = back;
            let mut frame = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1150., 780.))),
                    ..Default::default()
                },
                |ui| {
                    app.review_panel(ui);
                    app.help_dialog(ui.ctx());
                },
            );
            frame.textures_delta.clear();
        }
    }
}

#[test]
#[ignore = "Release performance and storage checks"]
fn measure_project() {
    use std::time::Instant;
    let mut app = Studio::new();
    let ctx = Context::default();
    setup(&ctx);
    let deck = &mut app.state.game.decks[0];
    let mut seed = 37u32;
    for i in 0..24 {
        let image = image::RgbImage::from_fn(512, 512, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgb([(seed >> 8) as u8, (seed >> 16) as u8, (seed >> 24) as u8])
        });
        let mut bytes = std::io::Cursor::new(vec![]);
        image
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        let id = ART.len() + i;
        let a = Arc::new(files::Asset {
            id,
            name: format!("image-{i}.jpg"),
            bytes: bytes.into_inner(),
        });
        app.state.textures.insert(id, a.texture(&ctx).unwrap());
        app.state.assets.push(a);
    }
    deck.cards = (0..2000)
        .map(|i| Card {
            id: format!("card-{i}"),
            name: format!("Card {i}"),
            art: ART.len() + i % 24,
            ..deck.cards[0].clone()
        })
        .collect();
    let start = Instant::now();
    for _ in 0..50 {
        std::hint::black_box(app.state.clone());
    }
    println!(
        "2000 cards, 24 unique 512x512 images, state clone {:?}",
        start.elapsed() / 50
    );
    let start = Instant::now();
    for _ in 0..20 {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360., 700.))),
                ..Default::default()
            },
            |ui| app.gallery(ui, true),
        );
        out.textures_delta.clear();
        std::hint::black_box(ctx.tessellate(out.shapes, out.pixels_per_point));
    }
    println!(
        "review layout and tessellation per frame {:?}",
        start.elapsed() / 20
    );
    let dir = test_dir();
    let file = dir.join("large.cwstudio");
    let start = Instant::now();
    app.save_to(&file).unwrap();
    let payload = app
        .state
        .assets
        .iter()
        .map(|a| a.bytes.len())
        .sum::<usize>();
    println!(
        "save {:?}, image bytes {payload}, file bytes {}",
        start.elapsed(),
        file.metadata().unwrap().len()
    );
    let start = Instant::now();
    app.open_from(&ctx, &file).unwrap();
    println!("reopen {:?}", start.elapsed());
    assert_eq!(app.state.deck().cards.len(), 2000);
    let mut sample = app.state.deck().clone();
    sample.cards.truncate(24);
    let pdf = dir.join("illustrations.pdf");
    let start = Instant::now();
    write_pdf(&pdf, &sample, &app.state.assets, 300, &Progress::default()).unwrap();
    println!(
        "48 sides at 300 dpi {:?}, PDF bytes {}",
        start.elapsed(),
        pdf.metadata().unwrap().len()
    );
    fs::remove_file(file).unwrap();
    fs::remove_file(pdf).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn edit_exchange_undo_reopen_and_print() {
    let dir = test_dir();
    let ctx = Context::default();
    setup(&ctx);
    let mut app = Studio::new();
    let mut png = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_pixel(50, 80, image::Rgba([10, 150, 210, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    app.add_image(&ctx, "Water.png".into(), png.into_inner())
        .unwrap();
    let d = &mut app.state.game.decks[0];
    d.import_font(
        "Nunito".into(),
        include_bytes!("../../frontend/src/assets/fonts/nunito-v16-latin-regular.woff2").to_vec(),
    )
    .unwrap();
    if let Kind::Text { style, .. } = &mut d.templates[0].layers[2].kind {
        style.family = Typeface::Imported(1);
    }
    app.state.selected = 0;
    app.on_image = true;
    app.pen = [240, 0, 0];
    app.mark([150., 120.], true);
    let mut edited = app.state.game.clone();
    edited.decks[0].cards[0].art = ART.len();
    edited.decks[0].cards[0].count = 5;
    edited.decks[1].cards[0].effect = "Exchange".into();
    excel::exchange_for_test(&mut app, &edited);
    app.history(true);
    assert_ne!(app.state.deck().cards[0].effect, "Exchange");
    app.history(false);
    assert!(app.state.game == edited);
    let path = dir.join("edited.cwstudio");
    app.save_to(&path).unwrap();
    let mut opened = Studio::new();
    opened.open_from(&ctx, &path).unwrap();
    assert!(opened.state.game == edited);
    let d = opened.state.deck();
    let mut renderer = raster::Renderer::new(d, &opened.state.assets).unwrap();
    let face = renderer.render(d, 0, false, 120).unwrap();
    assert_eq!(face.get_pixel(150, 120).0, [240, 0, 0]);
    assert_eq!(face.get_pixel(150, 150).0, [10, 150, 210]);
    let pdf = dir.join("edited.pdf");
    write_pdf(&pdf, d, &opened.state.assets, 120, &Progress::default()).unwrap();
    assert_eq!(imposition::LayoutPlan::new(d).unwrap().copies(), 10);
    fs::remove_file(pdf).unwrap();
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
