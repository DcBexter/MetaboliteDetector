//! The one way this program writes a user's file: into a new file beside it that then takes its place,
//! so a failed write or a crash leaves the old file whole. Limits: docs/architecture.md, "Spectrum normalisation and export".

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, BufWriter, Seek, Write};
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

#[cfg(windows)]
const FILE_SHARE_READ: u32 = 1;

/// `std::fs::write`, but all or nothing.
pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    write_with(path, |w| w.write_all(bytes.as_ref()))
}

/// Replaces `path` with what `fill` writes once all of it is on disk; if `fill` fails, `path` is as it
/// was. A symlink stays a link to the new contents. An existing file keeps its rights, and who may not
/// read it cannot read the new contents on their way either; one that is read-only or locked is an error.
///
/// Not kept: the owner (on Unix also the group), other hard links, Unix ACLs, and a symlink to nothing
/// (it becomes the file).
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
    let in_place = cfg!(windows) && rights.is_some();
    let (part, file) = new_part(&target, rights)?;
    let write = || {
        let file = filled(file, fill)?;
        // Synced before the rename, so a crash cannot leave an empty file under the real name.
        file.sync_all()?;
        match &part {
            Some(part) => match fs::rename(part, &target) {
                Err(_) if in_place => overwrite(file, &target),
                done => done,
            },
            None => overwrite(file, &target),
        }
    };
    let done = write();
    if let Some(part) = part {
        remove(&part);
    }
    done
}

/// Writes `new` into the file `target`: for one that another program has open, or that has rights a new
/// file cannot get. A crash or a lost drive in here can leave it half written.
fn overwrite(mut new: File, target: &Path) -> io::Result<()> {
    let mut options = OpenOptions::new();
    #[cfg(windows)]
    options.share_mode(FILE_SHARE_READ); // no second writer at the same time
    let mut to = open(options.write(true), target)?;
    let size = new.metadata()?.len();
    // Room for all of it first, so that a full disk is an error before the old contents are touched.
    if to.metadata()?.len() < size {
        to.set_len(size)?;
    }
    new.rewind()?;
    io::copy(&mut new, &mut to)?;
    to.set_len(size)?;
    to.sync_all()
}

