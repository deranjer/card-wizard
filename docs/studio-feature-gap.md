# Card Wizard | Docked Studio feature gap

This is a source-level comparison of the Rust Studio, the original Go/Wails app and the Docked Studio prototype. The goal is to finish a game in one workspace, from card design through printed sheets. Equivalent workflows count even when controls have moved. See the [verification notes](studio-verification.md) for tests, measurements and remaining hardware checks.

**Through Phase 5C**, the Rust app covers the planned native project, design, spreadsheet, review and export workflows. The biggest day-to-day gap is managing individual cards inside Studio. The original sheet could remove a row and change a card ID. Studio currently needs MCP for direct deletion and uses the ID cell for selection. The next phases below are recommendations.

Studio writes `.cwstudio` version 5 and reads versions 1–5. Save As preserves a copy for older builds. The numbered feature sections farther down are an inventory, independent of the implementation phases.

## Completed since Phase 4

| Delivery | Available now |
| --- | --- |
| [Codex Desktop and MCP](studio-mcp.md) | Live and headless editing, revision checks, project and selection queries, bulk updates, templates, layers, resources, drawings, previews, validation, workbook and print output. Save explicitly. |
| [5A · Workspace](../studio/src/lib.rs) | Layout menu, panel restore, pinned deck picker, separate navigation and action rows, compact Insert menu and [inspector key/value search](../studio/src/inspector_search.rs) with jumps to controls. |
| [5B · Spreadsheet](../studio/src/sheet.rs) | Frozen header and ID column, full-height ID selection, drag sizing, double-click to fit, Fit all and saved widths. Deck dimensions link to size settings. |
| [5C · Layers](../studio/src/panels.rs) | Hover eye and padlock, persistent hidden and locked indicators, independent row actions, layer count, drag ordering and a right-click ordering menu. |

## Remaining gaps in existing workflows

| Workflow | Evidence and consequence | Recommended decision |
| --- | --- | --- |
| Remove cards | The [original row](../frontend/src/components/spreadsheet/SheetRow.tsx) has a remove action. The [Studio sheet](../studio/src/sheet.rs) and Cards view can add cards but have no direct delete. [MCP](../studio/src/commands.rs) already removes cards and associated image strokes. | Share the deletion operation across the UI and MCP. Allow deletion of the last card while retaining its deck and templates. |
| Change a card ID | The [original grid](../frontend/src/components/SpreadsheetView.tsx) supports ID edits. Studio IDs identify [image strokes](../studio/src/ink.rs), Excel matches and MCP targets. Changing Name leaves the ID intact. | Keep single-click selection. Add an explicit Change ID command, reject blank or duplicate IDs, migrate ink keys on both faces, and flag that old workbooks will still contain the old ID. |
| Reuse a deck | MCP exposes `duplicate_deck` with or without cards. The desktop deck picker creates blank decks. | Offer both choices in the deck picker, preserving dimensions, fonts, columns and designs. Clear card-specific ink on an empty copy. |
| Reference a template externally | The [original style editor](../frontend/src/components/StyleEditor.tsx) allowed editable style IDs. Studio uses stable numeric IDs scoped by face. [Excel](../studio/src/excel.rs) accepts names or #IDs. | Keep stable IDs. Show a copyable reference alongside template names. Consider an optional alias only if an existing workbook requires it. |

## Recommended build order after 5C

These are proposed milestones. The first two support maintaining a multi-deck game like Pathbreakers without round-tripping through Excel for routine edits.

### 5D · Card and deck management

- [ ] Share a card menu between the Cards strip and spreadsheet ID cells. Add insert before/after, duplicate, delete, change ID and move within the deck. Distinguish a new card from increasing Copies for printing.
- [ ] Preserve both face assignments, custom fields, artwork and drawings when duplicating. Assign a unique ID and make the duplicate’s strokes independently editable.
- [ ] Add deck duplication with or without cards, and expose template references. Keep one physical size per deck. Show those dimensions when choosing a destination.
- [ ] Keep the selected card stable by ID when other rows change. On deletion of the selected card, choose the next available row or the empty-deck state. Use one undo step per command and keep MCP revisions in sync.

