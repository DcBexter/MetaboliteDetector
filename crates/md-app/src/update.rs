//! Help → Check for updates (#235): the search, the windows and the exchange of the program come from
//! rust-bausteine. Here is what this program tells it, its settings file and the update of an installed program through the setup.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use eframe::egui;
use rust_bausteine::update::{Event, Program, Settings, Special, TEXTS};

use crate::lang::t;
use crate::shortcuts::REPO;

/// Release builds for x64 only: a debug build would overwrite cargo's own binaries, and nothing else
/// is published.
const PUBLISHED: bool = !cfg!(debug_assertions) && cfg!(target_arch = "x86_64");

/// `format!` in the language of the library.
macro_rules! text {
    ($en:literal, $de:literal $(, $arg:expr)* $(,)?) => {
        if german() { format!($de $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}

const PROGRAM: Program = Program {
    name: "MetaboliteDetector",
    // The window about the program is our own: it also says how to cite.
    about: "",
    licence: "",
    licences: "",
    repo: REPO,
    // Nothing is newer than 0.0.0, a build of one's own.
    version: if cfg!(test) {
        "1.0.0"
    } else {
        env!("CARGO_PKG_VERSION")
    },
    exe: if PUBLISHED {
        "MetaboliteDetector-{version}-windows-x64-portable.exe"
    } else {
        ""
    },
    tar_gz: if PUBLISHED && cfg!(target_os = "linux") {
        "MetaboliteDetector-{version}-linux-x64.tar.gz"
    } else {
        ""
    },
    deb: "",
    rpm: "",
    in_archive: "MetaboliteDetector-{version}-linux-x64/metabolite-detector",
    packaged: "",
    companions: &[("", "MetaboliteDetector-{version}-linux-x64/md-cli")],
    start_args: &[],
    terminal: false,
    special: || {
        installed_for_all_users().map(|_| Special {
            file: "MetaboliteDetector-Setup.exe",
            // The first version with a setup; before that there was an MSI.
            oldest: "0.2.4",
            install: |data| {
                if installed_for_all_users() == Some(true) {
                    return Err(text!(
                        "This program is installed for all users, so it cannot replace itself. Please download MetaboliteDetector-Setup.exe from {REPO}/releases and start it. It asks for administrator rights.",
                        "Das Programm ist für alle Benutzer installiert und kann sich deshalb nicht selbst ersetzen. Bitte MetaboliteDetector-Setup.exe von {REPO}/releases herunterladen und starten. Es fragt nach Administratorrechten."
                    ));
                }
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                run_setup(&data, &exe)
            },
        })
    },
    translate,
};

/// The language for the library, which also asks from its worker thread; [`crate::lang`] is per thread.
static GERMAN: AtomicBool = AtomicBool::new(false);

/// Tests in both languages run at the same time, each in its own thread.
fn german() -> bool {
    if cfg!(test) {
        crate::lang::de()
    } else {
        GERMAN.load(Relaxed)
    }
}

fn translate(english: &'static str) -> &'static str {
    let german = german();
    let pick = |en, de| if german { de } else { en };
    match english {
        "The program loads the new version and then starts again by itself. All settings are kept." => {
            pick(
                "Installing downloads the version, verifies its checksum and restarts MetaboliteDetector. Unsaved results are lost.",
                "Die Installation lädt die Version herunter, prüft ihre Prüfsumme und startet MetaboliteDetector neu. Nicht gespeicherte Ergebnisse gehen verloren.",
            )
        }
        "If a new version causes trouble, an earlier one can be installed here. All settings are kept." => {
            pick(
                "If a new version causes trouble, go back to an earlier one here. Unsaved results are lost.",
                "Falls eine neue Version Probleme macht, lässt sich hier eine frühere installieren. Nicht gespeicherte Ergebnisse gehen verloren.",
            )
        }
        _ => (TEXTS.iter().find(|text| german && text.0 == english)).map_or(english, |text| text.1),
    }
}

pub struct Updater {
    library: rust_bausteine::update::Updater,
    settings: Settings,
    /// `update.txt` in the user config dir; `None` until `start` (tests) or without one.
    file: Option<PathBuf>,
}

impl Default for Updater {
    fn default() -> Self {
        Self {
            library: rust_bausteine::update::Updater::new(PROGRAM),
            settings: Settings::default(),
            file: None,
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    Some(crate::persist::config_dir()?.join("update.txt"))
}

/// `update.txt` as `key=value` lines. Versions up to 0.2.3 know `auto` and `last_check` and skip the
/// rest; missing, unknown or garbled lines keep their defaults.
fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.lines() {
        match line.trim().split_once('=') {
            Some(("auto", v)) => s.off = v == "0",
            Some(("last_check", v)) => s.last = v.parse().unwrap_or_default(),
            Some(("found", v)) => s.found = v.into(),
            Some(("notes", v)) => s.notes = serde_json::from_str(v).unwrap_or_default(),
            _ => {}
        }
    }
    s
}

fn text_of(s: &Settings) -> String {
    format!(
        "auto={}\nlast_check={}\nfound={}\nnotes={}\n",
        u8::from(!s.off),
        s.last,
        s.found,
        serde_json::Value::from(s.notes.as_str())
    )
}

impl Updater {
    /// At start: loads the settings, removes the files an update replaced, runs the check if it is due.
    pub fn start(&mut self, ctx: &egui::Context) {
        self.file = config_path();
        if let Some(file) = &self.file {
            self.settings = parse(&std::fs::read_to_string(file).unwrap_or_default());
            // GitHub's answer, kept by versions up to 0.2.3.
            std::fs::remove_file(file.with_file_name("releases.json")).ok();
        }
        if let Ok(exe) = std::env::current_exe() {
            remove_previous(&exe);
        }
        // Debug builds never check on their own, so `cargo run` stays offline; neither does a system without a release.
        let off = self.settings.off || !PUBLISHED;
        let settings = Settings {
            off,
            ..self.settings.clone()
        };
        self.library.start(ctx, &settings);
    }

    /// Best effort: without a writable config dir the app only checks again next start.
    fn save(&self) {
        if let Some(file) = &self.file {
            std::fs::create_dir_all(file.parent().unwrap_or(file)).ok();
            md_core::atomic::write(file, text_of(&self.settings)).ok();
        }
    }

    /// The menu bar button that opens the window, shown only while a newer version is known.
    pub fn notice(&mut self, ui: &mut egui::Ui) {
        GERMAN.store(crate::lang::de(), Relaxed);
        self.library.button(ui, &self.settings);
    }

    pub fn menu(&mut self, ui: &mut egui::Ui) {
        if ui
            .button(t("Check for updates…", "Nach Updates suchen…"))
            .on_hover_text(t(
                "Look for a newer version on GitHub",
                "Auf GitHub nach einer neueren Version suchen",
            ))
            .clicked()
        {
            self.library.look(ui.ctx());
        }
        if ui
            .button(t(
                "Install another version…",
                "Andere Version installieren…",
            ))
            .on_hover_text(t(
                "Go back to an earlier version",
                "Zu einer früheren Version zurückgehen",
            ))
            .clicked()
        {
            self.library.list_versions(ui.ctx());
        }
        if ui
            .button(t("What's new?", "Was ist neu?"))
            .on_hover_text(t(
                "The changes of every version",
                "Die Änderungen jeder Version",
            ))
            .clicked()
        {
            self.library.whats_new(ui.ctx());
        }
    }

    /// The switch for the check at start, shown in the About window.
    pub fn auto_switch(&mut self, ui: &mut egui::Ui) {
        let mut auto = !self.settings.off;
        if ui
            .checkbox(
                &mut auto,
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
            self.settings.off = !auto;
            self.save();
        }
    }

    pub fn window(&mut self, ctx: &egui::Context) {
        GERMAN.store(crate::lang::de(), Relaxed);
        // Only the library's window about the program would show the logo.
        let logo = egui::TextureId::default();
        let event = self.library.show(ctx, logo, &mut self.settings);
        if event.is_some() {
            // The switch is re-read from the file, so the one set in another window survives.
            if let Some(Ok(text)) = self.file.as_ref().map(std::fs::read_to_string) {
                self.settings.off = parse(&text).off;
            }
            self.save();
        }
        if let Some(Event::Install(version)) = event {
            self.library.install(ctx, version);
        }
    }

    /// Knows a newer version; `open` shows the window about it.
    #[cfg(test)]
    pub fn demo(open: bool) -> Self {
        let all = include_str!("../../../NEUERUNGEN.md");
        let newest = all.split("## New in ").nth(1).unwrap();
        let notes = newest.split("\n## ").next().unwrap();
        let notes = notes.split_once('\n').unwrap().1;
        let mut updater = Self::default();
        updater.settings.found = "99.0.0".into();
        updater.settings.notes = format!("## New in 99.0.0\n{notes}");
        if open {
            updater.library.open_newer();
        }
        updater
    }
}

/// Removes the files versions up to 0.2.3 kept when they were replaced. After 10 s: until then the
/// previous version may still be checking that this one runs, and Windows locks its exe until it exits.
fn remove_previous(exe: &Path) {
    let previous = previous_files(exe);
    if !previous.is_empty() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            for file in previous {
                std::fs::remove_file(file).ok();
            }
        });
    }
}

/// The previous files next to `exe`.
fn previous_files(exe: &Path) -> Vec<PathBuf> {
    let names = [exe.file_name().unwrap_or_default(), "md-cli".as_ref()];
    let is_previous = |file: &str| {
        names.iter().any(|name| {
            (file.strip_prefix(&*name.to_string_lossy()))
                .is_some_and(|rest| rest == ".old" || rest.starts_with(".previous-"))
        })
    };
    let entries = exe.parent().and_then(|dir| std::fs::read_dir(dir).ok());
    (entries.into_iter().flatten().flatten())
        .filter(|e| is_previous(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect()
}

/// Windows' folder, to start its programs by full path: by name alone Windows would first look in the
/// folder of this program.
pub fn windows_dir() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from)
}

/// Whether an installer put this program here, and then whether it did for all users. The setup
/// registers its folder; the MSI installs into `<LocalAppData>\Programs`, with `ALLUSERS=1` into `<ProgramFiles>`.
fn installed_for_all_users() -> Option<bool> {
    if !PUBLISHED || !cfg!(windows) {
        return None;
    }
    let env = |k| std::env::var(k).ok();
    let exe = std::env::current_exe().ok()?;
    installed_in(
        &exe.to_string_lossy(),
        [(registered_dir(true), true), (registered_dir(false), false)],
        env("LOCALAPPDATA").as_deref(),
        env("ProgramFiles").as_deref(),
    )
}

/// The folder the setup (`packaging/windows.iss`) registered for all users or for this one.
#[cfg(windows)]
fn registered_dir(all_users: bool) -> Option<String> {
    let root = if all_users {
        windows_registry::LOCAL_MACHINE
    } else {
        windows_registry::CURRENT_USER
    };
    root.open(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{0F1BAA10-409F-4E31-9643-8003B9458FCC}_is1")
        .and_then(|key| key.get_string("InstallLocation"))
        .ok()
}

#[cfg(not(windows))]
fn registered_dir(_: bool) -> Option<String> {
    None
}

/// `registered`: the folders the setup registered, each with whether it is for all users.
fn installed_in(
    exe: &str,
    registered: [(Option<String>, bool); 2],
    local_app_data: Option<&str>,
    program_files: Option<&str>,
) -> Option<bool> {
    // Strings, not `Path`, so the Windows rules also run in the Linux tests; NTFS ignores case.
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let dir = norm(exe).rsplit_once('/')?.0.to_owned();
    let installed = |base: Option<&str>, sub: &str| {
        base.is_some_and(|b| !b.is_empty() && dir == format!("{}/{sub}", norm(b)))
    };
    for (registered_dir, all_users) in registered {
        if registered_dir.is_some_and(|d| norm(&d) == dir) {
            return Some(all_users);
        }
    }
    if installed(program_files, "metabolitedetector") {
        return Some(true);
    }
    installed(local_app_data, "programs/metabolitedetector").then_some(false)
}

/// Runs the setup from a fresh temp dir through a hidden helper that waits for this app to exit,
/// then starts the installed exe again. The setup also replaces md-cli and removes an MSI installation.
fn run_setup(data: &[u8], exe: &Path) -> Result<(), String> {
    let nanos = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "MetaboliteDetector-update-{}-{nanos}",
        std::process::id()
    ));
    let setup = dir.join("MetaboliteDetector-Setup.exe");
    std::fs::create_dir(&dir)
        .and_then(|()| std::fs::write(&setup, data))
        .map_err(|e| {
            text!(
                "Could not save {}: {e}",
                "{} konnte nicht gespeichert werden: {e}",
                setup.display()
            )
        })?;
    setup_helper(&dir, &setup, exe)
}

/// Hidden PowerShell that waits for this process to exit, runs the setup, removes the temp dir and
/// starts `exe`. Paths travel as environment variables, so no shell ever parses them.
#[cfg(windows)]
fn setup_helper(dir: &Path, setup: &Path, exe: &Path) -> Result<(), String> {
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = format!(
        "Wait-Process -Id {pid} -Timeout 60 -ErrorAction SilentlyContinue\n\
         Start-Process -FilePath $env:MD_SETUP -Wait -ArgumentList '/SILENT', '/CURRENTUSER', '/NORESTART'\n\
         Remove-Item -LiteralPath $env:MD_DIR -Recurse -Force -ErrorAction SilentlyContinue\n\
         Start-Process -FilePath $env:MD_EXE",
        pid = std::process::id()
    );
    // -EncodedCommand (UTF-16LE, base64) needs no quoting and is not subject to the execution policy.
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    Command::new(windows_dir().join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .env("MD_SETUP", setup)
        .env("MD_DIR", dir)
        .env("MD_EXE", exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| {
            text!(
                "Could not start the installer: {e}",
                "Das Installationsprogramm konnte nicht starten: {e}"
            )
        })
}

#[cfg(not(windows))]
fn setup_helper(_: &Path, _: &Path, _: &Path) -> Result<(), String> {
    Err(text!(
        "The setup runs only on Windows",
        "Das Setup läuft nur unter Windows"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installed_program_is_known_by_its_folder() {
        let local = Some(r"C:\Users\Ana\AppData\Local");
        let pf = Some(r"C:\Program Files\");
        let k = |exe| installed_in(exe, [(None, true), (None, false)], local, pf);
        for (exe, want) in [
            (
                r"C:\Users\Ana\AppData\Local\Programs\MetaboliteDetector\metabolite-detector.exe",
                Some(false),
            ),
            (
                r"c:\users\ana\appdata\local\PROGRAMS\metabolitedetector\metabolite-detector.exe",
                Some(false),
            ),
            (
                r"C:\Program Files\MetaboliteDetector\metabolite-detector.exe",
                Some(true),
            ),
            (
                r"C:\Users\Ana\Downloads\MetaboliteDetector-0.1.1-windows-x64-portable.exe",
                None,
            ),
            // A subfolder of the install dir is not the installer's.
            (
                r"C:\Program Files\MetaboliteDetector\old\metabolite-detector.exe",
                None,
            ),
        ] {
            assert_eq!(k(exe), want, "{exe}");
        }
        // Another folder chosen in the setup, for all users or for one.
        let lab = || Some(r"D:\Lab\".to_owned());
        let k = |exe, all, one| installed_in(exe, [(all, true), (one, false)], local, pf);
        let exe = r"d:\lab\metabolite-detector.exe";
        assert_eq!(k(exe, lab(), None), Some(true));
        assert_eq!(k(exe, None, lab()), Some(false));
        // A portable copy elsewhere stays portable, also beside another program's uninstaller.
        assert_eq!(k(r"D:\Tools\md.exe", lab(), lab()), None);
        assert_eq!(k(r"D:\md.exe", None, None), None);
    }

    #[test]
    fn the_settings_file_works_for_older_versions_too() {
        let old = parse("auto=0\r\nlast_check=1800000000\nfuture=1\ngarbage\n");
        assert_eq!((old.off, old.last), (true, 1_800_000_000));
        assert_eq!(parse(""), Settings::default());
        let s = Settings {
            off: true,
            last: 5,
            found: "0.3.0".into(),
            notes: "## New in 0.3.0\n- **A:** \"b\" = c".into(),
        };
        let text = text_of(&s);
        assert_eq!(parse(&text), s);
        assert!(text.starts_with("auto=0\nlast_check=5\n") && text.lines().count() == 4);
    }

    #[test]
    fn kept_files_of_older_versions_are_found() {
        let dir = std::env::temp_dir().join(format!("md-update-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "app",
            "app.old",
            "app.previous-17",
            "app.older",
            "md-cli.previous-17",
            "notes.old",
        ] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let mut found = previous_files(&dir.join("app"));
        found.sort();
        let kept = ["app.old", "app.previous-17", "md-cli.previous-17"];
        assert_eq!(found, kept.map(|f| dir.join(f)));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// If the library changes one of the texts replaced here, its own would come back unnoticed.
    #[test]
    fn unsaved_results_are_mentioned() {
        let own = |text: &&(&'static str, &str)| translate(text.0).contains("Unsaved results");
        assert_eq!(TEXTS.iter().filter(own).count(), 2);
    }
}
