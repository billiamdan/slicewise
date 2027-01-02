## Why

Pull requests fail for reasons they did not cause. `cargo deny` checks `Cargo.lock` against
the RustSec database as it is on the day of the run, so an advisory published against a
crate already on `main` fails the next pull request, whatever it changes. In December 2026
three serde_json advisories and a yanked pin-project-lite turned every pull request red,
and `main` stayed red without anyone noticing, because CI runs only on pushes and pull
requests. Dependabot's grouped Cargo pull requests fail by design whenever an update adds
or removes a crate: `THIRD-PARTY-NOTICES.txt` must be regenerated with `cargo xtask
notices`, which Dependabot cannot run. Dependabot also never updates crates the workspace
depends on only indirectly, so it could not fix the yanked crate, and its Cargo.lock
drifted (101 crates behind).

## What Changes

- Security advisories and yanked crates no longer fail CI, on a pull request or on `main`:
  they are reported as a warning. They fail the daily check of `main` and the release
  workflow, so nothing stays unnoticed for more than a day or is released with a known
  advisory.
- A daily scheduled check of `main` against the advisory database fails, and notifies the
  maintainer, the day an advisory is published.
- A new Dependencies workflow runs `cargo update` every week and whenever the daily check
  fails: every crate in `Cargo.lock`, direct or not, moves to the newest version its
  requirement allows, `THIRD-PARTY-NOTICES.txt` is regenerated, and the result comes as
  one pull request that lists what changed and which newer, breaking versions would need a
  change to `Cargo.toml`. The workflow opens and updates it; CI on it starts when the
  maintainer approves the run, or by itself with a GitHub App.
- Dependabot keeps GitHub Actions only. **BREAKING** for the maintainer's routine: breaking
  Cargo updates (egui 0.38, a new major version) are no longer opened as pull requests by
  Dependabot; the weekly pull request lists them. Dependabot's ignore rules cannot drop the
  semver-compatible Cargo updates alone: for 0.x crates "minor" is the breaking bump.
- The third-party notices check runs even when `cargo deny` fails, so one run shows both.
- The licence, banned-crate (no network clients) and source checks keep failing pull
  requests as before. Privacy: unchanged; a pull request that brings in a network client
  crate still fails.

## Capabilities

### New Capabilities
<!-- None. -->

### Modified Capabilities
- `continuous-integration`: supply-chain checks split into those a pull request causes
  (blocking) and advisories that appear over time (reported on pull requests, blocking on
  `main`, daily and on release); adds automated weekly dependency updates.

## Impact

`.github/workflows/ci.yml`, `.github/workflows/release.yml`, a new
`.github/workflows/dependencies.yml`, `.github/dependabot.yml`, CONTRIBUTING.md and
README.md. To open the pull request with its own token, the Dependencies workflow needs the
repository setting "Allow GitHub Actions to create and approve pull requests"; while that is
off, it pushes the update branch and links to the page that opens the pull request. With a
GitHub App (client ID as a repository variable, private key as a secret) it needs neither
the setting nor an approval of each CI run. No application code changes.