**Acceptance check.** Duplicate a drawn card, change its ID, move it, delete the original and reopen the project. Verify both faces, artwork and drawings, undo/redo, Excel matching and MCP selection. Remove the last card and add a new one using deck defaults.

### 5E · Spreadsheet editing at scale

- [ ] Add an active cell and range selection, arrow/Tab/Enter navigation, Escape to cancel, and copy/paste of tab-separated blocks from Excel or Google Sheets. Preserve leading zeros and multiline text.
- [ ] Validate counts, IDs, images and front/back references before applying a paste. Report row and column errors, prevent partial writes and undo the whole paste together.
- [ ] Add find, column filters, temporary sorting and a clear view reset. Keep the selected card linked to the canvas. Make permanent reorder explicit because deck order drives numbering and print order.
- [ ] Extend Fill to the selection. Make filtered-out rows and the number of affected cards explicit. Later, consider CSV/TSV files and reviewing several workbook sheets together. Today XLSX imports one sheet at a time.

**Acceptance check.** Filter to one resource tier, paste into visible rows, undo, then clear the filter. Hidden cards, printed order and row-based footers must be unchanged. Reject an invalid reference with no edits.

### 6 · Designer and illustration

- [ ] Start with canvas zoom, pan, fit and keyboard nudging. Review already zooms. The [design canvas](../studio/src/editor.rs) currently fits the available area. Keep handles, snapping, polygon points and brush input aligned at every zoom.
- [ ] Add alignment to the selection and equal distribution, persistent guides, rotation and finer crop positioning. Verify preview, hit testing, PNG and PDF together.
- [ ] Improve illustration with stroke selection, smoothing, brush presets and optional pressure input. Consider gradients and reusable masks after the basic tools.
- [ ] Evaluate conditional visibility and local layer overrides. Today color rules use exact matches and a one-card layout variation requires a separate template. Make the scope clear before edits affect other cards.

### 7 · Assets and data reuse

- [ ] Search and filter the library by name, type, deck usage and unused status. Link usage counts to the actual cards and layers.
- [ ] Add batch relinking and missing-source review. Embedded assets travel with the project, while [source paths](../studio/src/resources.rs) last for the session.
- [ ] Support copying cards or designs between existing decks with a mapping preview for differing dimensions, custom fields, templates and fonts. Preserve original IDs where possible and report conflicts.
- [ ] For repeated workbook updates, offer a merge that keeps omitted cards. The current replacement flow removes them. Assess direct Sheets synchronization separately from the existing Codex workflow.

### 8 · Print and release

- [ ] Add bleed and safe-area previews, configurable gaps and margins, duplex calibration offsets and a test sheet. Today [sheet layout](../studio/src/imposition.rs) chooses spacing automatically on Letter or A4.
- [ ] Batch-export PDFs for selected decks while respecting each deck’s size, paper and quantities. Game-wide PNG export already exists. Extend preflight to flag low effective image resolution and unsafe trim placement.
- [ ] Verify physical size and front/back registration on a real printer. Run the [Windows workflow](../.github/workflows/studio.yml) on a clean hosted runner and repeat packaged-app checks. These checks can start immediately.
- [ ] Consider recent projects, restoring workspace preferences and smaller project storage. Benchmark the current image-heavy case before changing the file format.

**Deferred by choice.** Original `.cwiz` compatibility remains below. Focus Canvas and Proof Wall remain in the [workspace backlog](workspace-backlog.md). The current model supports different sizes across decks. Mixed sizes within a single deck would require separate layout and printing decisions.

## What we can keep

| Area | Working in Rust today |
| --- | --- |
| Workspace | Resizable, collapsible side panels, per-tab bottom heights, fullscreen bottom tabs, canvas-only mode and restore |
| Projects | New, open, save and Save As for Studio JSON, unsaved-change prompts and game undo/redo |
| Navigation | Multiple decks, add and rename decks and cards, switch cards, review thumbnails for either face |
| Templates | Shared fronts and backs, defaults, per-card assignment, blank and duplicate designs, rename and optional classic frame |
| Designer | Add text, images and shapes, select, drag, resize with eight handles, edit numeric bounds, rename, duplicate, delete and reorder layers |
| Data and art | Editable copy counts, front and back selectors, custom text and image columns, built-in scenes, multi-image imports, drag from library, per-card brush strokes |

