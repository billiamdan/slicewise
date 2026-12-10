## 1. Advisories in CI and releases

- [x] 1.1 `ci.yml`: `supply-chain` runs `cargo deny check bans licenses sources` and the notices check, each even when the other failed; a new `advisories` job runs `cargo deny check advisories`, with `continue-on-error` and a warning annotation on pull requests only — actionlint passes; on this change's pull request (#23), opened while `main` still had the serde_json advisories, cargo deny failed and the Advisories job passed with the warning "Security advisory or yanked crate"
- [x] 1.2 `release.yml`: the `verify` job runs `cargo deny check` before anything is built — actionlint passes; runs at the next tag

## 2. Dependencies workflow

- [x] 2.1 `.github/workflows/dependencies.yml`: daily `advisories` job; `update` job (weekly, on demand, or after a failed `advisories`) with a read-only token runs `cargo update --verbose` and `cargo xtask notices` and uploads `Cargo.lock`, `THIRD-PARTY-NOTICES.txt` and the pull request text — actionlint (with shellcheck) passes; the update step's script, run on a copy of `main` on macOS, updated 96 crates, added 5 and removed 8 (serde_json 1.0.157, pin-project-lite 0.2.19, the three `defmt` crates gone), and the result passes `cargo deny --all-features check` and `cargo xtask notices --check`
- [x] 2.2 The pull request text lists the crates updated, added and removed and, for direct dependencies, the newer versions that need a change to `Cargo.toml` — the same run listed `egui 0.37.0 → 0.38.0` (and eframe, egui_extras, egui_kittest, epaint_default_fonts), `hayro 0.9.0 → 0.10.0` and `walkdir 2.5.1 → 3.0.0`, and not `parlance`, an indirect dependency held back by its Rust version
- [ ] 2.3 `pull-request` job with a GitHub App token commits only the two files on `deps/cargo-update`, force-pushes, and opens or updates the pull request; without the App it fails with the setup steps — implemented, actionlint passes; not run: needs the App (3.1) and the workflow on `main`
- [x] 2.4 The `update` job leaves the working tree unchanged and skips the `pull-request` job when nothing is out of date — the script, run again on the updated copy, wrote `changed=false`, changed no file and still listed the breaking updates

## 3. Setup and documentation

- [ ] 3.1 GitHub App with contents and pull requests read and write, installed on the repository; `DEPENDENCIES_APP_CLIENT_ID` variable and `DEPENDENCIES_APP_PRIVATE_KEY` secret — the maintainer's to do in the GitHub settings
- [x] 3.2 `dependabot.yml` keeps the GitHub Actions entry only, with a comment saying where Cargo updates come from — Dependabot validates it on the next push to `main`
- [x] 3.3 CONTRIBUTING.md ("Dependencies") and README.md describe the weekly update pull request, the advisory warning on pull requests and the App setup
- [ ] 3.4 First run: the Dependencies workflow, run by hand, opens `deps/cargo-update` and CI starts on it — needs 3.1 and the merge to `main`
