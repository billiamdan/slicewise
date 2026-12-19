## Context

The `supply-chain` job of `ci.yml` runs `cargo deny check` (licences, bans, sources,
advisories, yanked crates) and then `cargo xtask notices --check` on every push and pull
request. Two of its inputs are not in the change being checked: the RustSec database,
fetched at run time, and the crates.io yank state. `THIRD-PARTY-NOTICES.txt` is generated
from `Cargo.lock` and built into the About dialog (`include_str!`), so it has to be
committed.

Dependabot opened a weekly group of semver-compatible updates of direct Cargo
dependencies, each breaking update on its own, and a weekly group of GitHub Actions. Its
job definition for this repository says `dependency-type: direct` and
`update-subdependencies: false`, and Dependabot security updates are off. What went wrong
in November and December 2026:

- #20 and #21: the zip and muda updates dropped the three `defmt` crates from the release
  graph; the notices check failed (Dependabot cannot run `cargo xtask notices`). #11 (rfd
  0.18) needed a regenerated notices file pushed by hand.
- #21: RUSTSEC-2026-0649, -0650 and -0659 (serde_json, published 2026-12-06) and the
  yanked pin-project-lite 0.2.17 failed `cargo deny`. `main` failed the same way, unseen,
  until #22 updated the two crates.

