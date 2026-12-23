//! Help → Check for updates: finds newer GitHub releases and installs one after a click (#235).

mod install;
mod notes;
mod release;

use std::path::{Path, PathBuf};

use eframe::egui;
use semver::Version;

use crate::jobs::Job;
use crate::lang::{Msg, t, tf};
use crate::layout::ToolWindow;
use release::{Config, Kind, Release};

const RELEASES_PAGE: &str = "https://github.com/DcBexter/MetaboliteDetector/releases";

/// GitHub's last answer, next to `update.txt`.
const CACHE_FILE: &str = "releases.json";

#[derive(Default)]
enum State {
    #[default]
    Idle,
    /// `manual` checks report their errors; the automatic one stays silent.
    Checking {
        rx: Job<Result<Vec<Release>, Msg>>,
        manual: bool,
    },
    Checked,
    Installing(Version, Job<Result<(), Msg>>),
    Failed(Msg),
}

#[derive(Default)]
pub struct Updater {
    pub open: bool,
    config: Config,
    /// `update.txt` in the user config dir; `None` until `start` (tests) or without one.
    config_path: Option<PathBuf>,
    state: State,
    /// What the last check found, newest first.
    releases: Vec<Release>,
}

fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo versions are semver")
}

fn now() -> u64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)).map_or(0, |d| d.as_secs())
}

pub fn config_path() -> Option<PathBuf> {
    Some(crate::persist::config_dir()?.join("update.txt"))
}

/// Only x64 builds are published.
fn install_kind(exe: &Path) -> Option<Kind> {
    let env = |k| std::env::var(k).ok();
    let kind = release::kind(
        std::env::consts::OS,
        &exe.to_string_lossy(),
        env("LOCALAPPDATA").as_deref(),
        env("ProgramFiles").as_deref(),
    );
    kind.filter(|_| cfg!(target_arch = "x86_64"))
}

impl Updater {
    /// At start: loads the settings and the releases found last, removes the files an update
    /// replaced, runs the check if it is due.
    pub fn start(&mut self, ctx: &egui::Context) {
        self.config_path = config_path();
        if let Some(p) = &self.config_path {
            self.config = Config::read(p);
            self.recall(&p.with_file_name(CACHE_FILE));
        }
        if let Ok(exe) = std::env::current_exe() {
            install::remove_previous(&exe);
        }
        // Debug builds never check on their own, so `cargo run` stays offline.
        if !cfg!(debug_assertions) && self.config.due(now()) {
            self.check(ctx, false);
        }
    }

    /// Brings back what the last check found, so a known update shows at once and also offline.
    fn recall(&mut self, cache: &Path) {
        let json = std::fs::read_to_string(cache).unwrap_or_default();
        self.releases = release::parse_releases(&json).unwrap_or_default();
        self.state = self.state_without_check();
    }

    /// The state when no check has succeeded: an update found earlier stays on offer.
    fn state_without_check(&self) -> State {
        match self.newer() {
            Some(_) => State::Checked,
            None => State::Idle,
        }
    }

    fn check(&mut self, ctx: &egui::Context, manual: bool) {
        match &mut self.state {
            // A click during the automatic check still gets its error shown.
            State::Checking { manual: m, .. } => *m |= manual,
            State::Installing(..) => {}
            _ => {
                let cache = self
                    .config_path
                    .as_ref()
                    .map(|p| p.with_file_name(CACHE_FILE));
                let rx = Job::spawn(ctx, move |_, _| install::check(cache.as_deref()));
                self.state = State::Checking { rx, manual };
            }
        }
    }

    fn save(&self) {
        if let Some(p) = &self.config_path {
            self.config.write(p);
        }
    }

    /// Saves only the check time; the rest is re-read from the file so another window's switch survives.
    fn save_last_check(&mut self) {
        // An unreadable file keeps the in-memory switch rather than the default.
        if let Some(Ok(text)) = self.config_path.as_ref().map(std::fs::read_to_string) {
            self.config = Config::parse(&text);
        }
        self.config.last_check = now();
        self.save();
    }

    /// The newest release, if it is above the running version.
    fn newer(&self) -> Option<&Release> {
        self.releases.first().filter(|r| r.version > current())
    }

    /// The menu bar button that opens the window, shown only while a newer version is known.
    pub fn notice(&mut self, ui: &mut egui::Ui) {
        let Some(version) = self.newer().map(|r| r.version.to_string()) else {
            return;
        };
        let text = tf!("Update to {version}…", "Update auf {version}…");
        let fill = ui.visuals().selection.bg_fill;
        let button =
            egui::Button::new(egui::RichText::new(text).color(ui.visuals().selection.stroke.color));
        if ui
            .add(button.fill(fill))
            .on_hover_text(t(
                "A newer version is available; nothing is installed without your click",
                "Eine neuere Version ist verfügbar; ohne Ihren Klick wird nichts installiert",
            ))
            .clicked()
        {
            self.open = true;
            // After a failed install the update is on offer again.
            if matches!(self.state, State::Failed(_)) {
                self.state = self.state_without_check();
            }
        }
    }

