# Card Wizard Studio

Launch CardWizardStudio.exe on Windows, card-wizard-studio on Linux or Card Wizard Studio.app on macOS. The starter game opens immediately. Choose File → Open Studio and open Wayfarers.cwstudio for a sample with ten printed cards, two different backs and a partially filled second sheet. Press F1 for help.

## Design and data

- Select a card, choose Front or Back and edit a shared template. The status bar reports how many cards use it. Duplicate and assign a template for a one-card variation.
- Shift-click layers to move or resize them together. Use Group in the inspector. Components inserts independent copies of deck groups without copying card-specific ink. Lock protects an individual layer from direct edits. Hidden layers stay out of exports.
- Use Color rule on text or a shape to match a card field exactly. Choose Draw for whole-card marks or clipped illustration strokes. Expand Edit strokes to recolor, resize or remove a line.
- Use Spreadsheet → Columns for fields and Fill to repeat one cell across a row range. Use File → Excel to export one sheet per deck. Review XLSX sheets or import CSV/TSV. Merge by ID keeps omitted cards. Matching IDs retain drawings. Omitted rows are removed when replacing a deck. Workbook references use names or #IDs. Save the Studio project to preserve designs, fonts and artwork.

## Review and production

Review deck → Preflight checks visible text boxes and missing image fields. Click a warning to edit. Proof shows each side in detail. Print sets paper and guides. Save PDF creates a portrait duplex PDF with mirrored back columns. Select 100% or Actual Size and long-edge flipping in the print dialog. Test one sheet on your printer first. Export PNG makes a new folder and saves both faces once per unique card.

In Review → Proof, use Left and Right to navigate and **Both sides** to compare front and back at the same zoom.

### Page setup

In print preview, open **Page setup** for spacing, safe area, edge-extended bleed and back offsets. **Batch PDF** creates separate PDFs for the selected decks. Check low-resolution and trim warnings before printing.

### Calibrate duplex printing

Print Calibration-Letter.pdf or Calibration-A4.pdf at actual size, portrait, long-edge duplex. Measure 100 mm from first tick to last. Hold up to light with the back toward you. Move the back squares toward the front crosses in millimeters. Positive X moves right and positive Y moves down. Regenerate **Calibration PDF** with the corrections and check again.

When checking a long-edge calibration print from the **front**, measure how far the back squares sit from the crosses. Add the observed rightward distance to Back X and subtract the downward distance from Back Y. For example, a back mark 0.5 mm right and 0.3 mm low calls for +0.5 mm X and −0.3 mm Y from zero. Apply the adjustment once, then generate a fresh calibration PDF. Offsets are stored per deck.

## Saving

Ctrl+S saves. Ctrl+Shift+S saves a copy. Ctrl+Z and Ctrl+Y undo and redo. This build writes .cwstudio version 6 and reads versions 1 through 6. Save a copy if you also use older builds. Legacy .cwiz files remain out of scope.

### Autosave and recovery

File → Autosave lets you disable recovery copies or choose an interval from 10 to 3600 seconds. The default is 60 seconds. Settings persist across sessions. Studio keeps a separate recovery copy even for untitled projects. Closing with pending changes offers Save, Discard and Cancel. Recovery copies live under `%LOCALAPPDATA%/CardWizardStudio/Recovery` on Windows or `$XDG_STATE_HOME/CardWizardStudio/Recovery` (normally `~/.local/state/CardWizardStudio/Recovery`) on Linux and macOS. Use File → Recover autosave to open a copy after a crash. Save it to a new project. Saving or discarding clears this session's snapshot. Older crash files can be removed manually after checking your saved copy.

## Developer checks

From the repository root, run `cargo test --locked` and `cargo build --release --locked`. Run package.ps1 with a new destination to create a portable archive. The executable accepts a project path or --smoke-test followed by a new directory for a headless file and output check.

## Live editing with Codex Desktop

Register the packaged server once with the Codex CLI from the extracted folder. On Linux and macOS, use the terminal.

```sh
codex mcp add card-wizard -- "$PWD/card-wizard-mcp"
codex mcp get card-wizard
```

On Windows, use PowerShell.

```powershell
codex mcp add card-wizard -- (Resolve-Path ./card-wizard-mcp.exe).Path
codex mcp get card-wizard
```

Open this build of Studio and choose File → Enable MCP live editing. The MCP live badge shows which window is connected. Start a new Codex conversation and ask it to call get_project. Restart Desktop if it still lists an older tool catalog. Use the same user account for both processes. Only one window can be live at once.

Try “Use Card Wizard to copy the Places designs into a new Relics deck. Add a Rarity column and three cards. Render a contact sheet and check for overflow. Leave the project unsaved.”

### File access

File → MCP file folder lets you choose an existing exchange directory. The default is %LOCALAPPDATA%/CardWizardStudio/Exchange on Windows. get_project returns the active directory. Supply paths relative to it and create any nested directories beforehand. Use a dedicated folder containing only files you want to share. The server rejects parent traversal, absolute paths and unexpected file types. Save and export require overwrite=true to replace an existing file. PNG exports create a new subfolder.

Opening or creating a project through MCP requires a clean document and keeps the live connection. Switching documents through the GUI disconnects. Desktop recovery still applies to unsaved live edits. Save explicitly before switching. The headless server starts with an empty project, keeps state for the life of the stdio process and has no autosave. Save before the process exits.

