//! The one way this program writes a user's file: into a new file beside it that then takes its place,
//! so a failed write or a crash leaves the old file whole. Limits: docs/architecture.md, "Spectrum normalisation and export".

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

/// `std::fs::write`, but all or nothing.
pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    write_with(path, |w| w.write_all(bytes.as_ref()))
}

/// Replaces `path` with what `fill` writes once all of it is on disk; if anything fails, `path` is
/// as it was, or the error names the file with the new contents. A symlink stays a link to the new
/// contents, and an existing file keeps its rights: one that is read-only or locked is an error.
///
/// Not kept: the owner, other hard links, Unix ACLs, and a symlink to nothing (it becomes the file).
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
    let exists = rights.is_some();
    let write = || {
        if let Some(rights) = rights {
            // Best effort: some file systems (FAT) keep no rights.
            file.set_permissions(rights).ok();
        }
        // Synced before the rename, so a crash cannot leave an empty file under the real name.
        filled(file, fill)?.sync_all()?;
        match exists {
            true => replace(&part, &target),
            false => fs::rename(&part, &target),
        }
    };
    write().inspect_err(|_| {
        fs::remove_file(&part).ok();
    })
}

/// Puts `part` in the place of the file `target`, which keeps its rights.
#[cfg(not(windows))]
use std::fs::rename as replace;

/// Puts `part` in the place of the file `target`, which keeps its rights (ACL), creation time and
/// alternate streams; a rename would give it those of a new file in the folder.
#[cfg(windows)]
fn replace(part: &Path, target: &Path) -> io::Result<()> {
    let names = target.to_str().zip(part.to_str());
    if names.is_some_and(|(target, part)| {
        winsafe::ReplaceFile(target, part, None, winsafe::co::REPLACEFILE::default()).is_ok()
    }) {
        return Ok(());
    }
    // Some file systems cannot do that (network drives), nor can a file another program is reading.
    // Then `target` is overwritten in place, from a file that stays until all of it is written. Under
    // a name of its own: a `.part` is a leftover that may be deleted.
    let new = part.with_extension("new");
    fs::rename(part, &new)?;
    overwrite(&new, target).map_err(|e| {
        let text = format!("{e}. The new contents are in {}", new.display());
        io::Error::new(e.kind(), text)
    })?;
    fs::remove_file(&new).ok();
    Ok(())
}