    pub fn menu(&mut self, ui: &mut egui::Ui) {
        if ui
            .button(t("Check for updates…", "Nach Updates suchen…"))
            .on_hover_text(t(
                "Look for a newer version on GitHub or install another one",
                "Auf GitHub nach einer neueren Version suchen oder eine andere installieren",
            ))
            .clicked()
        {
            self.open = true;
            self.check(ui.ctx(), true);
        }
        if ui
            .button(t("What's new?", "Was ist neu?"))
            .on_hover_text(t(
                "The changes of every version, in the browser",
                "Die Änderungen jeder Version, im Browser",
            ))
            .clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_PAGE));
        }
    }

    /// The switch for the check at start, shown in the About window.
    pub fn auto_switch(&mut self, ui: &mut egui::Ui) {
        if ui
            .checkbox(
                &mut self.config.auto,
                t(
                    "Check for updates at start (at most every 6 hours)",
                    "Beim Start nach Updates suchen (höchstens alle 6 Stunden)",
                ),
            )
            .on_hover_text(t(
                "Nothing is installed without your click",
                "Ohne Ihren Klick wird nichts installiert",
            ))
            .changed()
        {
            self.save();
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        match &self.state {
            State::Checking { rx, manual } => {
                let manual = *manual;
                let Some(result) = rx.poll(|| t("The update check", "Die Update-Suche").into())
                else {
                    return;
                };
                self.state = match result.and_then(|r| r) {
                    Ok(found) => {
                        self.releases = found;
                        self.save_last_check();
                        State::Checked
                    }
                    Err(e) if manual => State::Failed(e),
                    Err(_) => self.state_without_check(),
                };
            }
            State::Installing(_, rx) => {
                match (rx.poll(|| t("The update", "Das Update").into())).map(|r| r.and_then(|r| r))
                {
                    Some(Ok(())) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Some(Err(e)) => self.state = State::Failed(e),
                    None => {}
                }
            }
            _ => {}
        }
    }

    pub fn window(&mut self, ctx: &egui::Context) {
        self.poll(ctx);
        let mut open = self.open;
        egui::Window::new(t("Updates", "Updates"))
            .tool_window(ctx, 12, [440.0, 380.0])
            .open(&mut open)
            .show(ctx, |ui| self.contents(ui));
        // "Later" closes it from inside.
        self.open &= open;
    }

    fn contents(&mut self, ui: &mut egui::Ui) {
        ui.label(tf!(
            "Installed version: {}",
            "Installierte Version: {}",
            env!("CARGO_PKG_VERSION")
        ));
        // A debug build would overwrite cargo's own binaries.
        let target = (std::env::current_exe().ok())
            .filter(|_| !cfg!(debug_assertions))
            .and_then(|exe| Some((install_kind(&exe)?, exe)));
        let mut chosen = None;
        match &self.state {
            State::Idle => {}
            State::Checking { .. } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t(
                        "Looking for a newer version…",
                        "Suche nach einer neueren Version…",
                    ));
                });
            }
            State::Checked => match self.newer() {
                None => {
                    ui.label(t(
                        "This is the newest version.",
                        "Dies ist die neueste Version.",
                    ));
                }
                Some(update) => {
                    let can_install = target.is_some();
                    let later = offer(ui, update, &self.releases, can_install, &mut chosen);
                    self.open &= !later;
                }
            },
            State::Installing(version, _) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tf!(
                        "Installing {version}, the app restarts by itself…",
                        "{version} wird installiert, das Programm startet von selbst neu…"
                    ));
                });
            }
            State::Failed(e) => {
                ui.colored_label(ui.visuals().error_fg_color, &**e);
                ui.hyperlink_to(t("Releases page", "Release-Seite"), RELEASES_PAGE);
            }
        }
        if matches!(self.state, State::Idle | State::Checked | State::Failed(_)) {
            if ui.button(t("Check again", "Erneut suchen")).clicked() {
                self.check(ui.ctx(), true);
            }
            if !self.releases.is_empty() {
                let kind = target.as_ref().map(|(kind, _)| *kind);
                other_versions(ui, &self.releases, kind, &mut chosen);
            }
        }
        if let (Some(release), Some((kind, exe))) = (chosen, target) {
            let version = release.version.clone();
            let rx = Job::spawn(ui.ctx(), move |_, _| install::install(&release, kind, &exe));
            self.state = State::Installing(version, rx);
        }
    }

    /// The open window with two newer versions and the running one in the list.
    #[cfg(test)]
    pub fn demo() -> Self {
        let notes = include_str!("../../../CHANGELOG.md").split("\n## ").nth(1);
        let notes = notes.and_then(|n| n.split_once('\n')).unwrap().1;
        let release = |version: Version| Release {
            notes: notes.into(),
            page: format!("{RELEASES_PAGE}/tag/v{version}"),
            date: "2026-12-23".into(),
            assets: Vec::new(),
            version,
        };
        Self {
            open: true,
            state: State::Checked,
            releases: [Version::new(99, 0, 0), Version::new(98, 0, 0), current()]
                .map(release)
                .into(),
            ..Self::default()
        }
    }
}

