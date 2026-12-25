# Studio release verification

The portable Windows x64 build includes CardWizardStudio.exe, the Wayfarers project and workbook, a [quick start](../studio/README.md) and license notices. Run [package.ps1](../studio/package.ps1) from studio with a new destination after fetching locked dependencies.

## Local results

- Through Phase 5C, debug and release each passed 58 regular tests with MCP enabled (56 library, one server and one integration test). Coverage includes inspector search and jump behavior, panel restoration, deck-size navigation, divider auto-fit, frozen IDs and headers, and layer selection, visibility, locking and ordering. The proof generator and performance benchmark are opt-in checks. Formatting and Clippy with warnings denied passed.
- The [integrated workflow](../studio/src/workflow.rs) imports a web font and artwork, draws on the image, updates two decks via workbook sheets, undoes and redoes an import, reopens the native project and checks actual rendered pixels and print quantities. Other tests cover invalid files, migration, grouped edits, rules, preflight, autosave recovery, snapping, polygon editing, panel sizing, cancellation and duplex slots.
- Phase 5C packaging and release proof generation passed locally. Earlier packaged-app checks follow.
- Extracted the ZIP into a fresh temporary directory. The executable ran its headless smoke test outside the checkout. It embedded a bundled face, saved and reopened a project, compared the first worksheet against its source deck, produced a Letter PDF and decoded the front and back PNGs at 150 dpi.
- Opened Wayfarers.cwstudio in the packaged desktop app with the native Windows picker. Checked gallery and preflight on Places, with six cards and zero warnings. Print preview showed ten copies on two sheets. The last Frostlake card appeared at top left with its special red back at top right. Exported from Save PDF through the Windows Save As dialog. The file matched the automated A4 proof byte for byte.
- Poppler reported four pages for each paper size. Letter measured 612 × 792 points and A4 measured 595.276 × 841.89 points. Both files have 20 card placements of 180 × 252 points each, equivalent to 63.5 × 88.9 mm. The game produced 26 PNGs at 750 × 1050 pixels, 300 dpi, and an XLSX with three sheets.
- Physical printer registration and scaling were not tested. The [CI workflow](../.github/workflows/studio.yml) includes a fresh runner with only the archive. The remote workflow has not been run. Interactive dialogs are checked on the local desktop.

## Performance sample

One Windows release run used 2,000 cards referencing 24 different 512 × 512 JPEGs. The PDF timing uses a 24-card subset. Timings vary with the machine and artwork.

| Measurement | Result |
| --- | ---: |
| Document snapshot, average over 50 | 0.152 ms |
| Review layout and tessellation, average over 20 frames | 1.09 ms |
| Save / reopen | 76 ms / 162 ms |
| Embedded image bytes / JSON project bytes | 7,893,731 / 28,942,805 |
| PDF, 48 sides at 300 dpi | 1.70 s |
| Peak working set of the test process | 97.8 MiB |

The JSON format expands raw image bytes into integer lists. This remains a storage cost on image-heavy games. The frame measurement excludes GPU presentation.

## Reproduce in PowerShell

Run in studio with fresh output paths.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo test --release --locked measure_project -- --ignored --nocapture
$env:STUDIO_PROOFS = '../output/NewProofs'
cargo test --release --locked produce_proofs -- --ignored --nocapture
./package.ps1 -Destination ../output/NewStudio
Expand-Archive ../output/NewStudio.zip -DestinationPath ../output/Unpacked
& ../output/Unpacked/CardWizardStudio.exe --smoke-test ../output/Smoke | Out-Null
Get-Content ../output/Smoke/passed.txt
```


## Live editing and headless MCP

The CardWizard-MCP package bundles the GUI, stdio server, quick start and example files. See the [setup instructions](../studio/README.md#live-editing-with-codex-desktop) and [tool reference](studio-mcp.md). The registration points to the executable on disk. Keep it in place or register a replacement after moving the package.

Codex 0.177.0 discovered 63 tools through mcpServerStatus/list. In a local ephemeral app-server thread, get_project and list_cards returned the new GUI demo. update_layer changed the shared Landmark title to red and underlined. focus_layer selected it in the inspector and show_panel opened the spreadsheet. The GUI, 300 × 420 PNG and 736 × 680 four-card contact sheet reflected the same change. Night Spire used another template and retained its original title style. Preflight returned no text overflows. MCP undo restored the title and a clean document. A separate earlier test confirmed native Undo after a remote card edit. The app-server tests used the local registered server. A pre-existing conversation may retain an older tool list.

The [stdio integration test](../studio/tests/mcp.rs) exercises every advertised command against a temporary project. It checks successful headless document operations and verifies that the two window-only commands return errors in headless mode. It checks PNG decoding, converted fonts, asset uses, drawing, valid references, Excel import preview and commit, PDF generation, project reopening, stale edits, locked layers, path traversal and overwrite protection. It runs with cargo test --locked. The release ZIP also passed a separate headless run opening the bundled project, rendering a preview, checking statistics and exporting PDF from a temporary folder.