#[cfg(windows)]
fn overwrite(new: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    // A half-done replacement can have taken `target` away.
    if !target.try_exists()? {
        return fs::rename(new, target);
    }
    let mut from = File::open(new)?;
    // No second writer at the same time.
    let mut to = open(
        OpenOptions::new().write(true).share_mode(FILE_SHARE_READ),
        target,
    )?;
    to.set_len(0)?;
    io::copy(&mut from, &mut to)?;
    to.sync_all()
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
    match open(OpenOptions::new().write(true), path) {
        Ok(f) => Ok(match f.metadata().ok().filter(|m| m.is_file()) {
            Some(m) => Old::File(m.permissions()),
            None => Old::Device(f),
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Old::Missing),
        Err(e) => Err(e),
    }
}

/// Opens `path`. What has the file for a moment only (a virus scanner, another [`write`]) is waited
/// for, up to 0.2 s.
fn open(options: &OpenOptions, path: &Path) -> io::Result<File> {
    const SHARING_VIOLATION: i32 = 32;
    for _ in 0..20 {
        match options.open(path) {
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(SHARING_VIOLATION) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            file => return file,
        }
    }
    options.open(path)
}

/// The file a symlink names; the rename would replace the link itself.
fn behind_link(path: &Path) -> PathBuf {
    (path.is_symlink().then(|| fs::canonicalize(path).ok()))
        .flatten()
        .unwrap_or_else(|| path.to_path_buf())
}

/// A new file beside `target`, never an existing one: a foreign or leftover `.part` stays as it is.
/// Each name is used once, so nobody cleans up the file of another write.
fn new_part(target: &Path) -> io::Result<(PathBuf, File)> {
    loop {
        let n = NEXT_PART.fetch_add(1, Relaxed);
        let mut part = target.as_os_str().to_owned();
        part.push(format!(".{}-{n}.part", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&part) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            file => return Ok((part.into(), file?)),
        }
    }
}

static NEXT_PART: AtomicUsize = AtomicUsize::new(0);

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

        // Someone else's files under the next names a write would take are not touched. More than one:
        // the other tests take names too.
        let next = NEXT_PART.load(Relaxed);
        let foreign = [(); 100].map(|()| "foreign");
        let part = |n: usize| format!("a.csv.{}-{}.part", std::process::id(), next + n);
        for (n, text) in foreign.iter().enumerate() {
            fs::write(dir.join(part(n)), text).unwrap();
        }
        check(&file).unwrap();
        write(&file, "new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        let after = std::array::from_fn(|n| fs::read_to_string(dir.join(part(n))).unwrap());
        assert_eq!(foreign, after.each_ref().map(String::as_str));
        assert_eq!(names(&dir).len(), 1 + foreign.len());
        assert_eq!(leftover_of(&part(0)), Some("a.csv"));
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

    /// The rights of `file` as Windows prints them; `args` change them first. Accounts are given as
    /// SID (`*S-1-…`), so this works in every language of Windows.
    #[cfg(windows)]
    fn icacls(file: &Path, args: &[&str]) -> String {
        let run = |args: &[&str]| {
            let out = std::process::Command::new("icacls")
                .arg(file)
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        if !args.is_empty() {
            run(args);
        }
        run(&[])
    }

    #[cfg(windows)]
    #[test]
    fn windows_rights_stay() {
        let user = std::process::Command::new("whoami")
            .args(["/user", "/fo", "csv", "/nh"])
            .output()
            .unwrap();
        let user = String::from_utf8_lossy(&user.stdout).into_owned();
        let sid = user.trim().rsplit('"').nth(1).unwrap();
        let dir = dir("acl");
        // From the folder; only this user, with all rights or without the one to delete.
        for (name, right) in [
            ("a.csv", None),
            ("b.csv", Some("F")),
            ("c.csv", Some("(R,W)")),
        ] {
            let file = dir.join(name);
            fs::write(&file, "old").unwrap();
            let grant = right.map(|r| format!("*{sid}:{r}"));
            let rights = match &grant {
                Some(grant) => icacls(&file, &["/inheritance:r", "/grant:r", grant]),
                None => icacls(&file, &[]),
            };
            assert_eq!(rights.contains("(I)"), right.is_none(), "{rights}");
            let created = fs::metadata(&file).unwrap().created().unwrap();
            write(&file, "new").unwrap();
            assert_eq!(fs::read(&file).unwrap(), b"new");
            assert_eq!(icacls(&file, &[]), rights);
            assert_eq!(fs::metadata(&file).unwrap().created().unwrap(), created);
            icacls(&file, &["/reset"]); // so that it can be deleted
        }
        assert_eq!(names(&dir), ["a.csv", "b.csv", "c.csv"]);
        fs::remove_dir_all(dir).ok();
    }

    /// A file another program has open can be written, but not replaced.
    #[cfg(windows)]
    #[test]
    fn an_open_file_is_overwritten_or_the_new_contents_stay() {
        use std::os::windows::fs::OpenOptionsExt;
        const READ_AND_WRITE: u32 = 3;
        let dir = dir("open");
        let file = dir.join("a.csv");
        fs::write(&file, "old and longer").unwrap();
        let open =
            |options: &mut OpenOptions| options.share_mode(READ_AND_WRITE).open(&file).unwrap();
        let reader = open(OpenOptions::new().read(true));
        write(&file, "new").unwrap();
        drop(reader);
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(names(&dir), ["a.csv"]);

        let writer = open(OpenOptions::new().write(true));
        let error = write(&file, "newer").unwrap_err().to_string();
        drop(writer);
        assert_eq!(fs::read(&file).unwrap(), b"new");
        let kept = names(&dir).pop().unwrap();
        assert!(error.contains(&kept), "{error}");
        assert_eq!(leftover_of(&kept), None, "nobody deletes it");
        assert_eq!(fs::read(dir.join(&kept)).unwrap(), b"newer");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn writers_at_the_same_time_leave_the_whole_file_of_one() {
        let dir = dir("race");
        let file = dir.join("a.csv");
        let size = |n: u8| 10_000 * usize::from(n - b'a' + 1);
        write(&file, "old").unwrap();
        std::thread::scope(|s| {
            for n in b'a'..b'i' {
                let file = &file;
                s.spawn(move || {
                    for _ in 0..5 {
                        // Under such load a write can fail; it then says so.
                        write(file, vec![n; size(n)]).ok();
                    }
                });
            }
        });
        let end = fs::read(&file).unwrap();
        assert_eq!(end, vec![end[0]; size(end[0])]);
        assert!(names(&dir).iter().all(|n| leftover_of(n).is_none()));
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