/// Offers `update` with what changed since the running version; `true` when "Later" was clicked.
fn offer(
    ui: &mut egui::Ui,
    update: &Release,
    releases: &[Release],
    can_install: bool,
    chosen: &mut Option<Release>,
) -> bool {
    ui.strong(tf!(
        "Version {} is available.",
        "Version {} ist verfügbar.",
        update.version
    ));
    changes(ui, releases);
    ui.label(t(
        "Installing downloads the version, verifies its checksum and restarts \
         MetaboliteDetector. Unsaved results are lost.",
        "Die Installation lädt die Version herunter, prüft ihre Prüfsumme und \
         startet MetaboliteDetector neu. Nicht gespeicherte Ergebnisse gehen verloren.",
    ));
    let later = ui.horizontal(|ui| {
        let install = egui::Button::new(t("Install now", "Jetzt installieren"));
        if ui.add_enabled(can_install, install).clicked() {
            *chosen = Some(update.clone());
        }
        ui.button(t("Later", "Später")).clicked()
    });
    if !can_install {
        ui.label(if cfg!(debug_assertions) {
            t(
                "This is a debug build: install the release by hand.",
                "Dies ist ein Debug-Build: die Version von Hand installieren.",
            )
        } else {
            t(
                "No automatic install on this platform: download it from the release page.",
                "Keine automatische Installation auf dieser Plattform: \
                 von der Release-Seite herunterladen.",
            )
        });
    }
    later.inner
}

/// The notes of every version above the running one, newest first, in a small scrolling box.
fn changes(ui: &mut egui::Ui, releases: &[Release]) {
    let current = current();
    ui.label(t("What's new:", "Das ist neu:"));
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("changes")
            .max_height(150.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for r in releases.iter().filter(|r| r.version > current) {
                    ui.hyperlink_to(tf!("Version {}", "Version {}", r.version), &r.page);
                    notes::show(ui, &r.notes);
                }
            });
    });
}

/// Every release with its date; those that fit this installation can be installed.
fn other_versions(
    ui: &mut egui::Ui,
    releases: &[Release],
    kind: Option<Kind>,
    chosen: &mut Option<Release>,
) {
    let title = t("Install another version", "Andere Version installieren");
    egui::CollapsingHeader::new(title)
        .id_salt("other versions")
        .show(ui, |ui| {
            ui.label(t(
                "If a new version causes trouble, go back to an earlier one here. \
                 Unsaved results are lost.",
                "Falls eine neue Version Probleme macht, lässt sich hier eine frühere \
                 installieren. Nicht gespeicherte Ergebnisse gehen verloren.",
            ));
            let current = current();
            let list = egui::ScrollArea::vertical()
                .id_salt("versions")
                .max_height(120.0);
            list.show(ui, |ui| {
                egui::Grid::new("versions").num_columns(3).show(ui, |ui| {
                    for r in releases {
                        ui.hyperlink_to(r.version.to_string(), &r.page);
                        ui.label(&r.date);
                        if r.version == current {
                            ui.label(t("installed", "installiert"));
                        } else if kind.is_some_and(|k| r.installs_over(k, &current))
                            && ui.button(t("Install", "Installieren")).clicked()
                        {
                            *chosen = Some(r.clone());
                        }
                        ui.end_row();
                    }
                })
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_update_stays_on_offer_until_it_runs() {
        let cache = std::env::temp_dir().join(format!("md-releases-{}.json", std::process::id()));
        let recall = |version: &str| {
            let json = format!(
                r#"[{{"tag_name": "v{version}", "draft": false, "html_url": "x", "assets": []}}]"#
            );
            std::fs::write(&cache, json).unwrap();
            let mut updater = Updater::default();
            updater.recall(&cache);
            updater
        };
        let known = recall("99.0.0");
        assert!(known.newer().is_some() && matches!(known.state, State::Checked));
        // Installed by now.
        let done = recall(env!("CARGO_PKG_VERSION"));
        assert!(done.newer().is_none() && matches!(done.state, State::Idle));
        std::fs::remove_file(&cache).ok();
        let mut none = Updater::default();
        none.recall(&cache);
        assert!(none.releases.is_empty() && matches!(none.state, State::Idle));
    }
}