## 1. Project and deck model

**Studio version 5.** Deck and card IDs persist across saves. Templates use face-specific IDs. Embedded images use IDs independent of their library positions. Name, Effect and Artwork remain built-in fields alongside custom columns.

- [x] Give Studio decks, cards, templates, fields and imported images persistent IDs.
- [x] Remove unused images from the library without reassigning references. Block removal while a card, custom image field or template on either face still references the image.
- [x] Use Save (Ctrl+S) for the current file and Save As (Ctrl+Shift+S) to switch to a copy. Offer Save, Discard and Cancel before replacing a dirty project or quitting.
- [x] Support empty decks and a usable empty canvas. Allow deck deletion with a last-deck guard.
- [x] Store physical width and height per deck, expose standard presets and custom millimeters, and remember Letter/A4 and cut-guide preferences. Derive canvas and thumbnail aspect ratios from the same values.
- [x] Add copy counts, deck-defined text and image fields, per-card values, separate front and back assignments and deck defaults.
- [x] Migrate version 1 Studio saves to version 2. Preserve drawings, embedded images, template assignments and the appearance of existing demo designs.

**Verification.** Run `cargo test --offline` from `studio`. The [native workflow tests](../studio/src/files.rs) use temporary files and the same save and open functions as the desktop app. They bypass the operating system file pickers.

- [x] Reopen two populated decks with different sizes and a third empty deck. Compare duplicate names, counts, shared fronts, different backs, custom fields, paper settings, embedded artwork and drawings on both faces.
- [x] Edit a shared template and one card, save a copy, save a second edit and verify the original file is unchanged.
- [x] Preserve the current document on malformed JSON or an unreadable image. Reject invalid references before replacing a saved file.
- [x] Undo and redo image changes across a save and verify the unsaved indicator follows the saved state.

## 2. Spreadsheet and Excel

**Excel exchange is available from File → Excel and Spreadsheet → Excel.** Export the current deck or all decks to an XLSX workbook. Import one worksheet at a time into a new deck or replace the current deck’s rows. The first nonempty row supplies the headers.

- The review lists new and matched cards, removals and blank templates to create. Matching IDs preserve drawings and unmapped columns. Rows absent from the sheet are removed from the destination deck. Undo restores the previous deck in one step.
- Format ID cells as text in Excel to preserve leading zeroes. Studio accepts text IDs, reads older numeric IDs and can generate missing IDs from a column or row numbers. Duplicate explicit IDs and invalid counts block import.
- Artwork and templates use names or #IDs. Load images in the Library first. New template names create blank designs. Use the original Studio project when you want to keep layouts, embedded images, fonts and drawings.
- Custom image headers use the prefix `[Image] `. The prefix `[Text] ` distinguishes text fields with reserved names. You can override the mappings in the review. Formula cells rely on values cached by the spreadsheet editor.

- [x] Open Spreadsheet → Columns to add, rename, reorder and remove custom fields. Removal shows affected cell and layer counts. Affected text becomes empty static text and affected images revert to card artwork. Undo restores removed values and bindings.
- [x] Show image thumbnails with source paths on hover when linked, or embedded names after reopening.
- [x] Drag header dividers to resize and save widths per deck. Compact mode accepts exact names or #IDs for templates and images. Invalid references revert on blur.
- [x] Import XLSX with worksheet selection, header mapping, generated IDs from a chosen column, count and front/back style mapping. Infer remaining fields and preserve known field types.
- [x] Match styles by ID or name and create missing styles as the original importer does. Show which rows will be replaced before applying an import.
- [x] Export the current deck to XLSX and a whole game as a multi-sheet workbook. Preserve IDs, counts, style assignments, field names and values.

