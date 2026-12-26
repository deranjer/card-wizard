# Studio releases

The [Studio package workflow](../.github/workflows/studio.yml) builds and tests review branches without publishing. The [release workflow](../.github/workflows/studio-release.yml) runs only for Studio changes on main. Keep the legacy Wails tags such as `v0.5.1` separate from Studio tags such as `studio-v0.2.0`. The legacy workflow ignores Studio-only pushes.

1. Use Conventional Commits such as `feat(studio): compare both card faces` and `fix(studio): restore zoom`. Retain the feature prefix when squash merging the initial Studio branch. The [manifest](../.release-please-manifest.json) uses the original Cargo version 0.1.0 as the baseline. The first feature release is 0.2.0. Studio application and project format versions are independent.
2. On main, all four packages must build and pass unpacked smoke tests before Release Please runs. The [Rust strategy](https://github.com/googleapis/release-please/blob/main/src/strategies/rust.ts) maintains a release PR with version and changelog changes. Verify Cargo.toml and Cargo.lock. Enable Actions permission to create PRs in the repository. With the default GitHub token, bot-created PRs do not automatically start other workflows. Run a manual package check on the release branch if required by branch protection, or use a scoped GitHub App. See the [Release Please Action](https://github.com/googleapis/release-please-action).
3. Merging the release PR authorizes publication. The main workflow builds the merged commit, then Release Please creates a draft. The workflow checks the version and commit, attaches the four tested archives and SHA256SUMS.txt, and publishes after all uploads succeed. A failed upload leaves a draft. Inspect its target commit and assets before recovering. If a release was already created, rerunning Release Please may not re-emit release outputs. Never publish archives from another commit.
4. Studio reads the most recent 100 GitHub releases on startup if a day has passed since the last successful check. It offers the highest stable Studio version with an uploaded, nonempty package for this machine. Download and installation are manual.

## Archive contract

| Target | Release asset |
| --- | --- |
| Windows x64 | CardWizardStudio-windows-x86_64.zip |
| Linux x64 | CardWizardStudio-linux-x86_64.tar.gz |
| macOS Apple silicon | CardWizardStudio-macos-aarch64.zip |
| macOS Intel | CardWizardStudio-macos-x86_64.zip |

The Linux archive requires a compatible desktop and system graphics libraries. Test on the oldest supported distribution. For public Mac distribution, sign the app and companion executable with Developer ID, notarize and staple before archiving and testing. Current ad hoc builds are intended for verification. No Apple credentials are required for a local Windows build.
