## MODIFIED Requirements

### Requirement: Supply-chain checks
CI SHALL fail a pull request, a push and a manual run when a dependency has a disallowed
licence, is a banned crate, or comes from an unknown registry or git source, or when
`THIRD-PARTY-NOTICES.txt` is not what `cargo xtask notices` generates; one run SHALL report
both the `cargo deny` and the notices result. A known security advisory or a yanked version
in `Cargo.lock` SHALL fail the daily check of `main` and the release workflow, and in CI,
on a pull request, a push or a manual run, SHALL be reported as a warning without failing
the run, because the advisory database and the yanks on crates.io change independently of
the commit being checked.

#### Scenario: Unmaintained transitive dependency
- **WHEN** a crate pulled in only through another dependency is declared unmaintained (e.g. `encoding` via dicom-rs)
- **THEN** the check does not fail, and the crate is listed with its advisory ID and origin in `deny.toml`

#### Scenario: GPL-only dependency
- **WHEN** a pull request adds a crate licensed only under GPL-3.0
- **THEN** the `supply-chain` job fails citing the licence

#### Scenario: Advisory published against a crate already on main
- **WHEN** RustSec publishes an advisory against serde_json 1.0.154, which is in `Cargo.lock` on `main`, and a pull request that changes only documentation runs CI
- **THEN** the pull request's checks pass and its `Advisories` job shows a warning naming the problem

#### Scenario: Crate yanked while main is unchanged
- **WHEN** serde 1.0.229, which is in `Cargo.lock` on `main`, is yanked from crates.io, and a pull request is then merged to `main`
- **THEN** the CI run of that push passes with a warning in its `Advisories` job, and the daily check fails until the update is merged

#### Scenario: Notices and an advisory fail together
- **WHEN** a pushed commit both drops a crate from the release graph without regenerating the notices and has a yanked crate in `Cargo.lock`
- **THEN** the run fails on the out-of-date `THIRD-PARTY-NOTICES.txt` and also shows the warning about the yanked crate, not only the first of them

#### Scenario: Tag with a known advisory
- **WHEN** a version tag is pushed for a commit whose `Cargo.lock` has a crate with a RustSec advisory, even though CI passed for that commit before the advisory was published
- **THEN** the release workflow fails in its `verify` job before building anything

## ADDED Requirements

### Requirement: Daily advisory check
A scheduled workflow SHALL check `Cargo.lock` on `main` against the RustSec advisory
database and crates.io yanks every day, and its run SHALL fail when there is a known
advisory or a yanked crate.

#### Scenario: Advisory published overnight
- **WHEN** an advisory against a crate in `Cargo.lock` on `main` is published and no one pushes or opens a pull request
- **THEN** the next daily run of the Dependencies workflow fails, naming the advisory

### Requirement: Dependency update pull requests
Every week, and on the day the daily advisory check fails, a workflow SHALL update every
crate in `Cargo.lock`, direct or indirect, to the newest version its requirement and the
workspace's `rust-version` allow, regenerate `THIRD-PARTY-NOTICES.txt`, and put both files
on the branch `deps/cargo-update` for a single pull request, also when its advisory check
failed. The pull request SHALL list the crates updated, added and removed, and the newer
versions of direct dependencies that would need a change to `Cargo.toml`; CI SHALL run on
it like on any other pull request. With a GitHub App configured the workflow SHALL open
and update the pull request itself; without one it SHALL push the branch and fail with a
link that opens the pull request. Code from the updated
crates SHALL not run in a job whose token can write to the repository. Dependabot SHALL
update GitHub Actions only.

#### Scenario: Update that removes crates from the release graph
- **WHEN** the weekly run updates zip and muda, which no longer depend on `defmt`, `defmt-macros` and `defmt-parser`
- **THEN** the pull request `deps/cargo-update` changes `Cargo.lock` and `THIRD-PARTY-NOTICES.txt` (476 components instead of 479), and its notices check passes

#### Scenario: Fix for an advisory
- **WHEN** the daily check fails because of an advisory against serde_json 1.0.154 and serde_json 1.0.157 fixes it
- **THEN** the same run, although its advisory check failed, puts serde_json 1.0.157 on `deps/cargo-update`, and the `Advisories` job of its pull request passes without a warning

#### Scenario: No GitHub App configured
- **WHEN** the update is ready and the repository has no `DEPENDENCIES_APP_CLIENT_ID`
- **THEN** the branch `deps/cargo-update` is pushed with the list of updates in its commit message, the run fails with a link that opens the pull request, and CI starts when the maintainer opens it

#### Scenario: Breaking update available
- **WHEN** egui 0.38.0 is published while `Cargo.toml` requires egui 0.37
- **THEN** the pull request keeps egui 0.37 and lists `egui 0.37.0 → 0.38.0` among the updates that need a change to `Cargo.toml`

#### Scenario: Nothing to update
- **WHEN** every crate in `Cargo.lock` is already at the newest compatible version
- **THEN** no commit is pushed and no pull request is opened or changed