**Check** by importing two sheets, editing a quantity and an image, exporting and reimporting. Compare actual row values and assignments, including blank cells.

## 3. Templates and data binding

Each face has its own templates and ink. Select a template to edit it with sample card data. Changes to the shared design affect linked cards immediately. Use **Assign to card** to change a card's template. In an empty deck, use **Set as default** to choose the design for new cards.

- [x] Choose Frame → Convert to layers to split the classic design into frame, paper, inner border, divider, ornament and dynamic deck/number footer. Existing designs keep the classic renderer until conversion.
- [x] Browse templates independently of card assignments. Deleting a design requires choosing a replacement for linked cards and any deck default. Keep at least one template per face.
- [x] Switch faces without losing the selected card. Allow one common back, several backs or individual assignments.
- [x] Bind each text or image layer to any compatible field or a static value. Allow multiple independent image fields on one card.
- [x] Preview a template with linked or other cards, filter examples by name and adjust bound text and image opacity in the preview. Copy a layer to selected front or back templates in the same deck.

**Check** with two cards sharing a front and using different backs. Change one value, move a shared layer, then fork the front for one card. Verify exactly which cards change after each operation.

## 4. Designer and rendering

**Phase 2 designer.** Select a layer in the designer to edit its appearance. Text alignment positions lines inside the text box. Align to Card moves the whole layer relative to the current card size. The canvas and thumbnails share the same renderer.

- [x] Choose a font, explicit size or automatic sizing, bold, italic, underline, horizontal and vertical alignment, wrapping and optional shrinking. Sizes use a 300-unit card width. Sans and Mono are bundled. Arial, Georgia and Courier New use installed Windows faces when available. Imported faces are embedded per deck. System font presets depend on the installed fonts.
- [x] Fit static and field-bound images with Cover, Contain or Stretch. Position the crop or the contained artwork using horizontal and vertical anchors.
- [x] Use the hexagon preset or choose **Edit points** on a shape. Drag vertices, insert a midpoint after the selected vertex or remove it. Polygons support 3–64 vertices, including concave outlines. Edges cannot cross. Point positions scale with the layer.
- [x] Snap moves, resize handles and polygon vertices to card and layer edges and centers. Cyan guides appear only during the drag. Toggle **Snap** or hold Alt to bypass it.
- [x] Align an element to the left, horizontal center, right, top, vertical center or bottom of the card.
- [x] Share geometry, text layout, clipping and layer order across the editor, thumbnails, large preview, PNGs and print. Exclude selection outlines and handles from output.

**Check** a card with long rules text, a custom font, a transparent logo, a tall illustration and a custom polygon. Compare bounds, line breaks, crops and stacking at multiple output sizes.

## 5. Asset library and fonts

**Images are shared across the project. Fonts belong to individual decks.** Both travel inside the saved project. Local paths are session-only.

- [x] Import multiple PNG, JPEG, GIF or WebP files. GIF uses the first frame. Duplicate names receive a number prefix.
- [x] Use the image menu to replace all uses, reload a source, save a copy to disk or remove an unused image. Reload refreshes all session sources. Failed reads leave the embedded image intact.
- [x] Use Replace after reopening to link a local file. Resolving paths from original Card Wizard archives stays in the compatibility backlog.
- [x] Import TTF, OTF, WOFF and WOFF2 through Library → Fonts. Web fonts decode to OpenType data. Preview and apply a face to a selected text layer. Remove unused faces after changing linked layers.
- [x] Include resource changes in undo, redo and dirty tracking.

**Check** by moving the saved file to another folder without the source artwork, reopening it and replacing a shared image. Verify that every use updates and undo restores it.

## 6. Review, export and print

**Review deck** includes a gallery, proof, print, statistics and preflight. PNG collections use one pair of files per card. PDFs use the specified copy counts. Print PDFs at 100% with long-edge duplex.

