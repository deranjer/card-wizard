use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const W: f32 = 300.;
pub const H: f32 = 420.;
pub const ART: [&str; 6] = [
    "Sunpass",
    "Jade Falls",
    "Night Spire",
    "Saltwind",
    "Red Hollow",
    "Frostlake",
];
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    pub decks: Vec<Deck>,
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintSettings {
    pub custom: Option<[f32; 2]>,
    pub bleed: f32,
    pub safe: f32,
    pub offset: [f32; 2],
}
impl PrintSettings {
    pub fn valid(self) -> bool {
        self.custom
            .is_none_or(|[m, g]| (0.0..=70.).contains(&m) && (0.0..=40.).contains(&g))
            && (0.0..=10.).contains(&self.bleed)
            && (0.0..=20.).contains(&self.safe)
            && self.offset.iter().all(|v| (-15.0..=15.).contains(v))
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Deck {
    #[serde(default)]
    pub print: PrintSettings,
    #[serde(default)]
    pub guides: [Vec<f32>; 2],
    pub id: usize,
    pub size_mm: [f32; 2],
    pub paper: Paper,
    pub cut_guides: bool,
    pub fields: Vec<Field>,
    #[serde(default)]
    pub fonts: Vec<std::sync::Arc<DeckFont>>,
    #[serde(default)]
    pub widths: BTreeMap<String, u16>,
    pub default_front: usize,
    pub default_back: usize,
    pub backs: Vec<Template>,
    pub name: String,
    pub cards: Vec<Card>,
    pub templates: Vec<Template>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Card {
    #[serde(deserialize_with = "card_id")]
    pub id: String,
    pub count: u32,
    pub back: usize,
    pub back_ink: Vec<Line>,
    pub data: BTreeMap<usize, Cell>,
    pub name: String,
    pub effect: String,
    pub art: usize,
    pub template: usize,
    pub ink: Vec<Line>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<f32>,
    pub color: [u8; 3],
    pub width: f32,
    pub points: Vec<[f32; 2]>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub id: usize,
    pub decorated: bool,
    pub name: String,
    pub frame: [u8; 3],
    pub layers: Vec<Layer>,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Binding {
    Custom,
    Name,
    Effect,
    Footer,
    Field(usize),
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Form {
    Rectangle,
    Ellipse,
    Triangle,
    Diamond,
    Star,
    Hexagon,
    Polygon,
    Divider,
    Outline,
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
pub enum Placement {
    Start,
    #[default]
    Center,
    End,
}
impl Placement {
    pub const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];
    pub fn offset(self, space: f32) -> f32 {
        match self {
            Self::Start => 0.,
            Self::Center => space / 2.,
            Self::End => space,
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
pub enum Typeface {
    #[default]
    Sans,
    Mono,
    Arial,
    Georgia,
    Courier,
    Imported(usize),
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typography {
    pub family: Typeface,
    // None follows the box height, as in the original Studio renderer.
    pub size: Option<f32>,
    pub wrap: bool,
    pub shrink: bool,
    pub underline: bool,
    pub horizontal: Placement,
    pub vertical: Placement,
}
impl Default for Typography {
    fn default() -> Self {
        Self {
            family: Typeface::Sans,
            size: None,
            wrap: false,
            shrink: true,
            underline: false,
            horizontal: Placement::Center,
            vertical: Placement::Center,
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Stretch,
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageStyle {
    #[serde(default)]
    pub crop: Option<[f32; 2]>,
    pub arch: bool,
    pub fit: Fit,
    pub horizontal: Placement,
    pub vertical: Placement,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Text {
        value: String,
        field: Binding,
        bold: bool,
        italic: bool,
        #[serde(default)]
        style: Typography,
    },
    Image {
        #[serde(default)]
        field: Option<usize>,
        asset: Option<usize>,
        #[serde(default)]
        style: ImageStyle,
        #[serde(default)]
        ink: BTreeMap<String, Vec<Line>>,
    },
    Shape {
        form: Form,
        #[serde(default = "default_radius")]
        radius: f32,
        #[serde(default)]
        points: Vec<[f32; 2]>,
        border: f32,
        outline: [u8; 3],
    },
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub source: Binding,
    pub equals: String,
    pub color: [u8; 3],
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub hidden: bool,
    pub opacity: u8,
    pub color: Option<[u8; 3]>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Visibility {
    pub source: Binding,
    pub equals: String,
    pub show: bool,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default)]
    pub local: BTreeMap<String, Appearance>,
    #[serde(default)]
    pub visibility: Option<Visibility>,
    #[serde(default)]
    pub gradient: Option<([u8; 3], bool)>,
    #[serde(default)]
    pub mask: Option<Form>,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub group: Option<usize>,
    #[serde(default)]
    pub rule: Option<Rule>,
    pub name: String,
    pub bounds: [f32; 4],
    pub color: [u8; 3],
    pub opacity: u8,
    pub kind: Kind,
}
fn default_radius() -> f32 {
    4.
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckFont {
    pub id: usize,
    pub name: String,
    #[serde(with = "crate::files::binary")]
    pub bytes: Vec<u8>,
}
impl Layer {
    pub fn align(&mut self, vertical: bool, placement: Placement, height: f32) {
        let axis = usize::from(vertical);
        let extent = if vertical { height } else { W };
        self.bounds[axis] = placement.offset((extent - self.bounds[axis + 2]).max(0.));
    }
    pub fn text() -> Self {
        Self {
            local: BTreeMap::new(),
            visibility: None,
            gradient: None,
            mask: None,
            rotation: 0.,
            locked: false,
            hidden: false,
            group: None,
            rule: None,
            name: "Text".into(),
            bounds: [65., 100., 170., 40.],
            color: [35, 48, 67],
            opacity: 255,
            kind: Kind::Text {
                value: "New text".into(),
                field: Binding::Custom,
                bold: true,
                italic: false,
                style: Typography {
                    size: Some(22.),
                    wrap: true,
                    ..Default::default()
                },
            },
        }
    }
    pub fn image(asset: Option<usize>) -> Self {
        Self {
            name: "Image".into(),
            bounds: [70., 95., 160., 118.],
            kind: Kind::Image {
                asset,
                field: None,
                style: ImageStyle::default(),
                ink: BTreeMap::new(),
            },
            ..Self::text()
        }
    }
    pub fn shape() -> Self {
        Self {
            name: "Shape".into(),
            bounds: [98., 104., 104., 104.],
            color: [255, 190, 76],
            kind: Kind::Shape {
                form: Form::Ellipse,
                radius: 4.,
                points: vec![],
                border: 3.,
                outline: [68, 31, 58],
            },
            ..Self::text()
        }
    }
}
impl Template {
    pub fn new(name: &str, frame: [u8; 3]) -> Self {
        let text = |name: &str, field, bounds| Layer {
            name: name.into(),
            bounds,
            color: frame,
            kind: Kind::Text {
                value: String::new(),
                field,
                bold: field == Binding::Name,
                italic: field == Binding::Effect,
                style: Typography::default(),
            },
            ..Layer::text()
        };
        Self {
            name: name.into(),
            frame,
            id: 0,
            decorated: true,
            layers: vec![
                Layer {
                    name: "Artwork".into(),
                    bounds: [18., 24., 264., 245.],
                    ..Layer::image(None)
                },
                text("Rules", Binding::Effect, [20., 343., 260., 26.]),
                text("Title", Binding::Name, [22., 277., 256., 46.]),
            ],
        }
    }
    pub fn reorder(&mut self, from: usize, to: usize) {
        let l = self.layers.remove(from);
        self.layers.insert(to, l);
    }
}
impl Game {
    pub fn demo() -> Self {
        let make = |id, name: &str, templates: [&str; 2], rows: &[(&str, &str, usize)]| Deck {
            name: name.into(),
            templates: vec![
                Template::new(templates[0], [26, 49, 55]),
                Template {
                    id: 1,
                    ..Template::new(templates[1], [88, 48, 71])
                },
            ],
            cards: rows
                .iter()
                .enumerate()
                .map(|(i, &(n, e, art))| Card {
                    name: n.into(),
                    effect: e.into(),
                    art,
                    template: usize::from(i % 3 == 2),
                    id: (i + 1).to_string(),
                    count: 1,
                    ..Card::default()
                })
                .collect(),
            ..Deck::blank(id)
        };
        Self {
            name: "Wayfarers".into(),
            decks: vec![
                make(
                    1,
                    "Places",
                    ["Landmark", "Outpost"],
                    &[
                        ("Sunpass", "Move two spaces at dawn.", 0),
                        ("Jade Falls", "Recover one supply.", 1),
                        ("Night Spire", "Draw a map at dusk.", 2),
                        ("Saltwind", "Trade a map for two coins.", 3),
                        ("Red Hollow", "Rest here for one turn.", 4),
                        ("Frostlake", "Cross the lake for free.", 5),
                    ],
                ),
                make(
                    2,
                    "Journeys",
                    ["Route", "Voyage"],
                    &[
                        ("Last Light", "Skip the next camp.", 2),
                        ("Cold Crossing", "Spend one supply.", 5),
                        ("The Long Road", "Move three spaces.", 4),
                        ("Open Sea", "Sail to a port.", 3),
                    ],
                ),
                make(
                    3,
                    "Events",
                    ["Weather", "Hazard"],
                    &[
                        ("First Snow", "All travelers rest.", 5),
                        ("Rising Tide", "Return to the coast.", 3),
                        ("Heatwave", "Lose one supply.", 0),
                    ],
                ),
            ],
        }
    }
    pub fn asset_uses(&self, id: usize) -> usize {
        self.decks.iter().map(|d| d.image_uses(id)).sum()
    }
    pub fn valid(&self, assets: &HashSet<usize>) -> bool {
        !self.decks.is_empty()
            && unique(self.decks.iter().map(|d| d.id))
            && self.decks.iter().all(|d| d.valid(assets))
    }
}
fn unique<T: Eq + std::hash::Hash>(values: impl Iterator<Item = T>) -> bool {
    let mut seen = HashSet::new();
    values.into_iter().all(|v| seen.insert(v))
}
pub fn next_id(ids: impl Iterator<Item = usize>) -> usize {
    let used: HashSet<_> = ids.collect();
    (1..).find(|n| !used.contains(n)).unwrap()
}
#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Paper {
    #[default]
    Letter,
    A4,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub id: usize,
    pub name: String,
    pub image: bool,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Cell {
    Text(String),
    Image(Option<usize>),
}
impl Field {
    pub fn empty(&self) -> Cell {
        if self.image {
            Cell::Image(None)
        } else {
            Cell::Text(String::new())
        }
    }
}
// Studio versions 1-3 stored integer IDs. Excel also accepts codes with leading zeroes.
fn card_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IdValue {
        Number(usize),
        Text(String),
    }
    Ok(match IdValue::deserialize(deserializer)? {
        IdValue::Number(n) => n.to_string(),
        IdValue::Text(s) => s,
    })
}
impl Card {
    pub fn face(&self, back: bool) -> usize {
        if back { self.back } else { self.template }
    }
    pub fn face_mut(&mut self, back: bool) -> &mut usize {
        if back {
            &mut self.back
        } else {
            &mut self.template
        }
    }
    pub fn strokes(&mut self, back: bool) -> &mut Vec<Line> {
        if back {
            &mut self.back_ink
        } else {
            &mut self.ink
        }
    }
}
impl Template {
    pub fn blank(id: usize, name: &str) -> Self {
        Self {
            id,
            name: name.into(),
            decorated: false,
            frame: [35, 48, 67],
            layers: vec![],
        }
    }
}
impl Deck {
    pub fn image_uses(&self, id: usize) -> usize {
        let d = self;
        let cards = d
            .cards
            .iter()
            .map(|c| {
                usize::from(c.art == id)
                    + c.data
                        .values()
                        .filter(|v| matches!(v,Cell::Image(Some(i)) if *i==id))
                        .count()
            })
            .sum::<usize>();
        cards
            + d.templates
                .iter()
                .chain(&d.backs)
                .flat_map(|t| &t.layers)
                .filter(|l| matches!(l.kind,Kind::Image{asset:Some(i),..} if i==id))
                .count()
    }
    pub fn blank(id: usize) -> Self {
        Self {
            id,
            name: format!("Deck {id}"),
            size_mm: [63.5, 88.9],
            templates: vec![Template::blank(0, "Default front")],
            backs: vec![Template::blank(0, "Default back")],
            ..Self::default()
        }
    }
    pub fn faces(&self, back: bool) -> &[Template] {
        if back { &self.backs } else { &self.templates }
    }
    pub fn faces_mut(&mut self, back: bool) -> &mut Vec<Template> {
        if back {
            &mut self.backs
        } else {
            &mut self.templates
        }
    }
    pub fn face_id(&self, row: usize, back: bool) -> usize {
        self.cards
            .get(row)
            .map(|c| c.face(back))
            .unwrap_or(if back {
                self.default_back
            } else {
                self.default_front
            })
    }
    pub fn remove_template(&mut self, back: bool, id: usize, replacement: usize) -> bool {
        let faces = self.faces(back);
        if id == replacement
            || !faces.iter().any(|t| t.id == replacement)
            || !faces.iter().any(|t| t.id == id)
        {
            return false;
        }
        for card in &mut self.cards {
            if card.face(back) == id {
                *card.face_mut(back) = replacement;
            }
        }
        let default = if back {
            &mut self.default_back
        } else {
            &mut self.default_front
        };
        if *default == id {
            *default = replacement;
        }
        self.faces_mut(back).retain(|t| t.id != id);
        true
    }
    pub fn face_index(&self, row: usize, back: bool) -> usize {
        let id = self.face_id(row, back);
        self.faces(back)
            .iter()
            .position(|t| t.id == id)
            .expect("validated template")
    }
    pub fn assign(&mut self, row: usize, back: bool, id: usize) {
        if let Some(c) = self.cards.get_mut(row) {
            *c.face_mut(back) = id
        } else if back {
            self.default_back = id
        } else {
            self.default_front = id
        }
    }
    pub fn height(&self) -> f32 {
        W * self.size_mm[1] / self.size_mm[0]
    }
    pub fn resize(&mut self, size: [f32; 2]) {
        let old = self.height();
        self.size_mm = size;
        let height = self.height();
        let ratio = height / old;
        for t in self.templates.iter_mut().chain(&mut self.backs) {
            for l in &mut t.layers {
                let [_, y, _, h] = &mut l.bounds;
                *h = (*h * ratio).clamp(12., height);
                *y = (*y * ratio).min(height - *h);
            }
        }
        for c in &mut self.cards {
            for l in c.ink.iter_mut().chain(&mut c.back_ink) {
                for p in &mut l.points {
                    p[1] *= ratio;
                }
            }
        }
    }
    fn valid(&self, assets: &HashSet<usize>) -> bool {
        let height = self.height();
        let field = |id, image| self.fields.iter().any(|f| f.id == id && f.image == image);
        self.print.valid() && self.guides.iter().flatten().all(|x|(0.0..=1.0).contains(x)) && self.size_mm.iter().all(|v| (10.0..=500.).contains(v))
            && height >= 12.
            && unique(self.cards.iter().map(|c| &c.id)) && self.cards.iter().all(|c|!c.id.trim().is_empty())
            && unique(self.fields.iter().map(|f| f.id))
            && unique(self.fonts.iter().map(|f|f.id))
            && self.widths.values().all(|v|(50..=650).contains(v))
            && unique(self.fields.iter().map(|f| f.name.to_lowercase()))
            && [false, true].into_iter().all(|back| {
                let faces = self.faces(back);
                let default = if back {
                    self.default_back
                } else {
                    self.default_front
                };
                unique(faces.iter().map(|t| t.id))
                    && faces.iter().any(|t| t.id == default)
                    && self
                        .cards
                        .iter()
                        .all(|c| faces.iter().any(|t| t.id == c.face(back)))
            })
            && self.cards.iter().all(|c| {
                c.count > 0
                    && (c.art < ART.len() || assets.contains(&c.art))
                    && c.data.len() == self.fields.len()
                    && self.fields.iter().all(|f| match c.data.get(&f.id) {
                        Some(Cell::Text(_)) => !f.image,
                        Some(Cell::Image(a)) => {
                            f.image && a.is_none_or(|i| i < ART.len() || assets.contains(&i))
                        }
                        None => false,
                    })
                    && c.ink.iter().chain(&c.back_ink).all(|l| {
                        l.valid_pressure() && (0.1..=40.).contains(&l.width)
                            && l.points
                                .iter()
                                .flatten()
                                .all(|v| v.is_finite() && v.abs() < 100000.)
                    })
            })
            && self.templates.iter().chain(&self.backs).all(|t| {
                t.layers.iter().all(|l| {
                    let [x, y, w, h] = l.bounds;
                    l.visibility.as_ref().is_none_or(|v|match v.source{Binding::Name|Binding::Effect=>true,Binding::Field(id)=>field(id,false),_=>false}) &&
                    l.mask.is_none_or(|f|matches!(f,Form::Ellipse|Form::Triangle|Form::Diamond|Form::Hexagon)) &&
                    l.rotation.is_finite() && l.rotation.abs()<=360. && l.rule.as_ref().is_none_or(|r| match r.source {
 Binding::Name|Binding::Effect=>true, Binding::Field(i)=>self.fields.iter().any(|f|f.id==i&&!f.image), _=>false
 }) && x >= 0.
                        && y >= 0.
                        && w >= 12.
                        && h >= 12.
                        && x + w <= W + 0.01
                        && y + h <= height + 0.01
                        && match l.kind {
                            Kind::Image {
                                asset, field: id,ref ink,style, ..
                            } => {
                                style.crop.is_none_or(|p|p.into_iter().all(|x|(0.0..=1.0).contains(&x))) && ink.values().flatten().all(|line|line.valid_pressure() && (0.001..=40.).contains(&line.width) && line.points.iter().flatten().all(|v|(0.0..=1.).contains(v))) &&
                                asset.is_none_or(|i| i < ART.len() || assets.contains(&i))
                                    && id.is_none_or(|i| asset.is_none() && field(i, true))
                            }
                            Kind::Text {
                                field: source,
                                style,
                                ..
                            } => {
                                (!matches!(style.family,Typeface::Imported(id) if !self.fonts.iter().any(|f|f.id==id))) &&
                            style.size.is_none_or(|n| (1.0..=200.).contains(&n))
                                    && match source {
                                        Binding::Field(i) => field(i, false),
                                        _ => true,
                                    }
                            }
                            Kind::Shape {
                                border,
                                form,
                                ref points,radius,
                                ..
                            } => {
                                (0.0..=100.).contains(&radius) && (0.0..=30.).contains(&border)
                                    && if form == Form::Polygon {
                                        crate::polygon::triangles(points).is_some()
                                    } else {
                                        points.is_empty()
                                    }
                            }
                        }
                })
            })
    }
}
/// A zero axis leaves that dimension unchanged. Two zeroes mean move.
pub fn transform(
    [x, y, w, h]: [f32; 4],
    [dx, dy]: [f32; 2],
    handle: [i8; 2],
    height: f32,
) -> [f32; 4] {
    if handle == [0, 0] {
        return [
            (x + dx).clamp(0., (W - w).max(0.)),
            (y + dy).clamp(0., (height - h).max(0.)),
            w,
            h,
        ];
    }
    let axis = |p: f32, len: f32, shift: f32, sign: i8, end: f32| match sign {
        -1 => {
            let start = (p + shift).clamp(0., (p + len - 12.).max(0.));
            (start, p + len - start)
        }
        1 => (p, (len + shift).clamp(12., (end - p).max(12.))),
        _ => (p, len),
    };
    let (x, w) = axis(x, w, dx, handle[0], W);
    let (y, h) = axis(y, h, dy, handle[1], height);
    [x, y, w, h]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_scales_each_face_and_its_strokes() {
        let mut game = Game::demo();
        let d = &mut game.decks[0];
        d.backs[0].layers.push(Layer::shape());
        for back in [false, true] {
            d.cards[0].strokes(back).push(Line {
                pressure: vec![],
                points: vec![[150., 210.]],
                color: [0; 3],
                width: 2.,
            });
        }
        d.resize([80., 40.]);
        for back in [false, true] {
            assert!((d.cards[0].strokes(back)[0].points[0][1] - 75.).abs() < 0.01);
        }
        assert!((d.backs[0].layers[0].bounds[1] - 104. * 150. / 420.).abs() < 0.01);
        assert!(game.valid(&HashSet::new()));
    }
}