The first version of this change (#23, merged 2026-12-10) left two holes, found the same
day: serde 1.0.229 was yanked, and owned_ttf_parser 0.25.1 the day after.

- It kept advisories failing on pushes to `main`. Every CI run on `main` was red for nine
  days, for a reason no commit had caused: the problem this change set out to solve, moved
  from pull requests to `main`.
- The update never came. The `pull-request` job had an `if` without a status function, so
  GitHub skipped it whenever a job before it had failed, and `advisories`, two jobs back,
  is exactly what fails on the days it is needed. It also could do nothing without a
  GitHub App, which had not been set up.

## Goals / Non-Goals

**Goals:**
- A pull request fails only for something it changes.
- A new advisory is noticed within a day, and a pull request with the fix is opened
  without anyone having to start it whenever a compatible version fixes it.
- No release with a known advisory or yanked crate.
- Dependency update pull requests pass the notices check by construction, and cover the
  crates the workspace depends on indirectly.

**Non-Goals:**
- Automating breaking updates (a new egui): they need code changes and stay manual; the
  weekly pull request lists them.
- Ignoring or suppressing advisories: the policy in `deny.toml` is unchanged.
- Changing the format of `THIRD-PARTY-NOTICES.txt`.

## Decisions

### Advisories: a warning in CI, an error in the daily check and at release

`cargo deny check advisories` runs in its own CI job. Its step has `continue-on-error` and
a failure adds a warning annotation, so the run stays green and the warning is visible on
it, for a pull request and for a push to `main` alike: neither caused it. Licences, bans
and sources stay in the blocking `supply-chain` job, so a GPL-only crate or a network
client crate still fails the pull request. This is the setup the cargo-deny-action README
recommends. The two places that fail are the daily check, which is about the state of
`main` and opens the fix, and the release.

- *Alternative: fail a pull request only for advisories it adds* (run cargo deny on the
  base and the head and compare advisory IDs). Precise, but it needs cargo-deny outside
  its action, JSON parsing and two lockfiles. Revisit if warnings get ignored.
- *Alternative: keep advisories blocking and only add the daily check.* The next pull
  request still fails until someone fixes `main`, which is the problem being solved.
- *Alternative: a warning on pull requests, an error on pushes to `main`* (the first
  version). A yank then turns every merge red until the update is merged, and the red run
  says nothing the daily check does not already say.

The release workflow runs the full `cargo deny check` in its `verify` job, at tag time,
before anything is built. The existing "CI passed for this commit" gate is not enough:
CI no longer fails on advisories, and one published after the CI run would not be seen.

### A daily check and a weekly `cargo update`, in one workflow

`.github/workflows/dependencies.yml` runs on two schedules and on demand:

1. `advisories` (daily and weekly): `cargo deny check advisories` on `main`. Failing turns
   the scheduled run red, and GitHub notifies the maintainer.
2. `update` (weekly, on demand, or when `advisories` failed), read-only token: `cargo
   update --verbose`, `cargo xtask notices`, and the pull request text from cargo's
   output: the crates updated, added and removed, and the newer versions that need a
   change to `Cargo.toml` (cargo's "Unchanged … (available: …)" lines and "(available:
   …)" notes, for the workspace's direct dependencies). It uploads `Cargo.lock`,
   `THIRD-PARTY-NOTICES.txt` and the text as an artifact.
3. `pull-request` (when `update` changed something), the only job whose token can write:
   commits the two files from the artifact on the branch `deps/cargo-update`, force-pushes
   it, and opens or updates the pull request, or links to the page that opens it.

`cargo update` is MSRV-aware (it keeps to `rust-version`), updates indirect dependencies
too (pin-project-lite), and uses the same resolver as a developer's machine.

- *Alternative: let a workflow push regenerated notices onto Dependabot's branches.*
  Dependabot stops rebasing a branch someone else has committed to, it still would not
  update indirect dependencies, and the job would run the updated crates' build scripts
  with a token that can push.
- *Alternative: Renovate with lock file maintenance.* It updates indirect dependencies,
  but the hosted app cannot run `cargo xtask notices` (post-upgrade commands are
  self-hosted only), so its pull requests would fail the same way.

### Build scripts never run next to a write token

`cargo xtask notices` compiles xtask with the updated crates, which runs their build
scripts. That happens in `update`, whose token can only read. `pull-request` compiles
nothing: it copies two named files out of the artifact and runs git and `gh`. `main` has
no branch protection, so a token that can push next to untrusted build scripts could
change `main`.

### A link without setup, a GitHub App for the rest

A pull request opened, or a branch pushed, with the workflow's `GITHUB_TOKEN` does not
start other workflows, so CI would not run on it. The job therefore works in two ways:

- *No setup.* It pushes `deps/cargo-update` with its own token (`contents: write`) and
  fails with a link to the page that opens the pull request. A pull request opened by a
  person starts CI like any other. The commit message lists the updates, and GitHub fills
  the pull request text from it. The failed run is the notification: it is the only one a
  scheduled workflow can send without further setup. If the branch changes while its pull
  request is open, the run fails asking to close and reopen it, which runs CI on the new
  commit.
- *With a GitHub App* installed on the repository (contents and pull requests read and
  write; client ID in the variable `DEPENDENCIES_APP_CLIENT_ID`, private key in the secret
  `DEPENDENCIES_APP_PRIVATE_KEY`): the job uses the App's short-lived token
  (`actions/create-github-app-token`), opens and updates the pull request itself, and CI
  runs on every push.

The job's `if` starts with `!cancelled() && needs.update.result == 'success'`: it must run
when `advisories` has failed.

- *Alternative: require the App* (the first version). Until someone creates it nothing
  works: nine days, in practice.
- *Alternative: start CI from the workflow with `gh workflow run ci.yml --ref <branch>`*
  (`workflow_dispatch` is the one event `GITHUB_TOKEN` may trigger). Tried on #25: the run
  started and its five check runs were on the head commit, but the commit's status rollup
  was empty and the pull request showed no checks. GitHub leaves manual runs out of a
  commit's status.
- *Alternative: let the workflow open the pull request with its own token* (repository
  setting "Allow GitHub Actions to create and approve pull requests"). The pull request
  would exist but without CI, and would need closing and reopening every time.
- *Alternative: a personal access token.* Tied to a person, long-lived, broader than
  needed.

### Dependabot keeps GitHub Actions only

With the weekly `cargo update`, Dependabot's grouped Cargo pull request would duplicate it
and keep failing the notices check. Keeping Dependabot for breaking Cargo updates alone is
not possible: its ignore rules for Cargo treat a 0.x "minor" bump as breaking
(`Dependabot::Cargo::Version#ignored_minor_versions` returns the major range for 0.y.z),
so ignoring semver-minor would also hide egui, rfd and dicom-rs upgrades, while ignoring
only semver-patch would still open the compatible minor updates of 1.x crates. The weekly
pull request lists the breaking updates instead; the maintainer makes them by hand, as
before, with the code changes they need.

## Risks / Trade-offs

- [A pull request is merged despite the advisory warning] → the daily check fails within
  a day and prepares the update, and a release cannot be made.
- [A weekly update of ~100 crates breaks something that only shows on one platform] → the
  pull request runs the full CI on macOS, Windows and Linux; it can be closed and the
  offending crate held back with `cargo update --precise`.
- [No GitHub App: the weekly run fails every week until the update is merged] → that is
  the reminder; one click opens the pull request. The App removes it.
- [No GitHub App: a newer update is pushed to an open pull request and CI does not run on
  it] → the run fails and says to close and reopen the pull request.
- [Breaking updates are less visible than Dependabot pull requests] → each weekly pull
  request lists them; `cargo update --verbose` shows them locally.
- [Unstable `Unchanged` output format] → only the pull request text depends on it; the
  update itself does not.

## Migration Plan

1. Merge #22 first, so `main` passes `cargo deny`.
2. Optionally create the GitHub App, install it on the repository, set the variable and
   the secret.
3. Merge this change; Dependabot closes its Cargo pull requests (#21) once its
   configuration drops Cargo, or they are closed by hand.
4. Run the Dependencies workflow once by hand, open the pull request from its link (or
   find it opened, with the App), and check that CI runs on it.

Rollback: restore the Cargo entry in `.github/dependabot.yml` and delete
`dependencies.yml`.

## Open Questions

None.