- [x] Add a large, zoomable proof of an individual card. Keep click-through to the editor.
- [x] Restore game statistics with deck totals, unique cards, total copies and front/back template counts, including a per-deck breakdown.
- [x] Export fronts and backs to PNG for one deck or the entire game. Use deck-aware names so duplicate card IDs across decks cannot overwrite files.
- [x] Calculate centered Letter/A4 sheets from physical dimensions, spacing and margins. Expand quantities into print slots and report when a card cannot fit.
- [x] Preview paginated sheets with optional cut guides. Mirror back columns for duplex printing and preserve empty slots on incomplete sheets.
- [x] Generate one deck's PDF with interleaved front/back pages matching the preview. Support destination selection, cancellation and actionable failure messages.

**Check** with a deck that fills one sheet plus one extra card. Give the extra card a unique back. Verify its mirrored position, page count, guides and actual printed dimensions at 100% scale. Compare with the original PDF layout tests.

## 7. Help and release readiness

- [x] Restore contextual help for design, data, assets and printing. Update the original copyable card-data prompt to match the supported import format.
- [x] Add Rust migration fixtures, workbook round trips, reference and undo tests, render comparisons and duplex layout tests alongside the existing panel-width regression test.
- [x] Exercise large decks and image-heavy files. Measure snapshot cloning, JSON image storage, thumbnail rendering and export memory before choosing optimizations.
- [x] Add Windows build and test jobs, a portable package and a separate Windows runner for font, save, workbook and export checks. Verify native dialogs locally. See the verification notes for remote execution status.

## Docked Studio prototype details

These are separate from old-app parity. They complete interactions already explored in the mockup.

- [x] Restore the rectangular/arched artwork window choice and direct image import from the selected image inspector.
- [x] Show selected assets and usage counts in the library.
- [x] Make artwork drawing follow the illustration when moved or resized and clip it to the artwork window. Preserve existing freehand marks when migrating.

## Daily editing

- [x] Shift-select multiple layers, move and resize together with snapping, group and ungroup. Lock and hide individual layers.
- [x] Insert independent copies of grouped components from either face within a deck. Keep bindings and omit image strokes specific to the original cards.
- [x] Edit polygon vertices and per-card brush strokes. Adjust existing stroke color and width, remove a stroke or erase it on the canvas.
- [x] Apply conditional text or shape colors using exact matches on Name, Effect or a custom text field.
- [x] Copy an existing cell to an inclusive row range with Spreadsheet → Fill. IDs stay fixed.
- [x] Check both faces for text overflow and missing image fields with Review deck → Preflight. Open a warning to edit its layer.
- [x] Save a separate recovery snapshot each minute when changed. Recover as an unsaved copy from File.

## Backlog — original Card Wizard compatibility

Deferred from Phase 1. Studio continues to use `.cwstudio` and support version 1 Studio saves.

- [ ] Import original `.cwiz` archives and older Card Wizard JSON projects into a new Studio file, leaving the source intact.
- [ ] Preserve card and style IDs, images, fonts and relative asset paths. Validate converted data and report unsupported versions or broken references.
- [ ] Decide whether to support export back to the original app and how to flag Studio features that would be lost.

## Source map

| Question | Rust | Original reference |
| --- | --- | --- |
| What survives a save? | [Model](../studio/src/model.rs), [files](../studio/src/files.rs) | [Game schema](../internal/game/game-v1.schema.json), [archive](../internal/archive), [project](../internal/project) |
| What can I edit? | [Panels](../studio/src/panels.rs), [editor](../studio/src/editor.rs) | [Deck settings and import](../frontend/src/components/DeckDetails.tsx), [sheet](../frontend/src/components/SpreadsheetView.tsx), [styles](../frontend/src/components/StyleEditor.tsx), [properties](../frontend/src/components/BottomControlBar.tsx) |
| What gets rendered? | [Painting](../studio/src/paint.rs) | [Card renderer](../frontend/src/components/CardRender.tsx), [print preview](../frontend/src/components/PrintPreview.tsx), [PDF](../internal/pdf) |
| What leaves the app? | [Production](../studio/src/production.rs), [layout](../studio/src/imposition.rs), [Excel](../studio/src/excel.rs) | [Game actions](../frontend/src/components/GameView.tsx), [file operations](../app.go), [Excel](../internal/xlsx) |
