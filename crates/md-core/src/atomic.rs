//! The one way this program writes a user's file: into a new file beside it that then takes its place,
//! so a failed write or a crash leaves the old file whole.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// `std::fs::write`, but all or nothing.
pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    write_with(path, |w| w.write_all(bytes.as_ref()))
}

/// Replaces `path` with what `fill` writes once all of it is on disk; if anything fails, `path` is
/// as it was. A symlink stays a link to the new contents, and an existing file keeps its rights: one
/// that is read-only or locked is an error.
pub fn write_with(
    path: impl AsRef<Path>,
    fill: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    let path = path.as_ref();
    let rights = match old(path)? {
        Old::Device(f) => return filled(f, fill).map(drop),
        Old::File(rights) => Some(rights),
        Old::Missing => None,
    };
    let target = behind_link(path);
    let (part, file) = new_part(&target)?;
    let write = || {
        if let Some(rights) = rights {
            // Best effort: some file systems (FAT) keep no rights.
            file.set_permissions(rights).ok();
        }
        // Synced before the rename, so a crash cannot leave an empty file under the real name.
        filled(file, fill)?.sync_all()?;
        fs::rename(&part, &target)
    };
    write().inspect_err(|_| {
        fs::remove_file(&part).ok();
    })
}

/// Whether [`write`] could write `path` now, without touching it: for a caller with long work to do first.
pub fn check(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref();
    if let Old::Device(_) = old(path)? {
        return Ok(());
    }
    let (part, file) = new_part(&behind_link(path))?;
    drop(file);
    fs::remove_file(part)
}

/// Whether `name` is a file [`write_with`] left behind when the program was killed; the name it
/// was meant for.
pub fn leftover_of(name: &str) -> Option<&str> {
    let (target, id) = name.strip_suffix(".part")?.rsplit_once('.')?;
    let (pid, n) = id.split_once('-')?;
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (number(pid) && number(n)).then_some(target)
}

/// What is there before a write.
enum Old {
    Missing,
    File(Permissions),
    /// `/dev/null` or a pipe: nothing to keep, and not to be replaced by a file.
    Device(File),
}

fn old(path: &Path) -> io::Result<Old> {
    // Opened as if to overwrite it: the rename alone would also replace a write-protected file.
    match OpenOptions::new().write(true).open(path) {
        Ok(f) => Ok(match f.metadata().ok().filter(|m| m.is_file()) {
            Some(m) => Old::File(m.permissions()),
            None => Old::Device(f),
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Old::Missing),
        Err(e) => Err(e),
    }
}

/// The file a symlink names; the rename would replace the link itself.
fn behind_link(path: &Path) -> PathBuf {
    (path.is_symlink().then(|| fs::canonicalize(path).ok()))
        .flatten()
        .unwrap_or_else(|| path.to_path_buf())
}

/// A new file beside `target`, never an existing one: a foreign or leftover `.part` stays as it is.
fn new_part(target: &Path) -> io::Result<(PathBuf, File)> {
    let mut n = 0;
    loop {
        let mut part = target.as_os_str().to_owned();
        part.push(format!(".{}-{n}.part", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&part) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            file => return Ok((part.into(), file?)),
        }
    }
}

fn filled(
    file: File,
    fill: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<File> {
    let mut w = BufWriter::new(file);
    fill(&mut w)?;
    w.into_inner().map_err(io::IntoInnerError::into_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("md-atomic-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = (fs::read_dir(dir).unwrap())
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_failed_write_leaves_the_old_file_and_no_other() {
        let dir = dir("fail");
        let file = dir.join("a.csv");
        write(&file, "old").unwrap();
        let failed = write_with(&file, |w| {
            w.write_all(&[b'x'; 100_000])?;
            Err(io::Error::other("disk full"))
        });
        assert_eq!(failed.unwrap_err().to_string(), "disk full");
        assert_eq!(fs::read(&file).unwrap(), b"old");
        assert_eq!(names(&dir), ["a.csv"]);

        // Someone else's file under the first name a write would take is not touched.
        let foreign = format!("a.csv.{}-0.part", std::process::id());
        fs::write(dir.join(&foreign), "foreign").unwrap();
        check(&file).unwrap();
        write(&file, "new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(fs::read(dir.join(&foreign)).unwrap(), b"foreign");
        assert_eq!(names(&dir), ["a.csv", foreign.as_str()]);
        assert_eq!(leftover_of(&foreign), Some("a.csv"));
        for other in ["a.csv", "a.part", "a.csv.part", "a.1-x.part", "a.-1.part"] {
            assert_eq!(leftover_of(other), None, "{other}");
        }
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_read_only_file_and_a_missing_folder_are_errors() {
        let dir = dir("denied");
        let file = dir.join("a.csv");
        write(&file, "old").unwrap();
        let writable = fs::metadata(&file).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&file, read_only).unwrap();
        // root may write everything.
        if OpenOptions::new().write(true).open(&file).is_err() {
            assert!(check(&file).is_err() && write(&file, "new").is_err());
            assert_eq!(fs::read(&file).unwrap(), b"old");
        }
        fs::set_permissions(&file, writable).unwrap();
        assert!(check(dir.join("no/a.csv")).is_err());
        assert!(check(&dir).is_err(), "a folder is not a file");
        assert_eq!(names(&dir), ["a.csv"]);
        fs::remove_dir_all(dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn links_rights_and_devices_stay() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = dir("unix");
        let (file, link) = (dir.join("real.csv"), dir.join("link.csv"));
        fs::write(&file, "old").unwrap();
        fs::set_permissions(&file, Permissions::from_mode(0o640)).unwrap();
        symlink("real.csv", &link).unwrap();
        write(&link, "new").unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o640
        );
        write("/dev/null", "gone").unwrap();
        assert!(!fs::metadata("/dev/null").unwrap().is_file());
        fs::remove_dir_all(dir).ok();
    }
}
