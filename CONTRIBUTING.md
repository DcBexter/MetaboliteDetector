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

## Version, news and release

The version in the root `Cargo.toml` stays `0.0.0`. The shared workflows in
[rust-bausteine](https://github.com/DcBexter/rust-bausteine/tree/main/ablauf) give a release its number and tag.
Nobody changes the version or `NEUERUNGEN.md` by hand or pushes tags. CI checks this for every PR:

- **Title:** starts with the kind of change. `feat:`, `fix:` and `perf:` count for the next version; `docs:`, `chore:`, `refactor:`,
  `test:`, `build:` and `ci:` do not. `!` before the colon means that users have to change something: `feat!:`.
- **News:** a PR that counts adds `neuerungen/<topic of the branch>.md` with the headings `## Neu` (German) and `## New` (English)
  and a list under each. Only what someone notices when using the app; the release page and the update window show it.
  If there is nothing to notice, `## Für Entwickler` is enough.

Changes collect on `main`. Only when the maintainer explicitly asks for a release:

```
gh workflow run release.yml -f veroeffentlichen=true
```

`.github/workflows/release.yml` builds the portable Windows exe, the setup (`packaging/windows.iss`, Inno Setup), the MSI for
versions up to 0.2.3 (`packaging/metabolite-detector.wxs`, WiX 6) and the Linux tar.gz, tries them and publishes them.
Without `veroeffentlichen` it does the same without publishing.
Afterwards the news are merged into `NEUERUNGEN.md` in the branch `neuerungen-<tag>`. Open the PR for it and merge it once the checks pass:
`gh pr create --head neuerungen-<tag> --title "chore: Neuerungen von <tag> zusammengeführt" --body ""`.