/// Whether [`write`] could write `path` now, without changing it: for a caller with long work to do first.
pub fn check(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref();
    let rights = match old(path)? {
        Old::Device(_) => return Ok(()),
        Old::File(_) if cfg!(windows) => return Ok(()), // written in place if need be
        Old::File(rights) => Some(rights),
        Old::Missing => None,
    };
    if let (Some(part), _) = new_part(&behind_link(path), rights)? {
        remove(&part);
    }
    Ok(())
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
        Ok(f) => Ok(match f.metadata().ok().filter(fs::Metadata::is_file) {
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

/// An empty file for the new contents of `target`, which has `rights` if it exists: no one who may not
/// read `target` can read this file. Its path if it can take the place of `target` by a rename.
#[cfg(not(windows))]
fn new_part(target: &Path, rights: Option<Permissions>) -> io::Result<(Option<PathBuf>, File)> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    if let Some(rights) = &rights {
        options.mode(rights.mode());
    }
    let (part, file) = beside(target, |p| options.open(p))?;
    if let Some(rights) = rights {
        // What the umask took away. Best effort: some file systems (FAT) keep no rights.
        file.set_permissions(rights).ok();
    }
    Ok((Some(part), file))
}

// As above. The rights are an ACL here, which `std` cannot set: see `twin`.
#[cfg(windows)]
fn new_part(target: &Path, rights: Option<Permissions>) -> io::Result<(Option<PathBuf>, File)> {
    if rights.is_none() || !has_acls(target) {
        // The rights of the folder.
        return beside(target, |p| File::create_new(p)).map(|(part, file)| (Some(part), file));
    }
    if let Some((part, file)) = twin(target) {
        return Ok((Some(part), file));
    }
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
    let mut hidden = OpenOptions::new();
    hidden.read(true).write(true).create_new(true);
    // Nobody else can open it, and it is gone with this program.
    (hidden.share_mode(0)).custom_flags(FILE_FLAG_DELETE_ON_CLOSE);
    let (_, file) = beside(&std::env::temp_dir().join("md"), |p| hidden.open(p))?;
    Ok((None, file))
}

/// An empty file beside `target` with its rights (ACL), creation time and alternate streams, open for
/// this program only. `ReplaceFileW` gives them to the file that takes the place of another, here of a
/// second name (hard link) of `target`, which itself stays as it is.
#[cfg(windows)]
fn twin(target: &Path) -> Option<(PathBuf, File)> {
    const DELETE: u32 = 0x1_0000;
    const FILE_SHARE_DELETE: u32 = 4;
    // Who may not delete `target` could not get rid of its second name.
    drop(open(OpenOptions::new().access_mode(DELETE), target).ok()?);
    let (empty, file) = beside(target, |p| File::create_new(p)).ok()?;
    drop(file);
    let (part, ()) = (beside(target, |p| fs::hard_link(target, p)))
        .inspect_err(|_| remove(&empty))
        .ok()?;
    let own = || {
        winsafe::ReplaceFile(part.to_str()?, empty.to_str()?, None, Default::default()).ok()?;
        // An error if anyone has opened it when it still had the rights of the folder.
        let mut only_here = OpenOptions::new();
        (only_here.read(true).write(true)).share_mode(FILE_SHARE_DELETE);
        open(&only_here, &part).ok()
    };
    let file = own();
    if file.is_none() {
        remove(&empty);
        remove(&part);
    }
    Some((part, file?))
}

/// Whether files on the drive of `path` have rights of their own; not so on FAT and exFAT (USB sticks).
#[cfg(windows)]
fn has_acls(path: &Path) -> bool {
    let mut flags = winsafe::co::FILE_VOL::default();
    let known = path.to_str().is_some_and(|path| {
        winsafe::GetVolumePathName(path)
            .and_then(|root| {
                winsafe::GetVolumeInformation(Some(&root), None, None, None, Some(&mut flags), None)
            })
            .is_ok()
    });
    !known || flags.has(winsafe::co::FILE_VOL::PERSISTENT_ACLS)
}

fn remove(part: &Path) {
    fs::remove_file(part).ok();
}

/// What `make` makes under a new name beside `target`, never under an existing one: a foreign or
/// leftover `.part` stays as it is. Each name is used once, so nobody cleans up the file of another write.
fn beside<T>(target: &Path, make: impl Fn(&Path) -> io::Result<T>) -> io::Result<(PathBuf, T)> {
    loop {
        let n = NEXT_PART.fetch_add(1, Relaxed);
        let mut part = target.as_os_str().to_owned();
        part.push(format!(".{}-{n}.part", std::process::id()));
        let part = PathBuf::from(part);
        match make(&part) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            made => return made.map(|made| (part, made)),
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
        // Rights a file takes from its folder: not every temporary folder has some (GitHub's has none).
        icacls(&dir, &["/grant", &format!("*{sid}:(OI)(CI)F")]);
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
            let stream = dir.join(format!("{name}:note"));
            fs::write(&stream, "kept").unwrap();
            let created = fs::metadata(&file).unwrap().created().unwrap();
            write_with(&file, |w| {
                w.write_all(b"new")?;
                w.flush()?;
                // The rights are there before the contents, and until the end nobody else reads them.
                match names(&dir).iter().find(|n| leftover_of(n) == Some(name)) {
                    Some(part) => {
                        let part = dir.join(part);
                        let shown = rights.replace(file.to_str().unwrap(), part.to_str().unwrap());
                        let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
                        assert_eq!(words(&icacls(&part, &[])), words(&shown));
                        assert_eq!(File::open(&part).unwrap_err().raw_os_error(), Some(32));
                    }
                    // Without the right to delete, unless the folder gives it.
                    None => assert_eq!(name, "c.csv"),
                }
                Ok(())
            })
            .unwrap();
            assert_eq!(fs::read(&file).unwrap(), b"new");
            assert_eq!(fs::read(&stream).unwrap(), b"kept");
            assert_eq!(icacls(&file, &[]), rights);
            assert_eq!(fs::metadata(&file).unwrap().created().unwrap(), created);
            icacls(&file, &["/reset"]); // so that it can be deleted
        }
        assert_eq!(names(&dir), ["a.csv", "b.csv", "c.csv"]);
        fs::remove_dir_all(dir).ok();
    }

    /// A file another program reads can be written, but not replaced; one it writes is an error.
    #[cfg(windows)]
    #[test]
    fn an_open_file_is_overwritten_or_stays() {
        const READ_AND_WRITE: u32 = 3;
        let dir = dir("open");
        let file = dir.join("a.csv");
        fs::write(&file, "old and longer").unwrap();
        let open =
            |options: &mut OpenOptions| options.share_mode(READ_AND_WRITE).open(&file).unwrap();
        for new in ["new", "new and much longer"] {
            let reader = open(OpenOptions::new().read(true));
            write_with(&file, |w| {
                w.write_all(new.as_bytes())?;
                w.flush()?;
                assert_eq!(
                    names(&dir),
                    ["a.csv"],
                    "nothing with the rights of the folder"
                );
                let temp = std::env::temp_dir();
                let hidden = format!("md.{}-", std::process::id());
                let mut hidden = names(&temp).into_iter().filter(|n| n.starts_with(&hidden));
                let hidden = hidden.next().expect("the new contents");
                assert!(File::open(temp.join(hidden)).is_err());
                Ok(())
            })
            .unwrap();
            drop(reader);
            assert_eq!(fs::read_to_string(&file).unwrap(), new);
        }

        // Opened by the other program only while the new contents are written.
        for (new, options) in [
            ("newer", OpenOptions::new().read(true)),
            ("lost", OpenOptions::new().write(true)),
        ] {
            let mut other = None;
            let done = write_with(&file, |w| {
                other = Some(open(options));
                w.write_all(new.as_bytes())
            });
            assert_eq!(done.is_ok(), new == "newer", "{done:?}");
            drop(other);
            assert_eq!(fs::read(&file).unwrap(), b"newer");
            assert_eq!(names(&dir), ["a.csv"]);
        }
        fs::remove_dir_all(dir).ok();
    }

    /// `ReplaceFileW` cannot do such a path.
    #[cfg(windows)]
    #[test]
    fn a_file_with_a_long_path_is_overwritten() {
        let dir = dir("long");
        let deep = dir.join("d".repeat(150)).join("d".repeat(150));
        fs::create_dir_all(&deep).unwrap();
        let file = deep.join("a.csv");
        for text in ["old", "new"] {
            write(&file, text).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
            assert_eq!(names(&deep), ["a.csv"]);
        }
        fs::remove_dir_all(dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn a_file_locked_for_a_moment_is_waited_for() {
        use std::time::Instant;
        let dir = dir("wait");
        let file = dir.join("a.csv");
        fs::write(&file, "old").unwrap();
        let lock = || OpenOptions::new().read(true).share_mode(0).open(&file);
        let locked = lock().unwrap();
        let start = Instant::now();
        assert_eq!(write(&file, "new").unwrap_err().raw_os_error(), Some(32));
        assert!(start.elapsed() >= Duration::from_millis(100));
        drop(locked);
        // On a busy machine the lock can last longer than the wait, but not every time.
        let written = (0..20).any(|_| {
            let locked = lock().unwrap();
            std::thread::scope(|s| {
                s.spawn(move || {
                    std::thread::sleep(Duration::from_millis(30));
                    drop(locked);
                });
                write(&file, "new").is_ok()
            })
        });
        assert!(written);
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
        write_with(&link, |w| {
            // The new contents never have wider rights than the old ones.
            let part = names(&dir).into_iter().find(|n| leftover_of(n).is_some());
            let part = fs::metadata(dir.join(part.unwrap())).unwrap();
            assert_eq!(part.permissions().mode() & 0o777, 0o640);
            w.write_all(b"new")
        })
        .unwrap();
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
