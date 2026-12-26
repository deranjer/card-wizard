# Studio releases

The [Studio package workflow](../.github/workflows/studio.yml) builds and tests pull requests targeting main. Use the manual run option to test a branch before opening a PR. The [release workflow](../.github/workflows/studio-release.yml) runs only for Studio changes on main. Studio tags use the form `studio-v0.2.0`.

1. Use Conventional Commits such as `feat(studio): compare both card faces` and `fix(studio): restore zoom`. Retain the commit type when squash merging. The [manifest](../.release-please-manifest.json) uses the original Cargo version 0.1.0 as the baseline. The first feature release is 0.2.0. Studio application and project format versions are independent.
2. On main, all four packages must build and pass unpacked smoke tests before Release Please runs. The [Rust strategy](https://github.com/googleapis/release-please/blob/main/src/strategies/rust.ts) maintains a release PR with version and changelog changes. Check the root Cargo.toml, Cargo.lock, CHANGELOG.md and the `.` entry in the release manifest. Enable Actions permission to create PRs in the repository. If GitHub requests approval for a bot-created PR, review its changes and approve its workflow runs. You can also start Studio packages manually on the release branch. See the [Release Please Action](https://github.com/googleapis/release-please-action).
3. Merging the release PR authorizes publication. The main workflow builds the merged commit, then Release Please creates a draft. The workflow checks the version and commit, attaches the four tested archives and SHA256SUMS.txt, and marks Studio as the latest release after all uploads succeed. A failed upload leaves a draft. Inspect its target commit and assets before recovering. If a release was already created, rerunning Release Please may not re-emit release outputs. Never publish archives from another commit.
4. Studio reads the most recent 100 GitHub releases on startup if a day has passed since the last successful check. It offers the highest stable Studio version with an uploaded, nonempty package for this machine. Download and installation are manual.

## Archive contract

| Target | Release asset |
| --- | --- |
| Windows x64 | CardWizardStudio-windows-x86_64.zip |
| Linux x64 | CardWizardStudio-linux-x86_64.tar.gz |
| macOS Apple silicon | CardWizardStudio-macos-aarch64.zip |
| macOS Intel | CardWizardStudio-macos-x86_64.zip |

The Linux archive requires a compatible desktop and system graphics libraries. Test on the oldest supported distribution. For public Mac distribution, sign the app and companion executable with Developer ID, notarize and staple before archiving and testing. Current ad hoc builds are intended for verification. No Apple credentials are required for a local Windows build.
