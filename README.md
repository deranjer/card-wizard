# Card Wizard Studio

Design cards, manage decks, import spreadsheets and export print-ready PDFs in a native Rust desktop app.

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
