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
workspace's `rust-version` allow, regenerate `THIRD-PARTY-NOTICES.txt`, put both files on
the branch `deps/cargo-update`, and open a single pull request from it or update the open
one, also when its advisory check failed. The pull request SHALL list the crates updated,
added and removed, and the newer versions of direct dependencies that would need a change to
`Cargo.toml`. With a GitHub App configured, CI SHALL run on it like on any other pull
request; without one, CI SHALL run once someone with write access approves it, and the pull
request and the run summary SHALL say so. When GitHub refuses to create the pull request, the
run SHALL fail with a link that opens it and the name of the repository setting that is
needed. Code from the updated crates SHALL not run in a job whose token can write to the
repository. Dependabot SHALL update GitHub Actions only.

#### Scenario: Update that removes crates from the release graph
- **WHEN** the weekly run updates zip and muda, which no longer depend on `defmt`, `defmt-macros` and `defmt-parser`
- **THEN** the pull request `deps/cargo-update` changes `Cargo.lock` and `THIRD-PARTY-NOTICES.txt` (476 components instead of 479), and its notices check passes

#### Scenario: Fix for an advisory
- **WHEN** the daily check fails because of an advisory against serde_json 1.0.154 and serde_json 1.0.157 fixes it
- **THEN** the same run, although its advisory check failed, puts serde_json 1.0.157 on `deps/cargo-update`, and the `Advisories` job of its pull request passes without a warning

#### Scenario: No GitHub App configured
- **WHEN** the update is ready, the repository has no `DEPENDENCIES_APP_CLIENT_ID`, and no pull request from `deps/cargo-update` is open
- **THEN** the `pull-request` job opens one titled `chore(deps): update Cargo.lock` and passes, and CI on it starts when the maintainer selects "Approve workflows to run"

#### Scenario: Newer update while the pull request is open
- **WHEN** a later run without a GitHub App finds newer versions than the open pull request has
- **THEN** the `pull-request` job pushes them to `deps/cargo-update`, updates the text of the pull request and passes, and CI on the new commit waits for an approval of its own

#### Scenario: Same update while the pull request is open
- **WHEN** a later run produces the update that the open pull request already has, and `main` has not changed
- **THEN** nothing is pushed, so a CI run that was approved stays valid, and the `pull-request` job passes

#### Scenario: Workflows are not allowed to create pull requests
- **WHEN** the update is ready, there is no GitHub App, and the repository setting "Allow GitHub Actions to create and approve pull requests" is off
- **THEN** the branch `deps/cargo-update` is pushed with the list of updates in its commit message, the run fails with a link that opens the pull request and the name of the setting, and CI starts when the maintainer opens it

#### Scenario: Pull request from a fork with the same branch name
- **WHEN** the only open pull request from a branch named `deps/cargo-update` comes from a fork
- **THEN** the workflow leaves it unchanged and opens its own

#### Scenario: Breaking update available
- **WHEN** egui 0.38.0 is published while `Cargo.toml` requires egui 0.37
- **THEN** the pull request keeps egui 0.37 and lists `egui 0.37.0 → 0.38.0` among the updates that need a change to `Cargo.toml`

#### Scenario: Nothing to update
- **WHEN** every crate in `Cargo.lock` is already at the newest compatible version
- **THEN** no commit is pushed and no pull request is opened or changed
