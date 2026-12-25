# Card Wizard MCP tools

Use [Studio setup](../studio/README.md#live-editing-with-codex-desktop) for installation and file access. The packaged server runs over stdio. The default mode forwards calls to the window displaying MCP live. Start it with --headless and an existing folder to edit a separate in-memory document.

Call get_project before edits. Use the returned revision for writes and use new revisions from successful results. Re-read after any conflict. Numbers identify decks, assets, fonts and templates. Card IDs are strings. Templates have independent front and back IDs. Layers and strokes use zero-based indexes. Index zero is the bottom layer. The layer_schema tool provides the current enum names, defaults and binding examples.

MCP image results contain metadata and a PNG image block. Text results contain JSON. An isError result reports a failure. The request size limit is 1 MiB. Live calls wait up to 50 seconds for a response. If a long export times out, inspect the exchange folder before retrying. Output workers use a snapshot and may still finish. PNG exports use unique folders. The GUI and headless process hold separate histories.

## Example design workflow

1. Read get_project and list_cards. Use create_deck with copy_from to reuse a design or choose a blank deck for a new layout.
2. Read layer_schema and get_template. For a headline, use add_layer with kind Text and the following properties.

```json
{
  "name": "Title",
  "bounds": [18, 25, 264, 42],
  "field": "Name",
  "color": [40, 32, 68],
  "style": {"size": 24, "shrink": true, "horizontal": "Center"}
}
```

3. Call render_card with a card ID and optional template override. Use assign_template to apply a design to specific cards. Inspect other cards in render_deck_preview.
4. Run validate_project, check the issues and layout entries for each deck and save_project. The valid flag reports structural integrity. Use export_pdf for printable sheets or export_png for paired images.

## Catalog

A trailing question mark marks optional arguments. The server provides types, enum values and constraints through tools/list.

| Tool | Arguments | Purpose |
| --- | --- | --- |
| add_cards | cards, deck_id, revision | Append up to 200 cards as one undo step. Optional string IDs must be unique. Missing values use deck defaults. |
| add_column | deck_id, image?, name, revision | Add a text or image column. |
| add_layer | back?, deck_id, kind, properties, revision, template_id | Append a Text, Image or Shape layer. Inspect layer_schema first. |
| assign_asset | asset_id, card_ids, deck_id, field?, revision | Set artwork on cards or a named custom image column. |
| assign_template | back?, card_ids, deck_id, revision, template_id | Assign a front or back to the specified cards. |
| change_card_id | deck_id, card_id, new_id, revision | Migrate image drawings and change the unique ID. Update external workbooks separately. |
| check_text_overflow | deck_id | Find text overflows on both sides of a deck. |
| create_deck | copy_from?, name, revision | Add a deck with blank templates. Optionally copy designs and columns from another deck, without cards or drawings. |
| create_polygon | back?, deck_id, points, properties?, revision, template_id | Append a polygon with 3 to 64 normalized [x,y] points. Use properties.bounds to position. |
| create_project | name, revision | Start an empty unsaved project. Save changes before switching. |
| create_stroke | back?, card_id, color, deck_id, layer_index?, points, revision, width | Draw a line on a card in design units, or on an image with normalized points and width when layer_index is given. |
| create_template | back?, deck_id, decorated?, frame?, name, revision | Create a blank template. Frame uses an RGB array. |
| delete_asset | asset_id, revision | Delete an unused embedded image. |
| delete_cards | card_ids, deck_id, revision | Remove cards and their anchored ink by string ID in one step. |
| delete_column | deck_id, field_id, revision | Remove a custom column, values and associated bindings. |
| delete_deck | deck_id, revision | Delete a deck including its cards. Keep at least one deck. |
| delete_font | deck_id, font_id, revision | Remove an unused embedded face. |
| delete_layer | back?, deck_id, index, revision, template_id | Remove an unlocked layer. |
| delete_stroke | back?, card_id, deck_id, layer_index?, revision, stroke_index | Remove a line from a card or image. |
| delete_template | back?, deck_id, replacement_id, revision, template_id | Delete a template and reassign all references to replacement_id. |
| duplicate_card | deck_id, card_id, revision | Insert a copy with an independent ID and drawings. |
| duplicate_deck | copy_cards?, deck_id, name, revision | Copy deck settings, templates, fonts and columns. Includes cards unless copy_cards is false. |
| duplicate_layer | back?, deck_id, index, revision, template_id | Insert an independent copy above the given layer. |
| duplicate_template | back?, deck_id, name, revision, template_id | Clone a design within the same face. |
| export_excel | deck_id?, overwrite?, path, revision | Write an XLSX workbook for one deck or the whole game. |
| export_pdf | deck_id, dpi?, overwrite?, path, revision | Write the deck duplex PDF at 300 dpi by default, using deck paper and guides. |
| export_png | deck_id?, dpi?, path?, revision | Write both faces of all unique cards to a fresh folder. Optional path is an existing subdirectory. DPI 36 to 600. |
| focus_layer | back?, deck_id, index, revision, template_id | Preview a template and focus one layer in Studio. |
| get_deck_statistics | deck_id? | Get totals and physical print layout, including copies, sheets and pages. |
| get_history | — | Get undo and redo depth and save state. |
| get_project | — | Read the live Studio project, selection, revision, deck IDs, columns, template IDs and asset IDs. Start here. |
| get_selection | — | Read current deck, card, face and selected layers. |
| get_template | back?, deck_id, template_id | Inspect template and flattened properties of its editable layers in bottom-to-top order. |
| import_asset | path, revision | Embed a PNG, JPEG, GIF or WebP image. |
| import_excel | apply?, deck_id?, merge?, new_deck?, path, revision, sheet? | Read an XLSX worksheet. Defaults to preview. Specify deck_id and merge=true to keep omitted rows, deck_id alone for replacement or new_deck=true for a new deck. Use apply=true after reviewing. |
| import_font | deck_id, path, revision | Embed a TTF, OTF, WOFF or WOFF2 in one deck. |
| layer_schema | — | Read all accepted layer properties, defaults, coordinates and bindings. |
| list_assets | — | List built-in and embedded images with usage counts. |
| list_cards | deck_id, limit?, offset? | Read rows by stable deck ID. Offset starts at zero. |
| list_columns | deck_id | Inspect built-in and custom columns. |
| list_decks | — | List decks, physical sizes, defaults, paper and counts. |
| list_fonts | deck_id | List imported deck fonts and use counts. |
| list_strokes | back?, card_id, deck_id, layer_index? | List card strokes or normalized image strokes with layer_index on assigned template. |
| list_templates | back?, deck_id | List templates, use counts and defaults for one face. back defaults to false. |
| move_card | deck_id, card_id, to, revision | Move to a zero-based print position. |
| open_project | path, revision | Open a .cwstudio file. Refuses to replace unsaved changes. |
| redo | revision | Redo one undone document step. |
| rename_deck | deck_id, name, revision | Rename a deck. |
| rename_project | name, revision | Set the game name. |
| render_card | back?, card_id, deck_id, dpi?, template_id? | Return an inline PNG of the selected face at 120 dpi by default. Optional template_id previews a different design. |
| render_deck_preview | back?, deck_id, limit?, offset? | Return a PNG contact sheet of up to 12 cards, starting at offset. Defaults to six. |
| reorder_layers | back?, deck_id, index, revision, template_id, to | Move the layer at index to final index to. |
| replace_asset | asset_id, path, revision | Replace all uses of an embedded image, preserving its ID. |
| save_project | overwrite?, path, revision | Save to a .cwstudio file. Set overwrite explicitly for an existing file. |
| select_card | back?, card_id, deck_id, revision | Show a card in the live designer without editing the document. |
| show_panel | panel, revision, visible? | Open an editor or review panel. visible=false collapses the specified dock. |
| undo | revision | Undo one document step, including manual edits. |
| update_cards | cards, deck_id, revision | Patch rows by string ID in one undo step. Omitted fields stay unchanged. Changes remain unsaved. |
| update_cells | cards, deck_id, revision | Batch edit spreadsheet cells. Each cards entry contains a string id plus core values and/or fields keyed by column name. |
| update_column | deck_id, field_id, name?, revision, to? | Rename or move a custom column. to is a zero-based custom column index. |
| update_deck | cut_guides?, deck_id, default_back?, default_front?, name?, paper?, revision, size_mm? | Change deck settings. size_mm is [width,height] and rescales layouts. |
| update_layer | back?, deck_id, index, properties, revision, template_id | Patch layer properties. Index zero is the bottom layer. Use locked=false alone to unlock. |
| update_points | back?, deck_id, index, points, revision, template_id | Convert a shape to a polygon or replace normalized vertices. |
| update_stroke | back?, card_id, color?, deck_id, layer_index?, points?, revision, stroke_index, width? | Patch a line by stroke_index. |
| update_template | back?, deck_id, decorated?, frame?, name?, revision, template_id | Edit name, classic decoration visibility or frame color. |
| validate_project | deck_id? | Check project references, print layout and visible artwork and text on both faces. Omit deck_id for all decks. |
