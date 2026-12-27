## A change affected several cards

Press **Ctrl+Z** to reverse the edit. Select the layer and check the shared template count in the Inspector. Use **Card data** for one card’s values or [duplicate the design](templates.md) to change its layout independently.

## A title is clipped or an illustration is blank

Open **Review deck → Preflight** and select a warning. For long text, check the source value, box width and **Shrink to fit**. For a blank image field, check that the current card has an [artwork assignment](artwork.md). A hidden layer stays out of exports.

## A spreadsheet import would remove cards

Cancel the import and save a project copy. Compare IDs in the worksheet with the deck. Merge by ID keeps omitted cards. Replacing a deck removes omitted rows. Review removals before applying either operation.

## The printed faces do not line up

Print a single sheet at **Actual Size** with portrait orientation and long-edge flipping. Check the 100 mm scale before adjusting offsets. If the ruler is accurate but the backs are shifted, follow [duplex calibration](studio.md#calibrate-duplex-printing).

## Studio closed before I saved

Use **File → Recover autosave**, inspect the snapshot and save it under a new name. Check [recovery settings](studio.md#autosave-and-recovery) for the interval and storage location. Legacy .cwiz files require the [previous app](https://github.com/deranjer/card-wizard/releases/tag/v0.6.0).

## Codex cannot see the current game

Verify the **MCP live** badge in the intended window. Switching projects through the desktop interface ends the live connection. Re-enable it, then ask Codex to call `get_project`. Check [live editing setup](studio.md#live-editing-with-codex-desktop) if the tool is missing.
