# Contributing

Follow [the shared workflow](.vendor/workflow-kit/docs/CONTRIBUTING.md) and
[agent rules](.vendor/workflow-kit/AGENT_RULES.md). Put project-specific
architecture and build/test commands in `AGENTS.md` and the project documentation.

Agent sessions: [session brief and hotspot files](docs/agents/session-brief.md).

## This project

- Run from source (any OS with Rust, also macOS): `cargo run --release -p metabolite-detector`
- Status and open work: the [project board](https://github.com/users/DcBexter/projects/2) and its issues
- UI review and how the screenshots are made: [docs/ui-quality.md](docs/ui-quality.md)
- What the old 3.3 version did (reverse-engineered): [docs/reverse-engineering/](docs/reverse-engineering/)
- Workflow kit setup: [docs/workflow-kit.md](docs/workflow-kit.md)

Layout, build and test commands: [docs/architecture.md](docs/architecture.md#layout).
New crates go under `crates/` and inherit versions, dependencies and lints from the workspace.

Code analysis runs in CI ([docs/architecture.md](docs/architecture.md#code-analysis)). A maintainer sets it up
once: switch off Automatic Analysis in SonarQube Cloud (Administration → Analysis Method) and add a
SonarQube Cloud token as the repository secret `SONAR_TOKEN`.

Open Sonar issues of main, or of pull request N: `scripts/sonar-open.sh [N]` (needs Node, no token).

Release: raise `version` in the root `Cargo.toml` on main, run `cargo update --workspace` so `Cargo.lock` follows,
and describe the changes for users in `CHANGELOG.md` under `## ` + exactly that version (the release page and the
update window show it; without an entry the release fails). Then tag that commit `v` + the same version (`vX.Y.Z`,
or `vX.Y.Z-rc1` for `X.Y.Z-rc1`, so the updater sees the final release as newer) and push the tag.
`.github/workflows/release.yml` builds the portable Windows exe, the setup (`packaging/windows.iss`, Inno Setup, shared part in
[rust-bausteine](https://github.com/DcBexter/rust-bausteine)), the MSI for versions up to 0.2.3 (`packaging/metabolite-detector.wxs`,
WiX 6) and the Linux tar.gz, and publishes them as a release (`vX.Y.Z-rc1` as a pre-release). MSI versions are numeric, so `vX.Y.Z-rc1`
installs as `X.Y.Z` and replaces an installed `X.Y.Z` either way: tag no rc after its final release.
