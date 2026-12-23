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
const CACHE: &str = "releases.json";

enum State {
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

pub struct Updater {
    pub open: bool,
    config: Config,
    /// `update.txt` in the user config dir; `None` until `start` (tests) or without one.
    path: Option<PathBuf>,
    state: State,
    /// What the last check found, newest first.
    releases: Vec<Release>,
}

impl Default for Updater {
    fn default() -> Self {
        Self {
            open: false,
            config: Config::default(),
            path: None,
            state: State::Idle,
            releases: Vec::new(),
        }
    }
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
    /// At start: loads the settings and the update found last, removes the files an update replaced, runs the check if it is due.
    pub fn start(&mut self, ctx: &egui::Context) {
        self.path = config_path();
        if let Some(p) = &self.path {
            self.config = Config::read(p);
            self.recall(&p.with_file_name(CACHE));
        }
        if let Ok(exe) = std::env::current_exe() {
            install::remove_old(&exe);
        }
        // Debug builds never check on their own, so `cargo run` stays offline.
        if !cfg!(debug_assertions) && self.config.due(now()) {
            self.check(ctx, false);
        }
    }

    /// Brings back what the last check found, so a known update shows at once and also offline.
    fn recall(&mut self, cache: &Path) {
        let known = std::fs::read_to_string(cache).unwrap_or_default();
        self.releases = release::releases(&known).unwrap_or_default();
        self.state = self.known();
    }

    /// The state without a check of its own: an update found earlier stays on offer.
    fn known(&self) -> State {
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
                let cache = self.path.as_ref().map(|p| p.with_file_name(CACHE));
                let rx = Job::spawn(ctx, move |_, _| install::check(cache.as_deref()));
                self.state = State::Checking { rx, manual };
            }
        }
    }

    fn save(&self) {
        if let Some(p) = &self.path {
            self.config.write(p);
        }
    }

    /// Saves only what the check found, re-read from the file so another window's switch survives.
    fn save_check(&mut self) {
        // An unreadable file keeps the in-memory switch rather than the default.
        if let Some(Ok(text)) = self.path.as_ref().map(std::fs::read_to_string) {
            self.config = Config::parse(&text);
        }
        self.config.last_check = now();
        self.save();
    }

    /// The newest release, if it is above the running version.
    fn newer(&self) -> Option<&Release> {
        self.releases.first().filter(|r| r.version > current())
    }

    /// In the menu bar, only while an update waits: the notice of the check at start.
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

    /// The switch in the About window.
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
                        self.save_check();
                        State::Checked
                    }
                    Err(e) if manual => State::Failed(e),
                    Err(_) => self.known(),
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
                Some(r) => {
                    let mut later = false;
                    available(
                        ui,
                        r,
                        &self.releases,
                        target.is_some(),
                        &mut chosen,
                        &mut later,
                    );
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

    /// An update over two versions is waiting and other versions are listed.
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

/// The newer release `r` with its buttons and what changed since the running version.
fn available(
    ui: &mut egui::Ui,
    r: &Release,
    releases: &[Release],
    installs: bool,
    chosen: &mut Option<Release>,
    later: &mut bool,
) {
    ui.strong(tf!(
        "Version {} is available.",
        "Version {} ist verfügbar.",
        r.version
    ));
    changes(ui, releases);
    ui.label(t(
        "Installing downloads the version, verifies its checksum and restarts \
         MetaboliteDetector. Unsaved results are lost.",
        "Die Installation lädt die Version herunter, prüft ihre Prüfsumme und \
         startet MetaboliteDetector neu. Nicht gespeicherte Ergebnisse gehen verloren.",
    ));
    ui.horizontal(|ui| {
        let install = egui::Button::new(t("Install now", "Jetzt installieren"));
        if ui.add_enabled(installs, install).clicked() {
            *chosen = Some(r.clone());
        }
        *later = ui.button(t("Later", "Später")).clicked();
    });
    if !installs {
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
}

/// The notes of every version above the running one, newest first, in a small scrolling box.
fn changes(ui: &mut egui::Ui, releases: &[Release]) {
    let current = current();
    let newer: Vec<_> = (releases.iter())
        .filter(|r| r.version > current && !r.notes.trim().is_empty())
        .collect();
    if newer.is_empty() {
        return;
    }
    ui.label(t("What's new:", "Das ist neu:"));
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("changes")
            .max_height(150.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for r in newer {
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
                "Falls eine neue Version Probleme macht, lässt sich hier eine frühere installieren. \
                 Nicht gespeicherte Ergebnisse gehen verloren.",
            ));
            let current = current();
            let list = egui::ScrollArea::vertical().id_salt("versions").max_height(120.0);
            list.show(ui, |ui| egui::Grid::new("versions").num_columns(3).show(ui, |ui| {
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
            }));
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
        assert!(known.newer().is_some() && matches!(known.known(), State::Checked));
        // Installed by now.
        let done = recall(env!("CARGO_PKG_VERSION"));
        assert!(done.newer().is_none() && matches!(done.known(), State::Idle));
        std::fs::remove_file(&cache).ok();
        let mut none = Updater::default();
        none.recall(&cache);
        assert!(none.releases.is_empty() && matches!(none.state, State::Idle));
    }
}
