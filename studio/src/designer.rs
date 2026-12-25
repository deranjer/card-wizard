use super::*;

const FONTS: [(Typeface, [&str; 4]); 3] = [
    (Typeface::Arial, ["arial", "arialbd", "ariali", "arialbi"]),
    (
        Typeface::Georgia,
        ["georgia", "georgiab", "georgiai", "georgiaz"],
    ),
    (Typeface::Courier, ["cour", "courbd", "couri", "courbi"]),
];
pub fn family(face: Typeface, variant: usize) -> FontFamily {
    match face {
        Typeface::Sans => FontFamily::Proportional,
        Typeface::Mono => FontFamily::Monospace,
        _ => FontFamily::Name(format!("Card {face:?} {variant}").into()),
    }
}
pub fn install_fonts(fonts: &mut FontDefinitions) {
    let Some(root) = std::env::var_os("WINDIR") else {
        return;
    };
    let dir = PathBuf::from(root).join("Fonts");
    for (face, files) in FONTS {
        for (variant, file) in files.into_iter().enumerate() {
            if let Ok(bytes) = std::fs::read(dir.join(format!("{file}.ttf"))) {
                let mut names = fonts.families[&FontFamily::Proportional].clone();
                fonts
                    .font_data
                    .insert(file.into(), FontData::from_owned(bytes).into());
                names.insert(0, file.into());
                fonts.families.insert(family(face, variant), names);
            }
        }
    }
}
pub fn available(ctx: &Context, face: Typeface, variant: usize) -> bool {
    ctx.fonts(|f| {
        f.definitions()
            .families
            .contains_key(&family(face, variant))
    })
}
fn positions(ui: &mut Ui, horizontal: &mut Placement, vertical: &mut Placement) {
    for (value, labels) in [
        (horizontal, ["Left", "Center", "Right"]),
        (vertical, ["Top", "Middle", "Bottom"]),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (pos, label) in Placement::ALL.into_iter().zip(labels) {
                ui.selectable_value(value, pos, label);
            }
        });
    }
}
pub fn typography(
    ui: &mut Ui,
    style: &mut Typography,
    height: f32,
    bold: &mut bool,
    italic: &mut bool,
    color: &mut [u8; 3],
    custom: &[Arc<DeckFont>],
) {
    ComboBox::from_id_salt("font")
        .selected_text(
            custom
                .iter()
                .find(|f| style.family == Typeface::Imported(f.id))
                .map_or_else(|| format!("{:?}", style.family), |f| f.name.clone()),
        )
        .truncate()
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for f in custom {
                ui.selectable_value(&mut style.family, Typeface::Imported(f.id), &f.name);
            }
            for face in [
                Typeface::Sans,
                Typeface::Mono,
                Typeface::Arial,
                Typeface::Georgia,
                Typeface::Courier,
            ] {
                if available(ui.ctx(), face, 0) {
                    ui.selectable_value(&mut style.family, face, format!("{face:?}"));
                }
            }
        });
    if !available(ui.ctx(), style.family, 0) {
        ui.small("Font unavailable. Showing Sans.");
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Size");
        let mut auto = style.size.is_none();
        let mut size = style.size.unwrap_or(height * 0.72);
        if ui
            .add(
                DragValue::new(&mut size)
                    .speed(0.25)
                    .range(1.0..=200.)
                    .max_decimals(1),
            )
            .on_hover_text("Design units on a 300-unit wide card")
            .changed()
        {
            style.size = Some(size);
            auto = false;
        }
        if ui
            .checkbox(&mut auto, "Auto")
            .on_hover_text("Follow the height of the text box")
            .changed()
        {
            style.size = (!auto).then_some(size.clamp(1., 200.));
        }
        ui.color_edit_button_srgb(color);
    });
    ui.horizontal_wrapped(|ui| {
        ui.toggle_value(bold, RichText::new("Bold").strong());
        ui.toggle_value(italic, RichText::new("Italic").italics());
        ui.toggle_value(&mut style.underline, RichText::new("Underline").underline());
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut style.wrap, "Wrap");
        ui.checkbox(&mut style.shrink, "Shrink to fit")
            .on_hover_text("Reduce size when text overflows. Otherwise clip at the box edges.");
    });
    ui.label("Text alignment");
    positions(ui, &mut style.horizontal, &mut style.vertical);
}
pub fn image_style(ui: &mut Ui, style: &mut ImageStyle) {
    ui.horizontal_wrapped(|ui| {
        for (fit, hint) in [
            (Fit::Cover, "Fill the box and crop excess"),
            (Fit::Contain, "Show the whole image"),
            (Fit::Stretch, "Match the box proportions"),
        ] {
            ui.selectable_value(&mut style.fit, fit, format!("{fit:?}"))
                .on_hover_text(hint);
        }
    });
    if style.fit != Fit::Stretch {
        ui.label(if style.fit == Fit::Cover {
            "Crop anchor"
        } else {
            "Image position"
        });
        let mut precise = style.crop.is_some();
        if ui.checkbox(&mut precise, "Fine position").changed() {
            style.crop = precise.then(|| [style.horizontal.offset(1.), style.vertical.offset(1.)]);
        }
        if let Some(crop) = &mut style.crop {
            for (v, label) in crop.iter_mut().zip(["Horizontal", "Vertical"]) {
                ui.label(label);
                ui.add(Slider::new(v, 0.0..=1.).fixed_decimals(3));
            }
        } else {
            positions(ui, &mut style.horizontal, &mut style.vertical);
        }
    }
}
pub fn align_controls(ui: &mut Ui, layer: &mut Layer, height: f32) {
    let mut row = |ui: &mut Ui, vertical: bool, labels: [&str; 3]| {
        for (pos, label) in Placement::ALL.into_iter().zip(labels) {
            if Icon::AlignLayer(vertical, pos)
                .compact(ui, true, label)
                .clicked()
            {
                layer.align(vertical, pos, height);
            }
        }
    };

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        ui.spacing_mut().button_padding.x = 3.;
        let wide = ui.available_width() >= 180.;
        ui.horizontal(|ui| {
            row(
                ui,
                false,
                ["Align left", "Center horizontally", "Align right"],
            );
            if wide {
                ui.separator();
                row(ui, true, ["Align top", "Center vertically", "Align bottom"]);
            }
        });
        if !wide {
            ui.horizontal(|ui| row(ui, true, ["Align top", "Center vertically", "Align bottom"]));
        }
    });
}

