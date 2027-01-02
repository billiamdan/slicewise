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

The second version (#25, merged 2026-12-23) closed them. Without a GitHub App it pushed
the update to `deps/cargo-update` and failed with a link that opens the pull request,
because CI would not run on one that the workflow opens with its own token.

- The update still waited: from 2026-12-28 to 2027-01-02 seven runs failed with the link,
  the last with an update that fixes all four open advisories (zbus and zvariant), and no
  pull request was opened.
- The run would fail on every Monday on which any crate has a newer version, advisory or
  not.
- The reason no longer held: since 2026-06-11 CI runs on such a pull request once someone
  has approved it.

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
nothing: it copies two named files out of the artifact and runs git and `gh`. `main`
requires a pull request but no approval, so with a token that can push and open pull
requests, untrusted build scripts could change `main`.

### The workflow's own token and an approval, or a GitHub App

When a workflow opens a pull request with its `GITHUB_TOKEN`, or pushes to an open one,
the CI runs wait for an approval: someone with write access starts them with "Approve
workflows to run" in the merge box, again after each push ([changelog of
2026-06-11](https://github.blog/changelog/2026-06-11-bot-created-pull-requests-can-run-workflows-if-approved/),
[documentation](https://docs.github.com/en/actions/concepts/security/github_token)). The
job therefore works in two ways:

- *Without an App.* It pushes `deps/cargo-update` (`contents: write`), opens the pull
  request or updates the text of the open one (`pull-requests: write`), and passes. The
  pull request and the run summary say that CI has to be started with "Approve workflows
  to run". To create the pull request, the job needs the repository setting "Allow GitHub
  Actions to create and approve pull requests". While that is off, GitHub refuses, and the
  run fails with a link to the page that opens the pull request and the name of the
  setting. A pull request opened by a person starts CI like any other; the commit message
  lists the updates, and GitHub fills the pull request text from it.
- *With a GitHub App* installed on the repository (contents and pull requests read and
  write; client ID in the variable `DEPENDENCIES_APP_CLIENT_ID`, private key in the secret
  `DEPENDENCIES_APP_PRIVATE_KEY`): the job uses the App's short-lived token
  (`actions/create-github-app-token`), opens and updates the pull request itself, and CI
  runs on every push. The repository setting is not needed.

The setting is off by default and is a security setting, so turning it on is the
maintainer's decision. It covers the `GITHUB_TOKEN` of every workflow in the repository,
and approving pull requests as well as opening them, but only in a job whose token has
`pull-requests: write`. `pull-request` is the only such job, and it compiles nothing
(above).

The open pull request is looked up by its branch, leaving out those from forks:
`gh pr list --head` compares only the branch name, and anyone can open a pull request from
a branch `deps/cargo-update` of a fork. The job would write its text into that one and
never open its own.

The job's `if` starts with `!cancelled() && needs.update.result == 'success'`: it must run
when `advisories` has failed.

- *Alternative: require the App* (the first version). Until someone creates it nothing
  works: nine days, in practice.
- *Alternative: push the branch and fail with a link that opens the pull request* (the
  second version; now only for when GitHub refuses to create it). It needs no setting, and
  the failed run is a notification, but the update waits until someone follows the link,
  and a run fails although nothing is wrong.
- *Alternative: start CI from the workflow with `gh workflow run ci.yml --ref <branch>`*
  (`GITHUB_TOKEN` may trigger `workflow_dispatch`). Tried on #25: the run started and its
  five check runs were on the head commit, but the commit's status rollup was empty and
  the pull request showed no checks. GitHub leaves manual runs out of a commit's status.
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
- [No GitHub App: the run passes while CI on the pull request waits, so the update can be
  overlooked] → GitHub notifies those who watch the repository of the new pull request,
  and while `main` has an advisory the `advisories` job fails every day.
- [No GitHub App: the pull request is merged although its CI was never started; `main`
  requires no status checks] → the note at the top of its text. CI also runs on the push
  to `main`, and a release needs that run to have passed.
- [Breaking updates are less visible than Dependabot pull requests] → each weekly pull
  request lists them; `cargo update --verbose` shows them locally.
- [Unstable `Unchanged` output format] → only the pull request text depends on it; the
  update itself does not.

## Migration Plan

1. Merge #22 first, so `main` passes `cargo deny`.
2. Turn on "Allow GitHub Actions to create and approve pull requests" (in Settings >
   Actions > General), or create the GitHub App, install it on the repository, and set the
   variable and the secret.
3. Merge this change; Dependabot closes its Cargo pull requests (#21) once its
   configuration drops Cargo, or they are closed by hand.
4. Run the Dependencies workflow once by hand, approve CI on the pull request it opens
   (with the App CI starts by itself), and check that CI runs on it.

Rollback: restore the Cargo entry in `.github/dependabot.yml` and delete
`dependencies.yml`.

## Open Questions

None.
