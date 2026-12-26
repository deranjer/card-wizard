use super::*;
impl Template {
    pub fn expand_frame(&mut self, height: f32) {
        if !self.decorated {
            return;
        }
        let frame = self.frame;
        let cream = [250, 235, 201];
        let rect = |name: &str, inset: f32, radius: f32, color, border| {
            let inset = inset.min(((height - 12.) / 2.).max(0.));
            Layer {
                name: name.into(),
                bounds: [inset, inset, W - 2. * inset, (height - 2. * inset).max(12.)],
                color,
                kind: Kind::Shape {
                    form: if border > 0. {
                        Form::Outline
                    } else {
                        Form::Rectangle
                    },
                    radius,
                    border,
                    outline: frame,
                    points: vec![],
                },
                ..Layer::shape()
            }
        };
        let y =
            |center: f32, h: f32| (center * height / H - h / 2.).clamp(0., (height - h).max(0.));
        let ornament = |name: &str, w: f32, form| Layer {
            name: name.into(),
            bounds: [(W - w) / 2., y(332., 14.), w, height.min(14.)],
            color: frame,
            kind: Kind::Shape {
                form,
                radius: 0.,
                border: if form == Form::Divider { 1. } else { 0. },
                outline: frame,
                points: vec![],
            },
            ..Layer::shape()
        };
        let footer = Layer {
            name: "Deck and number".into(),
            bounds: [18., y(389., 22.), 264., height.min(22.)],
            color: frame,
            kind: Kind::Text {
                field: Binding::Footer,
                value: String::new(),
                bold: false,
                italic: false,
                style: Typography {
                    family: Typeface::Mono,
                    size: Some(11.),
                    ..Default::default()
                },
            },
            ..Layer::text()
        };
        self.layers.splice(
            0..0,
            [
                rect("Frame", 0., 14., frame, 0.),
                rect("Paper", 8., 9., cream, 0.),
                rect("Inner border", 13., 6., cream, 1.),
                ornament("Divider", 200., Form::Divider),
                ornament("Ornament", 14., Form::Diamond),
                footer,
            ],
        );
        self.decorated = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversion_preserves_content_and_creates_editable_layers() {
        let mut game = Game::demo();
        let d = &mut game.decks[0];
        d.resize([76., 76.]);
        let height = d.height();
        let t = &mut d.templates[0];
        let old = t.layers.clone();
        t.expand_frame(height);
        t.expand_frame(height);
        assert!(!t.decorated);
        assert!(t.layers[6..] == old);
        assert!(matches!(
            t.layers[5].kind,
            Kind::Text {
                field: Binding::Footer,
                ..
            }
        ));
        t.layers[1].color = [100, 200, 50];
        t.layers.remove(3);
        assert!(game.valid(&Default::default()));
        let copy: Game = serde_json::from_slice(&serde_json::to_vec(&game).unwrap()).unwrap();
        assert!(copy == game);
    }
}
