# Testing Card Wizard Studio

From the repository root, run `cargo test --locked`. The live editing test needs a local socket. See [Studio verification](docs/studio-verification.md) for release checks, proofs and benchmarks.

## Autosave and closing

1. Run `cargo run --locked`. Under **File → Autosave**, enable recovery copies and set the interval to 10 seconds.
2. Move a layer in the starter game. Wait for a recovery file in the [recovery folder](docs/studio.md#saving). The project should still show unsaved changes.
3. Close the window. Choose **Cancel** and verify that the edit and recovery copy remain. Close again and choose **Discard**. The window should close and remove this session's copy.
4. Reopen Studio and verify that the interval persisted. Disable autosave, edit the starter game and wait past the interval. No new recovery file should appear.
5. Close and choose **Save**. Cancel the file picker and verify that Studio stays open. Repeat with a fresh destination, then reopen the saved file and check the edit.
6. Restore the original autosave settings.
