use serde_json::{Value, json};
pub fn tools() -> Value {
    let id = json!({"type":"integer","minimum":0});
    let text = json!({"type":"string"});
    let rev = json!({"type":"string","description":"Current revision from get_project or the last successful edit."});
    let tool = |name: &str, desc: &str, properties: Value, required: &[&str], read: bool| {
        json!({
 "name":name,"description":desc,"annotations":{"readOnlyHint":read,"destructiveHint":matches!(name,"update_cards"|"rename_deck"),"openWorldHint":false},
 "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}})
    };
    let cards = |new: bool| {
        json!({"type":"array","minItems":1,"maxItems":200,"items":{
 "type":"object","properties":{"id":text,"name":text,"effect":text,"count":{"type":"integer","minimum":1,"maximum":u32::MAX},"front":id,"back":id,"art":id,
 "fields":{"type":"object","description":"Custom column names mapped to text, image IDs, or null to clear an image.","additionalProperties":{"type":["string","integer","null"]}}},
 "required":if new{vec!["name"]}else{vec!["id"]},"additionalProperties":false}})
    };
    let mut result = json!([
        tool(
            "get_project",
            "Read the live Studio project, selection, revision, deck IDs, columns, template IDs and asset IDs. Start here.",
            json!({}),
            &[],
            true
        ),
        tool(
            "list_cards",
            "Read rows by stable deck ID. Offset starts at zero.",
            json!({"deck_id":id,"offset":id,"limit":{"type":"integer","minimum":1,"maximum":200}}),
            &["deck_id"],
            true
        ),
        tool(
            "select_card",
            "Show a card in the live designer without editing the document.",
            json!({"revision":rev,"deck_id":id,"card_id":text,"back":{"type":"boolean"}}),
            &["revision", "deck_id", "card_id"],
            false
        ),
        tool(
            "create_deck",
            "Add a deck with blank templates. Optionally copy designs and columns from another deck, without cards or drawings.",
            json!({"revision":rev,"name":text,"copy_from":id}),
            &["revision", "name"],
            false
        ),
        tool(
            "rename_deck",
            "Rename a deck.",
            json!({"revision":rev,"deck_id":id,"name":text}),
            &["revision", "deck_id", "name"],
            false
        ),
        tool(
            "add_column",
            "Add a text or image column.",
            json!({"revision":rev,"deck_id":id,"name":text,"image":{"type":"boolean"}}),
            &["revision", "deck_id", "name"],
            false
        ),
        tool(
            "add_cards",
            "Append up to 200 cards as one undo step. Optional string IDs must be unique. Missing values use deck defaults.",
            json!({"revision":rev,"deck_id":id,"cards":cards(true)}),
            &["revision", "deck_id", "cards"],
            false
        ),
        tool(
            "update_cards",
            "Patch rows by string ID in one undo step. Omitted fields stay unchanged. Changes remain unsaved.",
            json!({"revision":rev,"deck_id":id,"cards":cards(false)}),
            &["revision", "deck_id", "cards"],
            false
        )
    ]);
    extend(result.as_array_mut().unwrap());
    result
}

fn field(key: &str) -> Value {
    let string = json!({"type":"string"});
    let uint = json!({"type":"integer","minimum":0});
    let boolean = json!({"type":"boolean"});
    let point = json!({"type":"array","minItems":2,"maxItems":2,"items":{"type":"number"}});
    match key {
        "revision" => {
            json!({"type":"string","description":"Latest project revision. Refresh after conflicts."})
        }
        "path" => {
            json!({"type":"string","description":"Relative to get_project.exchange_folder. Use the correct extension."})
        }
        "replacement_id" | "deck_id" | "template_id" | "asset_id" | "font_id" | "field_id"
        | "index" | "to" | "offset" | "default_front" | "default_back" | "limit" | "dpi"
        | "layer_index" | "stroke_index" => uint,
        "back" | "overwrite" | "cut_guides" | "decorated" | "apply" | "new_deck" | "visible"
        | "copy_cards" | "merge" => boolean,
        "paper" => json!({"enum":["Letter","A4"],"type":"string"}),
        "panel" => {
            json!({"type":"string","enum":["project","inspector","cards","spreadsheet","library","fonts","canvas","proof","print","preflight","statistics"]})
        }
        "size_mm" => point,
        "points" => json!({"type":"array","items":point}),
        "width" => json!({"type":"number"}),
        "color" | "frame" => {
            json!({"type":"array","minItems":3,"maxItems":3,"items":{"type":"integer","minimum":0,"maximum":255}})
        }
        "card_ids" => json!({"type":"array","items":string,"minItems":1,"uniqueItems":true}),
        "kind" => json!({"type":"string","enum":["Text","Image","Shape"]}),
        "properties" => {
            json!({"type":"object","description":"Partial layer properties. See get_template or layer_schema. Use [x,y,width,height] bounds, RGB arrays, and nested style settings."})
        }
        _ => string,
    }
}
fn extend(list: &mut Vec<Value>) {
    // A trailing ? means optional. All document and workspace changes carry a revision.
    for (name, desc, args) in [
        (
            "create_project",
            "Start an empty unsaved project. Save changes before switching.",
            "revision name",
        ),
        (
            "open_project",
            "Open a .cwstudio file. Refuses to replace unsaved changes.",
            "revision path",
        ),
        (
            "save_project",
            "Save to a .cwstudio file. Set overwrite explicitly for an existing file.",
            "revision path overwrite?",
        ),
        ("rename_project", "Set the game name.", "revision name"),
        (
            "list_decks",
            "List decks, physical sizes, defaults, paper and counts.",
            "",
        ),
        (
            "update_deck",
            "Change deck settings. size_mm is [width,height] and rescales layouts.",
            "revision deck_id name? size_mm? paper? cut_guides? default_front? default_back?",
        ),
        (
            "duplicate_deck",
            "Copy deck settings, templates, fonts and columns. Includes cards unless copy_cards is false.",
            "revision deck_id name copy_cards?",
        ),
        (
            "delete_deck",
            "Delete a deck including its cards. Keep at least one deck.",
            "revision deck_id",
        ),
        (
            "change_card_id",
            "Change a card ID and migrate image strokes. Update external workbooks separately.",
            "revision deck_id card_id new_id",
        ),
        (
            "duplicate_card",
            "Insert an independent copy after this card and return its unique ID.",
            "revision deck_id card_id",
        ),
        (
            "move_card",
            "Move to a permanent zero-based deck position. Changes print order.",
            "revision deck_id card_id to",
        ),
        (
            "delete_cards",
            "Remove cards and their anchored ink by string ID in one step.",
            "revision deck_id card_ids",
        ),
        (
            "list_columns",
            "Inspect built-in and custom columns.",
            "deck_id",
        ),
        (
            "update_column",
            "Rename or move a custom column. to is a zero-based custom column index.",
            "revision deck_id field_id name? to?",
        ),
        (
            "delete_column",
            "Remove a custom column, values and associated bindings.",
            "revision deck_id field_id",
        ),
        (
            "import_excel",
            "Read an XLSX worksheet. Defaults to preview. Specify deck_id for replacement or new_deck=true for a new deck. Use merge=true to keep omitted rows. Use apply=true after reviewing.",
            "revision path deck_id? new_deck? sheet? apply? merge?",
        ),
        (
            "export_excel",
            "Write an XLSX workbook for one deck or the whole game.",
            "revision path deck_id? overwrite?",
        ),
        (
            "list_templates",
            "List templates, use counts and defaults for one face. back defaults to false.",
            "deck_id back?",
        ),
        (
            "get_template",
            "Inspect template and flattened properties of its editable layers in bottom-to-top order.",
            "deck_id template_id back?",
        ),
        (
            "create_template",
            "Create a blank template. Frame uses an RGB array.",
            "revision deck_id name back? decorated? frame?",
        ),
        (
            "duplicate_template",
            "Clone a design within the same face.",
            "revision deck_id template_id name back?",
        ),
        (
            "update_template",
            "Edit name, classic decoration visibility or frame color.",
            "revision deck_id template_id back? name? decorated? frame?",
        ),
        (
            "delete_template",
            "Delete a template and reassign all references to replacement_id.",
            "revision deck_id template_id replacement_id back?",
        ),
        (
            "assign_template",
            "Assign a front or back to the specified cards.",
            "revision deck_id template_id card_ids back?",
        ),
        (
            "layer_schema",
            "Read all accepted layer properties, defaults, coordinates and bindings.",
            "",
        ),
        (
            "add_layer",
            "Append a Text, Image or Shape layer. Inspect layer_schema first.",
            "revision deck_id template_id kind properties back?",
        ),
        (
            "update_layer",
            "Patch layer properties. Index zero is the bottom layer. Use locked=false alone to unlock.",
            "revision deck_id template_id index properties back?",
        ),
        (
            "duplicate_layer",
            "Insert an independent copy above the given layer.",
            "revision deck_id template_id index back?",
        ),
        (
            "reorder_layers",
            "Move the layer at index to final index to.",
            "revision deck_id template_id index to back?",
        ),
        (
            "delete_layer",
            "Remove an unlocked layer.",
            "revision deck_id template_id index back?",
        ),
        (
            "focus_layer",
            "Preview a template and focus one layer in Studio.",
            "revision deck_id template_id index back?",
        ),
        (
            "create_polygon",
            "Append a polygon with 3 to 64 normalized [x,y] points. Use properties.bounds to position.",
            "revision deck_id template_id points properties? back?",
        ),
        (
            "update_points",
            "Convert a shape to a polygon or replace normalized vertices.",
            "revision deck_id template_id index points back?",
        ),
        (
            "list_strokes",
            "List card strokes or normalized image strokes with layer_index on assigned template.",
            "deck_id card_id back? layer_index?",
        ),
        (
            "create_stroke",
            "Draw a line on a card in design units, or on an image with normalized points and width when layer_index is given.",
            "revision deck_id card_id points color width back? layer_index?",
        ),
        (
            "update_stroke",
            "Patch a line by stroke_index.",
            "revision deck_id card_id stroke_index points? color? width? back? layer_index?",
        ),
        (
            "delete_stroke",
            "Remove a line from a card or image.",
            "revision deck_id card_id stroke_index back? layer_index?",
        ),
        (
            "list_assets",
            "List built-in and embedded images with usage counts.",
            "",
        ),
        (
            "import_asset",
            "Embed a PNG, JPEG, GIF or WebP image.",
            "revision path",
        ),
        (
            "replace_asset",
            "Replace all uses of an embedded image, preserving its ID.",
            "revision asset_id path",
        ),
        (
            "delete_asset",
            "Delete an unused embedded image.",
            "revision asset_id",
        ),
        (
            "assign_asset",
            "Set artwork on cards or a named custom image column.",
            "revision deck_id card_ids asset_id field?",
        ),
        (
            "list_fonts",
            "List imported deck fonts and use counts.",
            "deck_id",
        ),
        (
            "import_font",
            "Embed a TTF, OTF, WOFF or WOFF2 in one deck.",
            "revision deck_id path",
        ),
        (
            "delete_font",
            "Remove an unused embedded face.",
            "revision deck_id font_id",
        ),
        (
            "render_card",
            "Return an inline PNG of the selected face at 120 dpi by default. Optional template_id previews a different design.",
            "deck_id card_id back? template_id? dpi?",
        ),
        (
            "render_deck_preview",
            "Return a PNG contact sheet of up to 12 cards, starting at offset. Defaults to six.",
            "deck_id offset? limit? back?",
        ),
        (
            "export_png",
            "Write both faces of all unique cards to a fresh folder. Optional path is an existing subdirectory. DPI 36 to 600.",
            "revision deck_id? path? dpi?",
        ),
        (
            "export_pdf",
            "Write the deck duplex PDF at 300 dpi by default, using deck paper and guides.",
            "revision deck_id path dpi? overwrite?",
        ),
        (
            "validate_project",
            "Check project references, print layout and visible artwork and text on both faces. Omit deck_id for all decks.",
            "deck_id?",
        ),
        (
            "check_text_overflow",
            "Find text overflows on both sides of a deck.",
            "deck_id",
        ),
        (
            "get_deck_statistics",
            "Get totals and physical print layout, including copies, sheets and pages.",
            "deck_id?",
        ),
        (
            "get_selection",
            "Read current deck, card, face and selected layers.",
            "",
        ),
        (
            "show_panel",
            "Open an editor or review panel. visible=false collapses the specified dock.",
            "revision panel visible?",
        ),
        ("get_history", "Get undo and redo depth and save state.", ""),
        (
            "undo",
            "Undo one document step, including manual edits.",
            "revision",
        ),
        ("redo", "Redo one undone document step.", "revision"),
    ] {
        let mut props = serde_json::Map::new();
        let mut required = vec![];
        for arg in args.split_whitespace() {
            let key = arg.trim_end_matches('?');
            if key == arg {
                required.push(key);
            }
            props.insert(key.to_owned(), field(key));
        }
        list.push(json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"additionalProperties":false,"required":required},"annotations":{"readOnlyHint":!args.contains("revision"),"openWorldHint":false,"destructiveHint":name.starts_with("delete")||matches!(name,"open_project"|"create_project"|"replace_asset"|"save_project"|"export_excel"|"export_pdf"|"import_excel"|"undo"|"redo")}}));
    }
    let mut cells = list
        .iter()
        .find(|t| t["name"] == "update_cards")
        .unwrap()
        .clone();
    cells["name"] = json!("update_cells");
    cells["description"] = json!(
        "Batch edit spreadsheet cells. Each cards entry contains a string id plus core values and/or fields keyed by column name."
    );
    list.push(cells);
}

pub(crate) fn validate(call: &crate::Call) -> Result<(), String> {
    static CATALOG: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let spec = CATALOG
        .get_or_init(tools)
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == call.name)
        .ok_or("Unknown tool")?;
    let args = call
        .arguments
        .as_object()
        .ok_or("Expected object arguments")?;
    let schema = &spec["inputSchema"];
    for key in schema["required"].as_array().unwrap() {
        let key = key.as_str().unwrap();
        if !args.contains_key(key) {
            return Err(format!("Missing {key}"));
        }
    }
    for (key, v) in args {
        let prop = &schema["properties"][key];
        let ok = match prop["type"].as_str() {
            Some("integer") => v.as_u64().is_some(),
            Some("string") => v.is_string(),
            Some("boolean") => v.is_boolean(),
            Some("number") => v.is_number(),
            Some("array") => v.is_array(),
            Some("object") => v.is_object(),
            _ => false,
        };
        if !ok || prop["enum"].as_array().is_some_and(|e| !e.contains(v)) {
            return Err(format!("Unknown or invalid argument {key}"));
        }
    }
    Ok(())
}