To run separately without a window, use card-wizard-mcp.exe --headless FOLDER with an existing folder. Use a separate MCP registration name if you want both modes. Never point independent writers at the same output file.

### Workflow

1. Call get_project first. Pass the latest revision with edits, navigation and exports. If a conflict occurs, read the project and recheck your targets. One successful document edit is one undo step. Undo and redo include manual edits.
2. Discover deck IDs and custom fields. Card IDs are strings. Image, field and template IDs are numbers. Front and back template IDs are independent. Omit back for the front. Batch up to 200 cards per call. Excel imports preview first by default. Use apply=true to commit the worksheet after checking removals.
3. Inspect layer_schema and get_template before editing. Layer indexes start at zero at the bottom of the stack. Read again after insertion, reordering or deletion. Bounds use a 300-unit design width. Layer properties are flattened and style changes merge into the existing style. Change a locked layer by unlocking it in a separate call. A blank deck starts with blank layouts. Use create_deck with copy_from to inherit designs without rows.
4. Use render_card or render_deck_preview to get inline PNGs. Validate both faces before export. The editor can focus a layer or show a panel. Headless sessions reject these two window-only commands.
5. The live connection uses a random per-session token on loopback. Other processes running under your account can potentially access the token, control Studio and read or write supported files in the exchange directory. Click MCP live to disconnect when finished. Remove the registration with codex mcp remove card-wizard before moving or deleting the executable.

## Workspace navigation

Use **Layout** to show or hide Project, Inspector and the bottom panel. The expand icon beside Layout switches to canvas only and restores your last panel combination. The bottom panel has its own expand and collapse buttons. Use the deck selector above Layers or in the expanded bottom panel to switch decks or add a deck.

The Inspector searches the current selection. Try a property name, a value or a combination such as `resource bronze`. Matching ignores case. Click a result or press Enter for the first match to jump to the corresponding field or section. Escape clears the focused search.

### Spreadsheet and card dimensions

Click the dimensions beside **Deck** or in the status bar to open **Card size (mm)**. Width and height apply to every card in that deck. Use separate decks for different sizes.

Drag a header divider to resize the column on its left, or double-click to fit its header and all rows. **Fit all** measures the active deck in the current density. Widths are saved with the project and capped at 650 points. Hover over a clipped text value to read it. Use **Columns → Reset widths** to return to defaults. The header and ID column stay visible while you scroll. Click an ID to select its card.

### Layers

Hover a layer row to reveal the eye and padlock. Hidden and locked layers keep their status icons visible. Click the crossed-out eye to show a layer or the closed padlock to unlock it. These controls affect the shared template and preserve your current selection.

Drag a layer name to reorder it, or right-click for **Bring to front**, **Bring forward**, **Send backward** and **Send to back**. Locked layers cannot be dragged. Shift-click names to select multiple editable layers.

## Editing a game

- Right-click a thumbnail or spreadsheet ID to insert, duplicate, move, rename an ID, copy to another deck or delete. **Copies** changes print quantity. Update external spreadsheets after changing IDs. The deck picker can duplicate a design with or without its cards.
- Click a column heading to sort the view or right-click to filter. **Reset view** restores deck order. Use **Range** to drag a rectangle or Shift+arrow to extend it. Tab and Enter move the active cell. F2 edits, Escape cancels. Copy and paste tab-separated blocks within visible rows. Fill down uses the top row. Undo reverts a block together.
- Scroll to zoom and middle-drag or Space-drag to pan. Open the percentage menu to fit and add guides. Nudge with arrow keys. Shift-click layers for alignment or distribution. Check the scope before changing a shared layer. A card override can change visibility, color or opacity for one card.
- Filter Library items and open their usage counts to find references. Relink by filename after moving sources. Review mappings when copying a card or a design to a deck of another size.

In Library → Images, use Previous and Next next to the tabs or scroll over the image grid. The count follows the active search and filters. Click the expand icon for a full-screen grid.

## Inspector pickers

Open a source, rule, font, template or artwork picker and type a field name, category or value. Use Up and Down to move, Enter to apply or Escape to cancel. Values reflect the current card. Hover over clipped entries to read them in full. **Edit card value** jumps to the linked field. Changes to a shared template's source affect all linked cards.

## Version and release checks

The top bar and window title show the Studio application version. The project schema has its own version. Click the version for **Check for updates**, a link to releases and the automatic startup check setting. On startup the GUI checks the public GitHub releases API if the last successful check was at least a day ago. This sends no document content. A newer stable `studio-vX.Y.Z` release needs a matching package for this machine before Studio advertises it. Download and install updates manually.

Windows packages contain CardWizardStudio.exe. Linux x86_64 packages contain card-wizard-studio. Mac packages contain Card Wizard Studio.app for Apple silicon or Intel. The macOS builds use an ad hoc signature for testing and do not have Developer ID notarization. The standalone card-wizard-mcp executable is included alongside the GUI. Workspace settings and the default Exchange folder use CardWizardStudio under LocalAppData on Windows, ~/Library/Application Support on macOS or XDG_DATA_HOME (default ~/.local/share) on Linux.
