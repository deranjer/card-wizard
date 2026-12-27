# Card Wizard Studio

Design cards, manage decks, import spreadsheets and export print-ready PDFs in a native Rust desktop app.

[Download Studio](https://github.com/deranjer/card-wizard/releases/latest) · [Documentation](https://deranjer.github.io/card-wizard/) · [First deck](docs/getting-started.md)

Studio opens `.cwstudio` projects. Keep the [legacy app](https://github.com/deranjer/card-wizard/releases/tag/v0.6.0) for `.cwiz` files.

## Run from source

Install stable Rust and run these commands from the repository root.

```sh
cargo run --locked
```

On Ubuntu, install the native development libraries with `sudo apt install libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev libxi-dev libxrandr-dev libxcursor-dev`.

Studio opens a starter game. Press **F1** for help or use **File → Open Studio** to open a `.cwstudio` project. Under **File → Autosave**, choose how often Studio backs up unsaved work. Use **Ctrl+S** to save the project itself.

## Development

Run the following checks from the repository root.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

See the [Studio guide](docs/studio.md), [MCP setup](docs/studio-mcp.md), [verification notes](docs/studio-verification.md) and [release process](docs/studio-releases.md).

## Documentation

The Fumadocs site builds from the Markdown in `docs/`, this README and TESTING.md. The desktop archives also ship `docs/studio.md` as their offline guide. Use Node 24 and run `cd website`, `npm ci` and `npm run dev`. Open http://localhost:3000/card-wizard/ and restart after editing the source Markdown. Run `npm run build` to export the site to `website/out/`. The Documentation workflow publishes changes on main to GitHub Pages.

### Illustrated guides

Capture the Wayfarers sample in a 1440 × 960 Studio window. Save the original PNG in `website/public/screenshots/`. Define the visible region, highlight rectangles, numbered badges and captions in `website/app/screenshot.tsx` at half the capture coordinates. Register the guide heading in `website/prepare-docs.mjs`. Screenshots and overlays ship only on the website.

Keep browser destinations in `src/guides.rs`. The documentation build checks those paths and section anchors against the static export. F1 opens the built-in text help without launching a browser.
