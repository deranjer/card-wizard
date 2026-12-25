use super::*;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Component, Path},
};

pub fn check_revision(a: &Value, current: &str) -> Result<(), String> {
    if a["revision"] != current {
        return Err("Stale revision. Read get_project and check the current state.".into());
    }
    Ok(())
}
pub fn flag(a: &Value, k: &str) -> bool {
    a[k].as_bool().unwrap_or(false)
}
pub fn id(a: &Value, k: &str) -> usize {
    a[k].as_u64().unwrap_or_default() as usize
}
pub fn label(a: &Value) -> Result<String, String> {
    let s = a["name"].as_str().unwrap_or_default().trim();
    if s.is_empty() {
        return Err("Provide a nonempty name".into());
    }
    Ok(s.into())
}
pub fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}
pub fn exchange_path(
    root: &Path,
    a: &Value,
    extensions: &[&str],
    write: bool,
) -> Result<PathBuf, String> {
    let name = a["path"].as_str().unwrap_or("");
    let rel = Path::new(name);
    if name.contains(':') || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("Choose a relative path inside the exchange folder.".into());
    }
    if !extensions.is_empty()
        && !extensions
            .iter()
            .any(|e| rel.extension().is_some_and(|s| s.eq_ignore_ascii_case(e)))
    {
        return Err(format!("Expected file type {extensions:?}"));
    }
    let err = |e: std::io::Error| e.to_string();
    fs::create_dir_all(root).map_err(err)?;
    let base = root.canonicalize().map_err(err)?;
    let file = base.join(rel);
    if extensions.is_empty() {
        let dir = file.canonicalize().map_err(err)?;
        if !dir.starts_with(&base) || !dir.is_dir() {
            return Err("Expected a folder inside the exchange folder".into());
        }
        return Ok(dir);
    }
    let parent = file
        .parent()
        .ok_or("Missing parent directory")?
        .canonicalize()
        .map_err(err)?;
    if !parent.starts_with(&base) {
        return Err("Folder outside exchange area".into());
    }
    if file.symlink_metadata().is_ok() {
        if !file.is_file()
            || file.is_symlink()
            || !file.canonicalize().map_err(err)?.starts_with(&base)
        {
            return Err("Expected a regular file in the exchange folder".into());
        }
        if write && !flag(a, "overwrite") {
            return Err(
                "File already exists. Choose another path or explicitly request overwrite.".into(),
            );
        }
    } else if !write {
        return Err(format!("No such file in the exchange folder: {name}"));
    }
    Ok(file)
}
pub fn deck<'a>(s: &'a State, a: &Value) -> Result<&'a Deck, String> {
    Ok(&s.game.decks[s.game.index_of(id(a, "deck_id"))?])
}
pub fn row(d: &Deck, a: &Value) -> Result<usize, String> {
    d.cards
        .iter()
        .position(|c| a["card_id"] == c.id)
        .ok_or_else(|| "Unknown card ID".into())
}
fn template(d: &Deck, a: &Value) -> Result<usize, String> {
    d.faces(flag(a, "back"))
        .iter()
        .position(|t| t.id == id(a, "template_id"))
        .ok_or_else(|| "Unknown template for this face".into())
}
fn selected(d: &Deck, a: &Value) -> Result<Vec<usize>, String> {
    let ids: Vec<String> = read(&a["card_ids"])?;
    if ids.is_empty() {
        return Err("Choose at least one card".into());
    }
    let indexes = d
        .cards
        .iter()
        .enumerate()
        .filter_map(|(i, c)| ids.contains(&c.id).then_some(i))
        .collect::<Vec<_>>();
    if indexes.len() != ids.len() {
        return Err("Unknown or repeated card IDs".into());
    }
    Ok(indexes)
}
fn layer_value(l: &Layer) -> Value {
    let mut data = json!(l);
    let kind = data.as_object_mut().unwrap().remove("kind").unwrap();
    let (k, v) = kind.as_object().unwrap().iter().next().unwrap();
    data["kind"] = json!(k);
    for (key, val) in v.as_object().unwrap() {
        if key != "ink" {
            data[key] = val.clone();
        }
    }
    data
}
fn schema() -> Value {
    json!({"coordinates":"Card width is 300 units, height follows deck aspect ratio. Bounds [x,y,width,height] must fit, minimum 12 per dimension. Colors are RGB bytes. Opacity is 0 to 255. Layer indexes start at zero at the bottom.",
 "defaults":[layer_value(&Layer::text()),layer_value(&Layer::image(None)),layer_value(&Layer::shape())],
 "text_field":["Custom","Name","Effect","Footer",{"Field":1}],"image":"asset and field are mutually exclusive numeric IDs. Set both null for card art.",
 "font_family":["Sans","Mono","Arial","Georgia","Courier",{"Imported":1}],"placement":["Start","Center","End"],"image_fit":["Contain","Cover","Stretch"],
 "shape":["Rectangle","Ellipse","Triangle","Diamond","Star","Hexagon","Divider","Outline","Polygon"],
 "polygon":"3 to 64 [x,y] points normalized to the layer box.","rule_example":{"source":"Name","equals":"Sunpass","color":[255,128,0]}})
}
fn patch(l: &mut Layer, props: &Value) -> Result<(), String> {
    let props = props.as_object().ok_or("Expected layer properties")?;
    if l.locked && !(props.len() == 1 && props.get("locked") == Some(&json!(false))) {
        return Err("Unlock this layer first".into());
    }
    let mut data = json!(&*l);
    let kind = data["kind"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    for (k, v) in props {
        if k == "kind" || k == "ink" {
            return Err(format!("Cannot patch {k}"));
        }
        if data.get(k).is_some() {
            data[k] = v.clone();
            continue;
        }
        let target = &mut data["kind"][&kind];
        if target.get(k).is_none() {
            return Err(format!("Invalid {kind} property {k}"));
        }
        if k == "style" {
            for (key, val) in v.as_object().ok_or("Expected style object")? {
                if target["style"].get(key).is_none() {
                    return Err(format!("Unknown style property {key}"));
                }
                target["style"][key] = val.clone();
            }
        } else {
            target[k] = v.clone();
        }
    }
    *l = read(&data)?;
    Ok(())
}
fn lines<'a>(d: &'a mut Deck, a: &Value) -> Result<(&'a mut Vec<Line>, bool), String> {
    let r = row(d, a)?;
    let b = flag(a, "back");
    if a.get("layer_index").is_none() {
        return Ok((d.cards[r].strokes(b), false));
    }
    let t = d.face_index(r, b);
    let key = d.cards[r].id.clone();
    let l = d.faces_mut(b)[t]
        .layers
        .get_mut(id(a, "layer_index"))
        .ok_or("No image at layer_index")?;
    if l.locked {
        return Err("Image is locked".into());
    }
    if let Kind::Image { ink, .. } = &mut l.kind {
        Ok((ink.entry(key).or_default(), true))
    } else {
        Err("Expected an image layer".into())
    }
}
impl Studio {
    pub fn folder(&self) -> PathBuf {
        self.exchange.clone().unwrap_or_else(|| {
            transport::home()
                .expect("live session profile")
                .with_file_name("Exchange")
        })
    }
    pub fn selection(&self) -> Value {
        let s = &self.state;
        json!({"deck_id":s.deck().id,"card_id":s.deck().cards.get(s.row()).map(|c|&c.id),"back":s.back,"template_id":s.deck().faces(s.back)[s.template()].id,"preview":s.preview,"layers":if self.tool==Tool::Object{self.members()}else{vec![]},"panels":self.panels,"review":self.review})
    }
    pub fn inspect(&self, n: &str, a: &Value) -> Result<Option<Value>, String> {
        let s = &self.state;
        let back = flag(a, "back");
        let data = match n {
            "get_history" => {
                json!({"undo":self.undo.len(),"redo":self.redo.len(),"unsaved":self.dirty})
            }
            "get_selection" => self.selection(),
            "list_assets" => {
                json!({"assets":self.names().into_iter().map(|(i,name)|json!({"id":i,"name":name,"built_in":i<ART.len(),"uses":s.game.asset_uses(i)})).collect::<Vec<_>>()})
            }
            "list_decks" => {
                json!({"decks":s.game.decks.iter().map(|d|json!({"id":d.id,"name":d.name,"size_mm":d.size_mm,"design_height":d.height(),"paper":d.paper,"cut_guides":d.cut_guides,"cards":d.cards.len(),"default_front":d.default_front,"default_back":d.default_back})).collect::<Vec<_>>()})
            }
            "list_columns" => {
                json!({"core":["ID","Name","Effect","Copies","Front","Back","Artwork"],"fields":deck(s,a)?.fields})
            }
            "list_fonts" => {
                let d = deck(s, a)?;
                json!({"fonts":d.fonts.iter().map(|f|json!({"name":f.name,"id":f.id,"uses":d.font_uses(f.id)})).collect::<Vec<_>>()})
            }
            "layer_schema" => schema(),
            "list_templates" => {
                let d = deck(s, a)?;
                json!({"templates":d.faces(back).iter().map(|t|json!({"name":t.name,"id":t.id,"layers":t.layers.len(),"cards":d.cards.iter().filter(|c|c.face(back)==t.id).count(),"default":t.id==if back{d.default_back}else{d.default_front}})).collect::<Vec<_>>()})
            }
            "get_template" => {
                let d = deck(s, a)?;
                let t = &d.faces(back)[template(d, a)?];
                json!({"template_id":t.id,"name":t.name,"frame":t.frame,"decorated":t.decorated,"height":d.height(),"layers":t.layers.iter().map(layer_value).collect::<Vec<_>>()})
            }
            "list_strokes" => {
                let d = deck(s, a)?;
                let r = row(d, a)?;
                let c = &d.cards[r];
                let strokes = if a.get("layer_index").is_some() {
                    let l = d.faces(back)[d.face_index(r, back)]
                        .layers
                        .get(id(a, "layer_index"))
                        .ok_or("Unknown layer")?;
                    let Kind::Image { ink, .. } = &l.kind else {
                        return Err("Expected image layer".into());
                    };
                    ink.get(&c.id).map_or(&[][..], Vec::as_slice)
                } else if back {
                    &c.back_ink
                } else {
                    &c.ink
                };
                json!({"strokes":strokes})
            }
            _ => return Ok(None),
        };
        Ok(Some(data))
    }
    pub fn workspace(&mut self, n: &str, a: &Value) -> Result<(), String> {
        if n == "focus_layer" {
            let d = deck(&self.state, a)?;
            let b = flag(a, "back");
            let t = template(d, a)?;
            let i = id(a, "index");
            if i >= d.faces(b)[t].layers.len() {
                return Err("Unknown layer".into());
            }
            self.state.deck = self.state.game.index_of(id(a, "deck_id"))?;
            self.state.back = b;
            self.browse(id(a, "template_id"));
            self.select_layer(i, false);
            self.full = false;
            self.review = false;
            return Ok(());
        }
        let show = a["visible"].as_bool().unwrap_or(true);
        self.review = false;
        self.full = false;
        match a["panel"].as_str().unwrap() {
            "project" => self.panels[0] = show,
            "inspector" => self.panels[1] = show,
            "canvas" => {
                if show {
                    if self.panels != [false; 3] {
                        self.restore = self.panels;
                    }
                    self.panels = [false; 3];
                } else {
                    self.panels = self.restore;
                }
            }
            tab @ ("spreadsheet" | "cards" | "library" | "fonts") => {
                self.panels[2] = show;
                self.font_view = tab == "fonts";
                self.tab = match tab {
                    "spreadsheet" => Tab::Spreadsheet,
                    "cards" => Tab::Cards,
                    _ => Tab::Library,
                };
            }
            v => {
                self.review = show;
                self.output.view = match v {
                    "statistics" => review::View::Statistics,
                    "print" => review::View::Print,
                    "proof" => review::View::Proof,
                    _ => review::View::Preflight,
                };
            }
        }
        Ok(())
    }
}

