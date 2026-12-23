//! Network and file work of the update: fetch the release list, download and verify an asset,
//! put the new binaries in place and start them.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::release::{self, Kind, Release};
use crate::lang::{Msg, msg, tf};

const RELEASES_URL: &str =
    "https://api.github.com/repos/DcBexter/MetaboliteDetector/releases?per_page=100";
/// GitHub's API rejects requests without one.
const USER_AGENT: &str = concat!("MetaboliteDetector/", env!("CARGO_PKG_VERSION"));
/// Largest download accepted; the assets are 10–30 MB, ureq's default cap is 10 MB.
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;

/// HTTPS only, also after GitHub's redirect of a download to its file host. The system's certificates
/// count, so it also works behind virus scanners and proxies that inspect HTTPS.
fn agent(timeout: Duration) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(timeout))
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn get(agent: &ureq::Agent, url: &str, accept: &str) -> Result<Vec<u8>, Msg> {
    let mut response = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", accept)
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(403 | 429) => msg!(
                "GitHub accepts no requests right now. Please try again later.",
                "GitHub nimmt gerade keine Anfragen an. Bitte später noch einmal versuchen."
            ),
            e => msg!(
                "Could not reach {url}: {e}",
                "{url} ist nicht erreichbar: {e}"
            ),
        })?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(|e| {
            msg!(
                "Download from {url} failed: {e}",
                "Download von {url} fehlgeschlagen: {e}"
            )
        })
}

/// All published releases, newest first. GitHub's answer is kept in `cache` for the next start.
pub fn check(cache: Option<&Path>) -> Result<Vec<Release>, Msg> {
    let agent = agent(Duration::from_secs(30));
    let body = get(&agent, RELEASES_URL, "application/vnd.github+json")?;
    let releases = release::parse_releases(&String::from_utf8_lossy(&body))?;
    // Best effort: without it the notice only comes back with the next check.
    if let Some(cache) = cache {
        std::fs::create_dir_all(cache.parent().unwrap_or(cache)).ok();
        crate::persist::write_atomic(cache, &body).ok();
    }
    Ok(releases)
}

/// Downloads the asset for `kind`, checks it against the release's `SHA256SUMS.txt`, installs it
/// and starts the new version; the caller then closes the app. On an error the running version stays
/// installed.
pub fn install(release: &Release, kind: Kind, exe: &Path) -> Result<(), Msg> {
    let name = release::asset_name(kind, &release.version);
    let url = |file: &str| {
        (release.assets.iter())
            .find(|(n, u)| n == file && u.starts_with("https://"))
            .map(|(_, u)| u.clone())
            .ok_or(msg!(
                "The release has no {file}",
                "Die Version enthält keine Datei {file}"
            ))
    };
    let agent = agent(Duration::from_secs(600));
    let octets = "application/octet-stream";
    let sums = get(&agent, &url("SHA256SUMS.txt")?, octets)?;
    let data = get(&agent, &url(&name)?, octets)?;
    release::verify(&data, &String::from_utf8_lossy(&sums), &name)?;
    match kind {
        Kind::Msi { all_users } => install_msi(&data, &name, all_users, exe),
        Kind::Portable => start(exe, &replace_exe(&data, exe)?),
        Kind::Linux => {
            let replaced = replace_from_tar_gz(&data, exe).map_err(|e| {
                let dir = exe.parent().unwrap_or(exe).display();
                msg!(
                    "Could not replace the binaries in {dir}: {e}. Download the update from {}",
                    "Die Programmdateien in {dir} konnten nicht ersetzt werden: {e}. \
                     Das Update von {} herunterladen",
                    release.page
                )
            })?;
            start(exe, &replaced)
        }
    }
}

/// `file` with `suffix` appended to its name (`app.exe` → `app.exe.new`).
fn with_suffix(file: &Path, suffix: &str) -> PathBuf {
    let mut path = OsString::from(file.as_os_str());
    path.push(suffix);
    path.into()
}

