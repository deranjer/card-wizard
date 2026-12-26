//! Drive the packaged stdio entry point, including a real isolated project and exports.
use base64::prelude::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};

struct Client {
    p: Child,
    reader: BufReader<ChildStdout>,
    seq: u32,
    rev: String,
    tools: BTreeMap<String, bool>,
    used: BTreeSet<String>,
}
impl Client {
    fn rpc(&mut self, method: &str, args: Value) -> Value {
        self.seq += 1;
        let q = json!({"jsonrpc":"2.0","id":self.seq,"method":method,"params":args});
        writeln!(self.p.stdin.as_mut().unwrap(), "{q}").unwrap();
        let mut text = String::new();
        self.reader.read_line(&mut text).unwrap();
        let r: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(r["id"], self.seq);
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    }
    fn invoke(&mut self, name: &str, mut args: Value) -> Value {
        self.used.insert(name.into());
        if self.tools[name] && args.get("revision").is_none() {
            args["revision"] = json!(self.rev);
        }
        self.rpc("tools/call", json!({"name":name,"arguments":args}))
    }
    fn fail(&mut self, name: &str, args: Value) {
        let out = self.invoke(name, args);
        assert_eq!(out["isError"], true, "{name} unexpectedly succeeded");
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        let r = self.invoke(name, args);
        assert_eq!(r["isError"], false, "{name}: {}", r["content"][0]["text"]);
        let v: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
        self.rev = v["revision"].as_str().unwrap().to_owned();
        if name.starts_with("render_") {
            let img = &r["content"][1];
            assert_eq!(img["mimeType"], "image/png");
            let bytes = BASE64_STANDARD
                .decode(img["data"].as_str().unwrap())
                .unwrap();
            let pixels = image::load_from_memory(&bytes).unwrap();
            assert_eq!(pixels.width(), v["width"].as_u64().unwrap() as u32);
            assert_eq!(pixels.height(), v["height"].as_u64().unwrap() as u32);
        }
        v
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.p.stdin.take();
        let _ = self.p.wait();
    }
}
#[test]
fn stdio_workflow() {
    let root = std::env::temp_dir().join(format!("studio-mcp-{}", getrandom::u64().unwrap()));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("Nunito.woff2"),
        include_bytes!("../../frontend/src/assets/fonts/nunito-v16-latin-regular.woff2"),
    )
    .unwrap();
    image::RgbImage::from_pixel(4, 5, image::Rgb([255, 80, 60]))
        .save(root.join("art.png"))
        .unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_card-wizard-mcp"))
        .arg("--headless")
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let reader = BufReader::new(p.stdout.take().unwrap());
    let mut c = Client {
        p,
        reader,
        seq: 0,
        rev: String::new(),
        tools: BTreeMap::new(),
        used: BTreeSet::new(),
    };
    c.rpc("initialize",json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}));
    writeln!(
        c.p.stdin.as_mut().unwrap(),
        "{}",
        json!({"jsonrpc":"2.0","method":"notifications/initialized"})
    )
    .unwrap();
    for t in c.rpc("tools/list", json!({}))["tools"].as_array().unwrap() {
        assert!(
            c.tools
                .insert(
                    t["name"].as_str().unwrap().to_owned(),
                    t["inputSchema"]["required"]
                        .as_array()
                        .unwrap()
                        .contains(&json!("revision"))
                )
                .is_none()
        );
    }
    macro_rules! run{($name:literal, $($kv:tt)*)=>{c.call($name,json!({$($kv)*}))}}
    macro_rules! deck{($name:literal, $($kv:tt)*)=>{run!($name,"deck_id":1,$($kv)*)}}
    macro_rules! design{($name:literal, $($kv:tt)*)=>{deck!($name,"template_id":0,$($kv)*)}}
    macro_rules! ink{($name:literal, $($kv:tt)*)=>{deck!($name,"card_id":"1","layer_index":0,$($kv)*)}}
    run!("get_project",);
    run!("create_project","name":"Test");
    run!("rename_project","name":"Game");
    c.fail("create_project", json!({"name":"Discard"}));
    c.fail("save_project", json!({"path":"../outside.cwstudio"}));
    c.fail("save_project", json!({"path":"file.exe"}));
    c.fail(
        "rename_project",
        json!({"revision":"wrong","name":"Discard"}),
    );
    deck!("rename_deck","name":"Relics");
    deck!("update_deck","cut_guides":true,"paper":"A4","size_mm":[64,90]);
    run!("create_deck","name":"More","copy_from":1);
    deck!("add_column","name":"Cost");
    deck!("add_column","name":"Icon","image":true);
    deck!("update_column","field_id":1,"name":"Value","to":1);
    assert_eq!(deck!("list_columns",)["fields"][1]["name"], "Value");
    deck!("add_cards","cards":[{"name":"Crown"},{"name":"Bell"}]);
    deck!("update_cells","cards":[{"id":"1","fields":{"Value":"25"}}]);
    deck!("update_cards","cards":[{"id":"2","count":4}]);
    c.fail(
        "update_cells",
        json!({"deck_id":1,"cards":[{"id":"1","name":"wrong"},{"id":"2","front":900}]}),
    );
    assert_eq!(deck!("list_cards",)["cards"][0]["name"], "Crown");
    deck!("select_card","card_id":"2");
    assert_eq!(run!("get_selection",)["card_id"], "2");
    run!("layer_schema",);
    let asset = run!("import_asset","path":"art.png")["asset_id"].clone();
    run!("replace_asset","path":"art.png","asset_id":asset);
    deck!("assign_asset","asset_id":asset,"field":"Icon","card_ids":["1","2"]);
    run!("list_assets",);
    c.fail("delete_asset", json!({"asset_id":asset}));
    let font = deck!("import_font","path":"Nunito.woff2")["font_id"].clone();
    deck!("list_fonts",);
    design!("add_layer","kind":"Image","properties":{"bounds":[10,10,280,180],"field":2,"style":{"arch":true}});
    design!("add_layer","kind":"Text","properties":{"field":"Name","style":{"family":{"Imported":font}},"bounds":[10,200,280,35]});
    design!("create_polygon","points":[[0,0],[1,0],[1,1]],"properties":{"bounds":[20,270,70,70]});
    design!("update_points","index":2,"points":[[0,0],[1,0],[0,1]]);
    design!("update_layer","index":1,"properties":{"style":{"size":22},"locked":true});
    c.fail(
        "delete_layer",
        json!({"deck_id":1,"template_id":0,"index":1}),
    );
    design!("update_layer","index":1,"properties":{"locked":false});
    design!("duplicate_layer","index":2);
    design!("reorder_layers","index":3,"to":2);
    design!("delete_layer","index":3);
    assert_eq!(design!("get_template",)["layers"][1]["style"]["size"], 22.0);
    ink!("create_stroke","width":0.02,"points":[[0.1,0.2],[0.3,0.4]],"color":[4,80,255]);
    ink!("update_stroke","stroke_index":0,"color":[0,255,0]);
    assert_eq!(ink!("list_strokes",)["strokes"][0]["color"][1], 255);
    ink!("delete_stroke","stroke_index":0);
    deck!("create_template","name":"Spare");
    design!("duplicate_template","name":"Variant");
    deck!("update_template","template_id":2,"name":"Rare","frame":[2,8,40]);
    deck!("assign_template","template_id":2,"card_ids":["2"]);
    deck!("list_templates",);
    deck!("delete_template","template_id":1,"replacement_id":0);
    deck!("render_card","card_id":"1");
    deck!("render_deck_preview",);
    assert_eq!(run!("validate_project",)["valid"], true);
    deck!("check_text_overflow",);
    assert_eq!(deck!("get_deck_statistics",)["decks"][0]["copies"], 5);
    deck!("export_pdf","path":"proof.pdf","dpi":72);
    let png = deck!("export_png","dpi":72);
    assert_eq!(
        fs::read_dir(png["path"].as_str().unwrap()).unwrap().count(),
        4
    );
    assert!(
        fs::read(root.join("proof.pdf"))
            .unwrap()
            .starts_with(b"%PDF")
    );
    deck!("export_excel","path":"test.xlsx");
    assert_eq!(deck!("import_excel","path":"test.xlsx")["applied"], false);
    deck!("import_excel","path":"test.xlsx","apply":true);
    run!("save_project","path":"game.cwstudio");
    c.fail("save_project", json!({"path":"game.cwstudio"}));
    run!("open_project","path":"game.cwstudio");
    assert_eq!(run!("get_history",)["undo"], 0);
    deck!("duplicate_deck","name":"Copy");
    assert_eq!(run!("list_decks",)["decks"].as_array().unwrap().len(), 3);
    run!("delete_deck","deck_id":3);
    run!("undo",);
    run!("redo",);
    let duplicate = deck!("duplicate_card","card_id":"1");
    assert_eq!(duplicate["card_id"], "1-copy");
    deck!("change_card_id","card_id":"1-copy","new_id":"001");
    deck!("move_card","card_id":"001","to":0);
    assert_eq!(deck!("list_cards",)["cards"][0]["id"], "001");
    deck!("delete_cards","card_ids":["1","001"]);
    deck!("delete_column","field_id":2);
    run!("delete_asset","asset_id":asset);
    c.fail("delete_font", json!({"deck_id":1,"font_id":font}));
    deck!("delete_template","template_id":2,"replacement_id":0);
    design!("delete_layer","index":1);
    deck!("delete_font","font_id":font);
    c.fail("show_panel", json!({"panel":"print"}));
    c.fail(
        "focus_layer",
        json!({"deck_id":1,"template_id":0,"index":0}),
    );
    assert_eq!(c.used, c.tools.keys().cloned().collect());
    drop(c);
    fs::remove_dir_all(root).unwrap();
}