impl Studio {
    pub fn mutate(&mut self, ctx: &Context, n: &str, a: &Value) -> Reply {
        if n == "rename_project" {
            self.state.game.name = label(a)?;
            return Ok(json!({"name":self.state.game.name}));
        }
        if matches!(n, "replace_asset" | "import_asset") {
            let path = exchange_path(
                &self.folder(),
                a,
                &["png", "jpg", "jpeg", "webp", "gif"],
                false,
            )?;
            let asset = if n == "replace_asset" {
                let i = id(a, "asset_id");
                self.replace_image(ctx, i, &path)?;
                i
            } else {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                self.add_image(ctx, name, fs::read(&path).map_err(|e| e.to_string())?)?;
                let i = self.state.assets.last().unwrap().id;
                self.state.sources.insert(i, path);
                i
            };
            return Ok(json!({"asset_id":asset,"name":self.names()[&asset]}));
        }
        if n == "delete_asset" {
            self.remove_image(id(a, "asset_id"))?;
            return Ok(json!({"removed":a["asset_id"]}));
        }
        if n == "import_excel" {
            let path = exchange_path(&self.folder(), a, &["xlsx"], false)?;
            let new = flag(a, "new_deck");
            if new == a.get("deck_id").is_some() {
                return Err("Choose either new_deck=true or an existing deck_id.".into());
            }
            if !new {
                self.state.deck = self.state.game.index_of(id(a, "deck_id"))?;
            }
            return excel::exchange(
                self,
                fs::read(path).map_err(|e| e.to_string())?,
                a["sheet"].as_str(),
                new,
                flag(a, "apply"),
                flag(a, "merge"),
            );
        }
        let di = self.state.game.index_of(id(a, "deck_id"))?;
        self.state.deck = di;
        if n == "delete_deck" {
            if self.state.game.decks.len() == 1 {
                return Err("Keep at least one deck".into());
            }
            self.state.game.decks.remove(di);
            self.state.rows.remove(di);
            self.state.deck = di.saturating_sub(1);
            return Ok(json!({"removed":a["deck_id"]}));
        }
        if n == "duplicate_deck" {
            let name = label(a)?;
            let next = self
                .state
                .game
                .duplicate_deck(di, a["copy_cards"] != false)?;
            self.state.deck = next;
            self.state.rows.push(0);
            let d = &mut self.state.game.decks[next];
            d.name = name;
            return Ok(json!({"deck_id":d.id,"cards":d.cards.len()}));
        }
        if n == "import_font" {
            let path = exchange_path(&self.folder(), a, &["ttf", "otf", "woff", "woff2"], false)?;
            let d = &mut self.state.game.decks[di];
            d.import_font(
                path.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read(path).map_err(|e| e.to_string())?,
            )?;
            return Ok(json!({"font_id":d.fonts.last().unwrap().id}));
        }
        let d = &mut self.state.game.decks[di];
        let b = flag(a, "back");
        let tid = id(a, "template_id");
        match n {
            "delete_font" => {
                let fid = id(a, "font_id");
                if d.font_uses(fid) != 0 {
                    return Err("Font still in use".into());
                }
                let i = d
                    .fonts
                    .iter()
                    .position(|f| f.id == fid)
                    .ok_or("Unknown font")?;
                d.fonts.remove(i);
                Ok(json!({"removed":fid}))
            }
            "update_deck" => {
                if a.get("name").is_some() {
                    d.name = label(a)?;
                }
                if let Some(v) = a.get("paper") {
                    d.paper = read(v)?;
                }
                if let Some(v) = a.get("cut_guides") {
                    d.cut_guides = read(v)?;
                }
                if let Some(v) = a.get("default_front") {
                    d.default_front = read(v)?;
                }
                if let Some(v) = a.get("default_back") {
                    d.default_back = read(v)?;
                }
                if let Some(v) = a.get("size_mm") {
                    let size: [f32; 2] = read(v)?;
                    if !size.iter().all(|v| (10.0..=500.).contains(v))
                        || W * size[1] / size[0] < 12.
                    {
                        return Err("Unsupported card dimensions".into());
                    }
                    d.resize(size);
                }
                Ok(json!({"deck_id":d.id,"size_mm":d.size_mm,"height":d.height()}))
            }
            "delete_cards" => {
                let indices = selected(d, a)?;
                self.state.rows[di] = d.delete_rows(&indices, self.state.rows[di]);
                Ok(json!({"removed":indices.len(),"remaining":d.cards.len()}))
            }
            "change_card_id" | "duplicate_card" | "move_card" => {
                let index = row(d, a)?;
                let result = match n {
                    "change_card_id" => {
                        d.change_card_id(index, a["new_id"].as_str().unwrap_or_default())?;
                        index
                    }
                    "duplicate_card" => {
                        let new = d.duplicate_card(index);
                        self.state.rows[di] = new;
                        new
                    }
                    _ => {
                        let to = id(a, "to");
                        self.state.rows[di] = d.move_card(index, to, self.state.rows[di])?;
                        to
                    }
                };
                Ok(json!({"card_id":d.cards[result].id,"index":result}))
            }
            "update_column" | "delete_column" => {
                let fid = id(a, "field_id");
                let pos = d
                    .fields
                    .iter()
                    .position(|f| f.id == fid)
                    .ok_or("Unknown field")?;
                if n == "delete_column" {
                    d.remove_field(fid);
                } else {
                    if a.get("name").is_some() {
                        let v = label(a)?;
                        if !d.field_name_available(&v, Some(fid)) {
                            return Err("Duplicate or reserved name".into());
                        }
                        d.fields[pos].name = v;
                    }
                    if a.get("to").is_some() {
                        let dest = id(a, "to");
                        if dest >= d.fields.len() {
                            return Err("Invalid column position".into());
                        }
                        let f = d.fields.remove(pos);
                        d.fields.insert(dest, f);
                    }
                }
                Ok(json!({"fields":d.fields}))
            }
            "assign_template" | "assign_asset" => {
                let rows = selected(d, a)?;
                self.state.rows[di] = rows[0];
                if n == "assign_template" {
                    template(d, a)?;
                    for &r in &rows {
                        d.assign(r, b, tid);
                    }
                } else {
                    let asset = id(a, "asset_id");
                    if let Some(field) = a["field"].as_str() {
                        let f = d
                            .fields
                            .iter()
                            .find(|f| f.image && f.name == field)
                            .ok_or("Unknown image field")?;
                        for &r in &rows {
                            d.cards[r].data.insert(f.id, Cell::Image(Some(asset)));
                        }
                    } else {
                        for &r in &rows {
                            d.cards[r].art = asset;
                        }
                    }
                }
                Ok(json!({"updated":rows.len()}))
            }
            "create_stroke" | "update_stroke" | "delete_stroke" => {
                self.state.rows[di] = row(d, a)?;
                let height = d.height();
                let (lines, on_layer) = lines(d, a)?;
                let index = if n == "create_stroke" {
                    lines.len()
                } else {
                    id(a, "stroke_index")
                };
                if n != "create_stroke" && index >= lines.len() {
                    return Err("Unknown stroke".into());
                }
                if n == "delete_stroke" {
                    lines.remove(index);
                } else {
                    let mut line = if n == "create_stroke" {
                        Line {
                            pressure: vec![],
                            points: vec![],
                            color: [0; 3],
                            width: 1.,
                        }
                    } else {
                        lines[index].clone()
                    };
                    if let Some(v) = a.get("points") {
                        line.points = read(v)?;
                        line.pressure.clear();
                    }
                    if let Some(v) = a.get("width") {
                        line.width = read(v)?;
                    }
                    if let Some(v) = a.get("color") {
                        line.color = read(v)?;
                    }
                    let (x, y) = if on_layer { (1., 1.) } else { (W, height) };
                    if line.points.is_empty()
                        || line
                            .points
                            .iter()
                            .any(|p| !(0.0..=x).contains(&p[0]) || !(0.0..=y).contains(&p[1]))
                    {
                        return Err("Provide points inside the drawing area".into());
                    }
                    if on_layer && line.width > 1. {
                        return Err("Use normalized image stroke width".into());
                    }
                    if n == "create_stroke" {
                        lines.push(line);
                    } else {
                        lines[index] = line;
                    }
                }
                Ok(json!({"stroke_index":index,"count":lines.len()}))
            }
            _ => design(d, n, a),
        }
    }
}
fn design(d: &mut Deck, n: &str, a: &Value) -> Reply {
    let b = flag(a, "back");
    let tid = id(a, "template_id");
    if n == "delete_template" {
        if !d.remove_template(b, tid, id(a, "replacement_id")) {
            return Err("Choose a different existing replacement template".into());
        }
        return Ok(json!({"removed":tid}));
    }
    let ti = if matches!(n, "create_template" | "duplicate_template") {
        let name = label(a)?;
        let key = next_id(d.faces(b).iter().map(|t| t.id));
        let mut t = if n == "duplicate_template" {
            d.faces(b)[template(d, a)?].clone()
        } else {
            Template::blank(key, &name)
        };
        t.name = name;
        t.id = key;
        d.faces_mut(b).push(t);
        d.faces(b).len() - 1
    } else {
        template(d, a)?
    };
    let h = d.height();
    let t = &mut d.faces_mut(b)[ti];
    let mut out = json!({"template_id":t.id,"back":b});
    if matches!(
        n,
        "update_template" | "create_template" | "duplicate_template"
    ) {
        if a.get("name").is_some() {
            t.name = label(a)?;
        }
        if let Some(v) = a.get("frame") {
            t.frame = read(v)?;
        }
        if let Some(v) = a.get("decorated") {
            t.decorated = read(v)?;
        }
        return Ok(out);
    }
    let i = id(a, "index");
    let layers = &mut t.layers;
    if matches!(n, "add_layer" | "create_polygon") {
        let mut l = match a["kind"].as_str() {
            Some("Text") => Layer::text(),
            Some("Image") => Layer::image(None),
            _ => Layer::shape(),
        };
        l.bounds[3] = l.bounds[3].min(h);
        l.bounds[1] = l.bounds[1].min(h - l.bounds[3]);
        if let Some(p) = a.get("properties") {
            patch(&mut l, p)?;
        }
        if n == "create_polygon"
            && let Kind::Shape { form, points, .. } = &mut l.kind
        {
            *form = Form::Polygon;
            *points = read(&a["points"])?;
        }
        out["index"] = json!(layers.len());
        layers.push(l);
        return Ok(out);
    }
    let l = layers.get_mut(i).ok_or("Unknown layer index")?;
    if l.locked && n != "update_layer" {
        return Err("Layer is locked".into());
    }
    out["index"] = json!(i);
    match n {
        "update_layer" => patch(l, &a["properties"])?,
        "update_points" => patch(l, &json!({"form":"Polygon","points":a["points"]}))?,
        "delete_layer" => {
            layers.remove(i);
            out.as_object_mut().unwrap().remove("index");
        }
        "duplicate_layer" => {
            let mut copy = l.clone();
            copy.name.push_str(" copy");
            copy.group = None;
            layers.insert(i + 1, copy);
            out["index"] = json!(i + 1);
        }
        "reorder_layers" => {
            let dest = id(a, "to");
            if dest >= layers.len() {
                return Err("Unknown target index".into());
            }
            t.reorder(i, dest);
            out["index"] = json!(dest);
        }
        _ => return Err("Unsupported layer operation".into()),
    }
    Ok(out)
}