/// (replaced file, its previous version, lock on the previous version). The lock lasts until the
/// update is through, so another window's [`remove_previous`] does not delete that version.
type Replaced = (PathBuf, PathBuf, Option<File>);

/// Marks a kept previous file; a number that is new for each update follows. Up to 0.2.1 it was
/// `.old`, which those versions delete as soon as they start.
const PREVIOUS: &str = ".previous-";

/// Removes the previous files an update left, after 10 s: until then the previous version may still
/// be checking that this one runs, and Windows locks its exe until it exits.
pub fn remove_previous(exe: &Path) {
    let previous = previous_files(exe);
    if !previous.is_empty() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            remove_unlocked(&previous);
        });
    }
}

/// Removes `files` except those a running update has locked; a later start removes them.
fn remove_unlocked(files: &[PathBuf]) {
    for file in files {
        let locked = File::open(file)
            .is_ok_and(|open| matches!(open.try_lock(), Err(TryLockError::WouldBlock)));
        if !locked {
            std::fs::remove_file(file).ok();
        }
    }
}

/// The previous files next to `exe`. The names are never used again, so removing them later cannot
/// hit those of the next update.
fn previous_files(exe: &Path) -> Vec<PathBuf> {
    let names = [exe.file_name().unwrap_or_default(), "md-cli".as_ref()];
    let is_previous = |file: &str| {
        names.iter().any(|name| {
            (file.strip_prefix(&*name.to_string_lossy()))
                .is_some_and(|rest| rest == ".old" || rest.starts_with(PREVIOUS))
        })
    };
    let entries = exe.parent().and_then(|dir| std::fs::read_dir(dir).ok());
    (entries.into_iter().flatten().flatten())
        .filter(|e| is_previous(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect()
}

/// Starts the new version of `exe`. If it does not run, the `replaced` files come back, so the user
/// never ends up without a working program.
fn start(exe: &Path, replaced: &[Replaced]) -> Result<(), Msg> {
    // Virus scanners often lock a fresh download for some seconds.
    try_start(exe, 15, Duration::from_secs(1)).map_err(|e| match roll_back(replaced) {
        Ok(()) => msg!(
            "The new version did not start, so the previous one stays installed: {e}",
            "Die neue Version startete nicht, daher bleibt die bisherige installiert: {e}"
        ),
        Err(back) => msg!(
            "The new version did not start: {e}. Please download the program again ({back}).",
            "Die neue Version startete nicht: {e}. Bitte das Programm neu herunterladen ({back})."
        ),
    })
}

/// Tries `tries` times to start `exe`; one that ends with an error right away counts as not started.
fn try_start(exe: &Path, tries: u32, pause: Duration) -> Result<(), Msg> {
    let mut error = Msg::default();
    for _ in 0..tries {
        match Command::new(exe).spawn() {
            Ok(mut child) => {
                std::thread::sleep(pause * 3);
                return match child.try_wait() {
                    Ok(Some(end)) if !end.success() => Err(msg!(
                        "it ended at once ({end})",
                        "sie endete sofort ({end})"
                    )),
                    _ => Ok(()),
                };
            }
            Err(e) => error = e.to_string().into(),
        }
        std::thread::sleep(pause);
    }
    Err(error)
}

/// Puts `<file>.new` in the place of each file and keeps the previous one next to it: Windows lets a
/// running exe be renamed but not overwritten. On an error every file is as before, or the error
/// names what could not be brought back.
fn replace_files(files: &[PathBuf]) -> io::Result<Vec<Replaced>> {
    let nanos = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |d| d.as_nanos());
    let mut replaced = Vec::new();
    for file in files {
        let previous = with_suffix(file, &format!("{PREVIOUS}{nanos}"));
        // Shared, so the file stays readable. Some network drives know no locks; there it goes without.
        let lock = File::open(file)
            .ok()
            .filter(|f| f.try_lock_shared().is_ok());
        let swapped = std::fs::rename(file, &previous).and_then(|()| {
            replaced.push((file.clone(), previous, lock));
            std::fs::rename(with_suffix(file, ".new"), file)
        });
        if let Err(e) = swapped {
            return Err(match roll_back(&replaced) {
                Ok(()) => e,
                Err(back) => join_errors(&e, &back),
            });
        }
    }
    Ok(replaced)
}

fn join_errors(first: &io::Error, second: &io::Error) -> io::Error {
    io::Error::new(first.kind(), format!("{first}; {second}"))
}

/// Brings back what [`replace_files`] replaced, each file on its own: one that fails does not stop
/// the others.
fn roll_back(replaced: &[Replaced]) -> io::Result<()> {
    let mut result = Ok(());
    for (file, previous, _) in replaced {
        // Replaces the new file; if the previous one is gone (virus scanner), the new one stays.
        if let Err(e) = std::fs::rename(previous, file) {
            let e = io::Error::other(tf!(
                "{} could not be brought back from {}: {e}",
                "{} konnte nicht aus {} wiederhergestellt werden: {e}",
                file.display(),
                previous.display()
            ));
            result = Err(match result {
                Ok(()) => e,
                Err(first) => join_errors(&first, &e),
            });
        }
    }
    result
}

/// Runs the MSI from a fresh temp dir through a hidden helper that waits for this app to exit,
/// then starts the installed exe again.
fn install_msi(data: &[u8], name: &str, all_users: bool, exe: &Path) -> Result<(), Msg> {
    let nanos = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "MetaboliteDetector-update-{}-{nanos}",
        std::process::id()
    ));
    let msi = dir.join(name);
    std::fs::create_dir(&dir)
        .and_then(|()| std::fs::write(&msi, data))
        .map_err(|e| {
            msg!(
                "Could not save {}: {e}",
                "{} konnte nicht gespeichert werden: {e}",
                msi.display()
            )
        })?;
    msi_helper(&dir, &msi, all_users, exe)
}

