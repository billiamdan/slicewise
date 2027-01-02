# Contributing to Slicewise

Thank you for helping. Slicewise is a viewer for the scans hospitals give to patients; its
users are patients, relatives and students. It is **not a medical device** and must never
present anything as diagnostic.

## Ground rules

- **No real patient data, ever** — not in the repository, not in issues, not in tests, not
  in screenshots. Tests use the synthetic, PHI-free fixtures of `crates/testkit`
  (`cargo xtask fixtures <folder>` writes a synthetic disc). `.gitignore` blocks `DICOMDIR`
  and `*.dcm`.
- **No network access.** The application must not open a network connection or gain an
  HTTP or other network client; `cargo deny check` fails for the common client crates
  (`deny.toml`), and reviewers look for the rest.
- **Nothing derived from patient data on disk** unless the user explicitly exports it, and
  no patient names, IDs or birth dates in logs above debug level or in crash reports.
- **No `unsafe` code** (`unsafe_code = "forbid"` in the workspace lints).
- **Every user-visible string goes through `slicewise_i18n::tr!`** (`tr_n!`, `tr_ctx!`),
  and is translated in `crates/i18n/locales/{de,es,fr,ru}.po`: run `cargo xtask i18n`
  after changing interface text, then fill in the new entries. The translations are
  machine-made and not yet reviewed by native speakers; improvements from native speakers
  are very welcome.

## Getting started

Install [rustup](https://rustup.rs); the pinned toolchain installs itself. The release
packages decode JPEG-LS with CharLS, a C++ library, which needs **CMake** and a C++
compiler (Xcode command-line tools, Visual Studio Build Tools, or `build-essential`).

```bash
cargo run -p slicewise                 # run the app (debug build, without JPEG-LS)
cargo test --workspace                # tests without CMake
cargo xtask ci                        # what CI checks: fmt, clippy and tests with JPEG-LS, notices
cargo deny check                      # licences, advisories, banned crates
```

On Linux, install the windowing development packages listed in the README.

## Changes

Work is planned as [OpenSpec](https://github.com/Fission-AI/OpenSpec) changes in
`openspec/changes/`: a proposal, a design with the alternatives considered, delta specs
with scenarios, and tasks that can each be verified by a test, a command or a visible
result. Run `openspec validate --all --strict` before opening a pull request. Tasks that
need a real disc, a real window, a printer or a person stay unticked, with the reason, or
move to `field-validation`.

A pull request should:

1. pass `cargo xtask ci` and `openspec validate --all --strict`;
2. update `THIRD-PARTY-NOTICES.txt` with `cargo xtask notices` when dependencies change
   (CI checks it);
3. add a line to the `Unreleased` section of `CHANGELOG.md` for anything a user notices;
4. say plainly what was and was not verified, and on which systems.

## Dependencies

Every Monday the Dependencies workflow (`.github/workflows/dependencies.yml`) runs
`cargo update`, which moves every crate in `Cargo.lock`, including those the workspace
depends on only indirectly, to the newest version its requirement in `Cargo.toml` allows,
regenerates `THIRD-PARTY-NOTICES.txt`, and opens one pull request with both from the branch
`deps/cargo-update`, or updates the open one. That pull request also lists newer versions
that need a change to `Cargo.toml` (a new egui, a new major version): make those by hand, in
a pull request of their own, with `cargo xtask notices`. Dependabot updates the GitHub
Actions only.

Security advisories and yanked crates are checked against the RustSec database and
crates.io as they are on the day of the run, so they can appear without any change to the
repository. In CI, on pull requests and on `main`, they show as a warning in the Advisories
job; the daily check and a release fail on them. The Dependencies workflow checks `main`
every day: when an advisory or a yank appears, the run fails and opens or updates the same
pull request, which fixes it if a compatible version does.
If none does, update the crate by hand or, if Slicewise is not affected, record it with
its reason under `[advisories] ignore` in `deny.toml`.

CI does not start by itself on this pull request, because the workflow opens it with its own
token: select **Approve workflows to run** in the merge box, each time the workflow has
opened or updated it. To open it, the workflow needs the repository setting "Allow GitHub
Actions to create and approve pull requests" (Settings > Actions > General). While that is
off, the workflow pushes the update to `deps/cargo-update` and its run fails with a link that
opens the pull request; CI starts when you open it.

With a GitHub App CI starts by itself, and the setting is not needed: an App with the
repository permissions Contents and Pull requests set to "Read and write", installed on this
repository, its client ID in the repository variable `DEPENDENCIES_APP_CLIENT_ID` and a
private key in the secret `DEPENDENCIES_APP_PRIVATE_KEY`.

## Releases

1. Move the `Unreleased` entries of `CHANGELOG.md` into a section `## [x.y.z] — date`, set
   `version` in `[workspace.package]` of `Cargo.toml`, run `cargo check` (it updates
   `Cargo.lock`), and add the release to `packaging/linux/com.slicewise.Viewer.metainfo.xml`.
2. Merge to `main` and let CI pass (the release workflow refuses a commit whose CI run
   has not succeeded).
3. Tag the merge commit `vx.y.z` and push the tag. The release workflow checks the tag
   against the version, builds and checks the packages, writes `SHA256SUMS` and creates a
   **draft** GitHub Release with the notes from `CHANGELOG.md`.
4. Open the draft on the releases page, try the packages, and publish it.

Signing secrets (all optional; without them the packages are unsigned): `MACOS_CERT_P12`,
`MACOS_CERT_PASSWORD`, `MACOS_SIGNING_IDENTITY`, `APPLE_API_KEY_P8`, `APPLE_API_KEY_ID`,
`APPLE_API_ISSUER` (see `packaging/macos/README.md`), `WINDOWS_CERT_PFX` and
`WINDOWS_CERT_PASSWORD` (base64 of the PFX file and its password).

## Licence

By contributing you agree that your contribution is licensed under the MIT licence of the
project.