pub fn image_rect(bounds: Rect, aspect: f32, style: ImageStyle) -> Rect {
    if style.fit == Fit::Stretch {
        return bounds;
    }
    let wide = aspect > bounds.aspect_ratio();
    let size = if wide == (style.fit == Fit::Cover) {
        vec2(bounds.height() * aspect, bounds.height())
    } else {
        vec2(bounds.width(), bounds.width() / aspect)
    };
    let free = bounds.size() - size;
    if let Some([x, y]) = style.crop {
        return Rect::from_min_size(bounds.min + free * vec2(x, y), size);
    }
    Rect::from_min_size(
        bounds.min
            + vec2(
                style.horizontal.offset(free.x),
                style.vertical.offset(free.y),
            ),
        size,
    )
}

// Lay out at a fixed resolution so thumbnails and the canvas break lines identically.
const RES: f32 = 2.;
pub fn text(
    p: &Painter,
    rect: Rect,
    scale: f32,
    content: &str,
    color: Color32,
    style: Typography,
    weight: (bool, bool),
) {
    let bold = weight.0;
    let (galley, bounds, native) = measure(p, rect.size() / scale, content, color, style, weight);
    let space = bounds - galley.size();
    let offset = vec2(
        style.horizontal.offset(space.x),
        style.vertical.offset(space.y),
    ) - galley.rect.min.to_vec2();
    let mut shape = epaint::TextShape::new(offset.to_pos2(), galley, color);
    shape.transform(emath::TSTransform::new(rect.min.to_vec2(), scale / RES));
    let p = p.with_clip_rect(p.clip_rect().intersect(rect));
    if bold && !native {
        let mut extra = shape.clone();
        extra.pos.x += scale * 0.85;
        p.add(extra);
    }
    p.add(shape);
}
pub fn measure(
    p: &Painter,
    size: Vec2,
    content: &str,
    color: Color32,
    style: Typography,
    weight: (bool, bool),
) -> (Arc<Galley>, Vec2, bool) {
    let (bold, italic) = weight;
    let variant = usize::from(bold) + 2 * usize::from(italic);
    let native = !matches!(style.family, Typeface::Sans | Typeface::Mono)
        && available(p.ctx(), style.family, variant);
    let font = if native {
        family(style.family, variant)
    } else if available(p.ctx(), style.family, 0) {
        family(style.family, 0)
    } else {
        FontFamily::Proportional
    };
    let bounds = (size * RES * 100.).round() / 100.;
    let max = style
        .size
        .map_or(bounds.y * 0.72, |size| size * RES)
        .clamp(1., 400.);
    let layout = |size: f32| {
        let mut fmt = TextFormat::simple(FontId::new(size, font.clone()), color);
        fmt.italics = italic && !native;
        if style.underline {
            fmt.underline = Stroke::new((size / 18.).max(1.), color);
        }
        let mut job = eframe::egui::text::LayoutJob::single_section(content.to_owned(), fmt);
        job.halign = match style.horizontal {
            Placement::Start => Align::Min,
            Placement::Center => Align::Center,
            Placement::End => Align::Max,
        };
        job.halign_min_is_start = false;
        if style.wrap {
            job.wrap.max_width = bounds.x;
        }
        p.layout_job(job)
    };
    let galley = fit_text(layout, max, bounds, style.shrink);
    (galley, bounds, native)
}
fn fit_text(
    layout: impl Fn(f32) -> Arc<Galley>,
    max: f32,
    bounds: Vec2,
    shrink: bool,
) -> Arc<Galley> {
    let fits = |g: &Galley| g.size().x <= bounds.x && g.size().y <= bounds.y;
    let initial = layout(max);
    if !shrink || fits(&initial) {
        return initial;
    }
    let (mut low, mut high) = (1., max);
    let mut best = layout(low);
    for _ in 0..9 {
        let mid = (low + high) / 2.;
        let trial = layout(mid);
        if fits(&trial) {
            best = trial;
            low = mid;
        } else {
            high = mid;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alignment_preserves_size_and_uses_actual_card_height() {
        for mut layer in [Layer::text(), Layer::image(None), Layer::shape()] {
            layer.bounds = [20., 40., 80., 65.];
            for ((place, x), y) in Placement::ALL
                .into_iter()
                .zip([0., 110., 220.])
                .zip([0., 55., 110.])
            {
                layer.align(false, place, 175.);
                assert_eq!(layer.bounds[0], x);
                layer.align(true, place, 175.);
                assert_eq!(layer.bounds, [x, y, 80., 65.]);
            }
        }
    }
    #[test]
    fn image_fit_and_anchors() {
        let frame = Rect::from_min_size(pos2(10., 20.), Vec2::splat(100.));
        let mut style = ImageStyle::default();
        assert_eq!(
            image_rect(frame, 2., style),
            Rect::from_min_size(pos2(-40., 20.), vec2(200., 100.))
        );
        style.horizontal = Placement::End;
        assert_eq!(image_rect(frame, 2., style).right(), frame.right());
        style.vertical = Placement::Start;
        assert_eq!(image_rect(frame, 0.5, style).top(), frame.top());
        style.fit = Fit::Contain;
        assert_eq!(
            image_rect(frame, 0.5, style),
            Rect::from_min_size(pos2(60., 20.), vec2(50., 100.))
        );
        assert_eq!(
            image_rect(frame, 2., style),
            Rect::from_min_size(pos2(10., 20.), vec2(100., 50.))
        );
        style.fit = Fit::Stretch;
        assert_eq!(image_rect(frame, 2., style), frame);
    }
    #[test]
    fn text_layout_scales_and_respects_alignment() {
        let ctx = Context::default();
        setup(&ctx);
        let mut result = ctx.run_ui(RawInput::default(), |ui| {
            for scale in [1., 0.375] {
                let rect = Rect::from_min_size(pos2(30., 40.), vec2(125., 80.) * scale);
                let style = Typography {
                    family: Typeface::Georgia,
                    size: Some(30.),
                    wrap: true,
                    underline: true,
                    horizontal: Placement::End,
                    vertical: Placement::End,
                    ..Default::default()
                };
                text(
                    ui.painter(),
                    rect,
                    scale,
                    "A long line of rules for wrapping.\nNext line",
                    Color32::BLACK,
                    style,
                    (false, true),
                );
            }
        });
        result.textures_delta.clear();
        let shapes: Vec<_> = result
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        assert_eq!(shapes.len(), 2);
        assert!(shapes[0].galley.rows.len() > 2);
        assert_eq!(shapes[0].galley.rows.len(), shapes[1].galley.rows.len());
        for (t, scale) in shapes.into_iter().zip([1., 0.375]) {
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            assert!(rect.left() >= 29.99 && rect.top() >= 39.99);
            assert!((rect.right() - 30. - 125. * scale).abs() < 0.01);
            assert!((rect.bottom() - 40. - 80. * scale).abs() < 0.01);
        }
    }
    #[test]
    fn old_text_styles_default_to_automatic_sizing() {
        let layer: Kind = serde_json::from_str(
            r#"{"Text":{"value":"Old","field":"Custom","bold":false,"italic":true}}"#,
        )
        .unwrap();
        let Kind::Text { style, .. } = layer else {
            panic!()
        };
        assert!(style.size.is_none() && style.shrink && !style.wrap);
    }
}