/// Hidden PowerShell that waits for this process to exit, runs msiexec, removes the temp dir and
/// starts `exe`. Paths travel as environment variables, so no shell ever parses them.
#[cfg(windows)]
fn msi_helper(dir: &Path, msi: &Path, all_users: bool, exe: &Path) -> Result<(), Msg> {
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let all = if all_users { " ALLUSERS=1" } else { "" };
    let script = format!(
        "Wait-Process -Id {pid} -Timeout 60 -ErrorAction SilentlyContinue\n\
         Start-Process msiexec.exe -Wait -ArgumentList ('/i \"{{0}}\" /passive /norestart{all}' -f $env:MD_MSI)\n\
         Remove-Item -LiteralPath $env:MD_DIR -Recurse -Force -ErrorAction SilentlyContinue\n\
         Start-Process -FilePath $env:MD_EXE",
        pid = std::process::id()
    );
    // -EncodedCommand (UTF-16LE, base64) needs no quoting and is not subject to the execution policy.
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .env("MD_MSI", msi)
        .env("MD_DIR", dir)
        .env("MD_EXE", exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| {
            msg!(
                "Could not start the installer: {e}",
                "Das Installationsprogramm konnte nicht starten: {e}"
            )
        })
}

#[cfg(not(windows))]
fn msi_helper(_: &Path, _: &Path, _: bool, _: &Path) -> Result<(), Msg> {
    Err(msg!(
        "The MSI installs only on Windows",
        "Das MSI installiert nur unter Windows"
    ))
}

/// Replaces the portable exe.
fn replace_exe(data: &[u8], exe: &Path) -> Result<Vec<Replaced>, Msg> {
    let new = with_suffix(exe, ".new");
    std::fs::write(&new, data)
        .and_then(|()| replace_files(&[exe.to_owned()]))
        .map_err(|e| {
            std::fs::remove_file(&new).ok();
            msg!(
                "Could not replace {}: {e}",
                "{} konnte nicht ersetzt werden: {e}",
                exe.display()
            )
        })
}

/// Replaces `exe` and, if it exists, `md-cli` next to it with `metabolite-detector` and `md-cli`
/// from the release tar.gz (`MetaboliteDetector-X.Y.Z-linux-x64/<file>`). All are written as
/// `<file>.new` before any is swapped in, so on an error nothing changes.
fn replace_from_tar_gz(archive: &[u8], exe: &Path) -> io::Result<Vec<Replaced>> {
    let cli = exe.with_file_name("md-cli");
    let mut targets = vec![("metabolite-detector", exe.to_path_buf())];
    if cli.exists() {
        targets.push(("md-cli", cli));
    }
    let written = write_new(archive, &targets);
    let files: Vec<PathBuf> = targets.into_iter().map(|(_, path)| path).collect();
    written
        .and_then(|()| replace_files(&files))
        .inspect_err(|_| {
            for file in &files {
                std::fs::remove_file(with_suffix(file, ".new")).ok();
            }
        })
}

/// Writes the file for each (name in the archive, target) to `<target>.new`; a missing one is an error.
fn write_new(archive: &[u8], targets: &[(&str, PathBuf)]) -> io::Result<()> {
    let mut missing: Vec<_> = targets.iter().collect();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        // Only regular files exactly one folder down; the names written are ours, never the archive's.
        let wanted = missing.iter().position(|(name, _)| {
            path.components().count() == 2 && path.file_name() == Some(name.as_ref())
        });
        let Some(i) = wanted.filter(|_| entry.header().entry_type().is_file()) else {
            continue;
        };
        let (_, target) = missing.swap_remove(i);
        let new = with_suffix(target, ".new");
        let mut out = File::create(&new)?;
        io::copy(&mut entry, &mut out)?;
        // The new binary keeps the mode of the one it replaces, never the archive's.
        out.set_permissions(std::fs::metadata(target)?.permissions())?;
    }
    match missing.first() {
        Some((name, _)) => Err(io::Error::other(tf!(
            "the archive has no {name}",
            "das Archiv enthält kein {name}"
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tar.gz like the release workflow's, with `files` under one top folder.
    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            let path = format!("MetaboliteDetector-0.1.2-linux-x64/{name}");
            tar.append_data(&mut header, path, *data).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("md-update-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn linux_binaries_are_replaced_from_the_tar_gz() {
        let dir = folder("replace");
        let (exe, cli) = (dir.join("metabolite-detector"), dir.join("md-cli"));
        std::fs::write(&exe, "old app").unwrap();
        std::fs::write(&cli, "old cli").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o750);
            std::fs::set_permissions(&exe, mode).unwrap();
        }
        let data = archive(&[
            ("README.md", b"readme"),
            ("metabolite-detector", b"new app"),
            ("md-cli", b"new cli"),
        ]);
        replace_from_tar_gz(&data, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new app");
        assert_eq!(std::fs::read(&cli).unwrap(), b"new cli");
        assert!(!dir.join("README.md").exists());
        assert!(!with_suffix(&exe, ".new").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&exe).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o750);
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_previous_version_comes_back() {
        let dir = folder("back");
        let files = [dir.join("app"), dir.join("md-cli")];
        for f in &files {
            std::fs::write(f, "old").unwrap();
        }
        // The second file has no new version, so the first one is restored as well.
        std::fs::write(with_suffix(&files[0], ".new"), "new").unwrap();
        assert!(replace_files(&files).is_err());
        let read = |f: &PathBuf| std::fs::read_to_string(f).unwrap();
        assert_eq!(files.each_ref().map(read), ["old", "old"]);

        for f in &files {
            std::fs::write(with_suffix(f, ".new"), "new").unwrap();
        }
        let replaced = replace_files(&files).unwrap();
        assert_eq!(files.each_ref().map(read), ["new", "new"]);
        roll_back(&replaced).unwrap();
        assert_eq!(files.each_ref().map(read), ["old", "old"]);
        // Nothing replaced: the file in place is not deleted.
        assert!(roll_back(&replaced).is_err());
        assert_eq!(read(&files[0]), "old");

        // One missing file is reported by name and does not keep the other from coming back.
        for f in &files {
            std::fs::write(with_suffix(f, ".new"), "new").unwrap();
        }
        let replaced = replace_files(&files).unwrap();
        std::fs::remove_file(&replaced[0].1).unwrap();
        let error = roll_back(&replaced).unwrap_err().to_string();
        assert!(error.contains("app.previous-") && !error.contains("md-cli"));
        assert_eq!(files.each_ref().map(read), ["new", "old"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn kept_files_are_found_and_never_share_a_name() {
        let dir = folder("kept");
        let exe = dir.join("app");
        for f in ["app", "app.new", "app.old", "app.older", "notes.old"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let first = replace_files(std::slice::from_ref(&exe))
            .unwrap()
            .remove(0)
            .1;
        std::fs::write(with_suffix(&exe, ".new"), "").unwrap();
        std::thread::sleep(Duration::from_millis(1));
        let second = replace_files(std::slice::from_ref(&exe))
            .unwrap()
            .remove(0)
            .1;
        assert_ne!(first, second);
        // 0.2.1 deletes this one at its start, so it must not be the way back.
        assert_ne!(second, with_suffix(&exe, ".old"));
        let mut found = previous_files(&exe);
        found.sort();
        assert_eq!(found, [with_suffix(&exe, ".old"), first, second]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_running_update_keeps_its_way_back() {
        let dir = folder("held");
        let exe = dir.join("app");
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(with_suffix(&exe, ".new"), "new").unwrap();
        let replaced = replace_files(std::slice::from_ref(&exe)).unwrap();
        // Another window starts now and cleans up.
        remove_unlocked(&previous_files(&exe));
        roll_back(&replaced).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        drop(replaced);

        std::fs::write(with_suffix(&exe, ".new"), "new").unwrap();
        drop(replace_files(std::slice::from_ref(&exe)).unwrap());
        remove_unlocked(&previous_files(&exe));
        assert!(previous_files(&exe).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_failed_start_is_reported() {
        assert!(try_start(Path::new("no-such-metabolite-detector"), 2, Duration::ZERO).is_err());
        // Starts, but ends with an error right away.
        let fails = if cfg!(windows) { "where.exe" } else { "false" };
        assert!(try_start(Path::new(fails), 1, Duration::from_millis(300)).is_err());
    }

    #[test]
    fn md_cli_is_only_replaced_where_it_was() {
        let dir = folder("no-cli");
        let exe = dir.join("metabolite-detector");
        std::fs::write(&exe, "old app").unwrap();
        let data = archive(&[("metabolite-detector", b"new app"), ("md-cli", b"cli")]);
        replace_from_tar_gz(&data, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new app");
        assert!(!dir.join("md-cli").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn incomplete_archive_changes_nothing() {
        let dir = folder("incomplete");
        let (exe, cli) = (dir.join("metabolite-detector"), dir.join("md-cli"));
        std::fs::write(&exe, "old app").unwrap();
        std::fs::write(&cli, "old cli").unwrap();
        // The app is there but md-cli is not; and a garbled archive.
        let data = archive(&[("metabolite-detector", b"new app")]);
        assert!(replace_from_tar_gz(&data, &exe).is_err());
        assert!(replace_from_tar_gz(b"not a tar.gz", &exe).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old app");
        assert_eq!(std::fs::read(&cli).unwrap(), b"old cli");
        assert!(!with_suffix(&exe, ".new").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn deeper_or_misplaced_entries_are_ignored() {
        let dir = folder("nested");
        let exe = dir.join("metabolite-detector");
        std::fs::write(&exe, "old app").unwrap();
        let data = archive(&[("sub/metabolite-detector", b"evil")]);
        assert!(replace_from_tar_gz(&data, &exe).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old app");
        std::fs::remove_dir_all(&dir).ok();
    }
}
