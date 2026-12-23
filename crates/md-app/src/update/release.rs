//! Pure parts of the update: which release is newer, which asset fits, how the app was installed,
//! and the saved update settings.

use std::path::Path;

use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::lang::{Msg, msg};

/// A published release.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// Day of publication, `YYYY-MM-DD`.
    pub date: String,
    /// What changed, in Markdown.
    pub notes: String,
    /// Release page on GitHub, for a manual download.
    pub page: String,
    /// (file name, download URL) of every asset.
    pub assets: Vec<(String, String)>,
}

impl Release {
    /// Whether this release can be installed over the running version `current`.
    pub fn installs_over(&self, kind: Kind, current: &Version) -> bool {
        let name = asset_name(kind, &self.version);
        // An older MSI refuses to replace a newer version before this one.
        let allowed = !matches!(kind, Kind::Msi { .. })
            || self.version > *current
            || self.version >= Version::new(0, 2, 2);
        allowed && self.assets.iter().any(|(n, _)| *n == name)
    }
}

/// All releases in the GitHub releases JSON, newest first; drafts are skipped, pre-releases count
/// (every release so far is one).
pub fn releases(json: &str) -> Result<Vec<Release>, Msg> {
    let list: Value = serde_json::from_str(json).map_err(|e| {
        msg!(
            "Unreadable release list: {e}",
            "Unlesbare Versionsliste: {e}"
        )
    })?;
    let list = list.as_array().ok_or_else(|| {
        msg!(
            "Unexpected release list from GitHub",
            "Unerwartete Versionsliste von GitHub"
        )
    })?;
    let mut all: Vec<Release> = (list.iter())
        .filter(|r| r["draft"].as_bool() == Some(false))
        .filter_map(release)
        .collect();
    all.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(all)
}

/// One entry of the list; `None` for a tag that is not `vX.Y.Z[-pre]`.
fn release(r: &Value) -> Option<Release> {
    let tag = r["tag_name"].as_str()?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    let assets = (r["assets"].as_array()?.iter())
        .filter_map(|a| {
            let name = a["name"].as_str()?;
            Some((
                name.to_owned(),
                a["browser_download_url"].as_str()?.to_owned(),
            ))
        })
        .collect();
    let page = r["html_url"].as_str()?.to_owned();
    let date = r["published_at"].as_str().and_then(|d| d.get(..10));
    Some(Release {
        version,
        date: date.unwrap_or_default().to_owned(),
        notes: r["body"].as_str().unwrap_or_default().to_owned(),
        page,
        assets,
    })
}

/// The SHA-256 of `name` in a `sha256sum` listing (`<hex>  <name>`; `*` marks binary mode).
pub fn expected_sum<'a>(sums: &'a str, name: &str) -> Option<&'a str> {
    sums.lines().find_map(|line| {
        let (hex, file) = line.trim_end().split_once(' ')?;
        let file = file.strip_prefix([' ', '*']).unwrap_or(file);
        let valid = hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        (valid && file == name).then_some(hex)
    })
}

/// Accepts `data` only if `SHA256SUMS.txt` of the same release lists `name` with its exact hash.
pub fn verify(data: &[u8], sums: &str, name: &str) -> Result<(), Msg> {
    let expected = expected_sum(sums, name).ok_or(msg!(
        "SHA256SUMS.txt does not list {name}",
        "SHA256SUMS.txt führt {name} nicht auf"
    ))?;
    let actual: String = Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(msg!(
            "The checksum of {name} does not match; nothing was installed.",
            "Die Prüfsumme von {name} stimmt nicht; nichts wurde installiert."
        ))
    }
}

/// How the running app was installed, which decides the asset and the way it is replaced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The MSI; `all_users` when an admin installed it under Program Files (`ALLUSERS=1`).
    Msi {
        all_users: bool,
    },
    Portable,
    Linux,
}

/// The one asset name accepted for `kind`, as the release workflow names it.
pub fn asset_name(kind: Kind, version: &Version) -> String {
    let suffix = match kind {
        Kind::Msi { .. } => "windows-x64.msi",
        Kind::Portable => "windows-x64-portable.exe",
        Kind::Linux => "linux-x64.tar.gz",
    };
    format!("MetaboliteDetector-{version}-{suffix}")
}

/// The install kind from the exe path: the MSI installs into `<LocalAppData>\Programs` (per user)
/// or `<ProgramFiles>` (per machine); any other place on Windows is the portable exe. `None` where
/// no asset is published (macOS).
pub fn kind(
    os: &str,
    exe: &str,
    local_app_data: Option<&str>,
    program_files: Option<&str>,
) -> Option<Kind> {
    // Strings, not `Path`, so the Windows rules also run in the Linux tests; NTFS ignores case.
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let dir = norm(exe).rsplit_once('/')?.0.to_owned();
    let installed = |base: Option<&str>, sub: &str| {
        base.is_some_and(|b| !b.is_empty() && dir == format!("{}/{sub}", norm(b)))
    };
    match os {
        "linux" => Some(Kind::Linux),
        "windows" if installed(local_app_data, "programs/metabolitedetector") => {
            Some(Kind::Msi { all_users: false })
        }
        "windows" if installed(program_files, "metabolitedetector") => {
            Some(Kind::Msi { all_users: true })
        }
        "windows" => Some(Kind::Portable),
        _ => None,
    }
}

/// Seconds between automatic checks.
const INTERVAL: u64 = 6 * 60 * 60;

/// Update settings, kept in `update.txt` as `key=value` lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Check automatically at start.
    pub auto: bool,
    /// Unix seconds of the last successful automatic or manual check.
    pub last_check: u64,
    /// The last check found an update, so the next start looks again and shows it at once.
    pub pending: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            auto: true,
            last_check: 0,
            pending: false,
        }
    }
}

impl Config {
    /// Missing, unknown or garbled lines keep their defaults.
    pub fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            match line.trim().split_once('=') {
                Some(("auto", "1")) => c.auto = true,
                Some(("auto", "0")) => c.auto = false,
                Some(("last_check", t)) => c.last_check = t.parse().unwrap_or(c.last_check),
                Some(("pending", v)) => c.pending = v == "1",
                _ => {}
            }
        }
        c
    }

    pub fn text(&self) -> String {
        format!(
            "auto={}\nlast_check={}\npending={}\n",
            u8::from(self.auto),
            self.last_check,
            u8::from(self.pending)
        )
    }

    pub fn read(path: &Path) -> Self {
        std::fs::read_to_string(path).map_or_else(|_| Self::default(), |t| Self::parse(&t))
    }

    /// Best effort: without a writable config dir the app only checks again next start.
    pub fn write(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        std::fs::write(path, self.text()).ok();
    }

    /// Whether the automatic check runs now; a clock set back also counts as due.
    pub fn due(&self, now: u64) -> bool {
        self.auto && (self.pending || now < self.last_check || now - self.last_check >= INTERVAL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    const RELEASES: &str = r#"[
        {"tag_name": "v0.3.0", "draft": true, "prerelease": false,
         "html_url": "https://github.com/x/draft", "assets": []},
        {"tag_name": "v0.2.0-rc1", "draft": false, "prerelease": true,
         "html_url": "https://github.com/DcBexter/MetaboliteDetector/releases/tag/v0.2.0-rc1",
         "published_at": "2026-10-21T09:40:33Z", "body": "- New",
         "assets": [{"name": "SHA256SUMS.txt", "browser_download_url": "https://example/sums"}]},
        {"tag_name": "v0.1.2", "draft": false, "prerelease": true,
         "html_url": "https://github.com/x/0.1.2", "assets": []},
        {"tag_name": "nightly", "draft": false, "prerelease": true,
         "html_url": "https://github.com/x/nightly", "assets": []},
        {"tag_name": "v0.1.1", "draft": false, "prerelease": true,
         "html_url": "https://github.com/x/0.1.1", "assets": []}
    ]"#;

    #[test]
    fn drafts_are_skipped_and_pre_releases_count() {
        let all = releases(RELEASES).unwrap();
        let versions: Vec<_> = all.iter().map(|r| r.version.to_string()).collect();
        assert_eq!(versions, ["0.2.0-rc1", "0.1.2", "0.1.1"]);
        let r = &all[0];
        assert_eq!(r.date, "2026-10-21");
        assert_eq!(r.notes, "- New");
        assert_eq!((all[1].date.as_str(), all[1].notes.as_str()), ("", ""));
        assert!(r.page.ends_with("/tag/v0.2.0-rc1"));
        assert_eq!(
            r.assets,
            [(
                "SHA256SUMS.txt".to_owned(),
                "https://example/sums".to_owned()
            )]
        );
    }

    #[test]
    fn unexpected_answers_are_errors() {
        assert_eq!(releases("[]").unwrap(), []);
        assert!(releases("{\"message\": \"rate limit\"}").is_err());
        assert!(releases("<html>").is_err());
    }

    #[test]
    fn an_older_msi_installs_only_if_it_allows_that() {
        let release = |version: &str, kind| Release {
            version: v(version),
            date: String::new(),
            notes: String::new(),
            page: String::new(),
            assets: vec![(asset_name(kind, &v(version)), "https://example/a".into())],
        };
        let msi = Kind::Msi { all_users: false };
        let over = |version, kind, current| release(version, kind).installs_over(kind, &v(current));
        assert!(over("0.2.1", msi, "0.2.0"));
        assert!(!over("0.2.1", msi, "0.2.2"));
        assert!(over("0.2.2", msi, "0.3.0"));
        assert!(over("0.2.1", Kind::Portable, "0.2.2"));
        // No file for this kind of installation.
        assert!(!release("0.3.0", Kind::Linux).installs_over(msi, &v("0.2.2")));
    }

    #[test]
    fn versions_order_like_semver() {
        assert!(v("0.1.2") > v("0.1.1"));
        assert!(v("0.2.0-rc1") > v("0.1.1"));
        assert!(v("0.2.0-rc1") < v("0.2.0"));
    }

    const HASH_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn sums_are_read_and_checked() {
        let sums = format!(
            "{HASH_ABC}  MetaboliteDetector-0.1.2-linux-x64.tar.gz\n\
             {}  MetaboliteDetector-0.1.2-windows-x64.msi\n\
             {HASH_ABC} *binary.exe\n\
             garbage line\n",
            "0".repeat(64)
        );
        let linux = "MetaboliteDetector-0.1.2-linux-x64.tar.gz";
        assert_eq!(expected_sum(&sums, linux), Some(HASH_ABC));
        assert_eq!(expected_sum(&sums, "binary.exe"), Some(HASH_ABC));
        assert_eq!(expected_sum(&sums, "MetaboliteDetector-0.1.2"), None);
        assert_eq!(verify(b"abc", &sums, linux), Ok(()));
        assert_eq!(verify(b"abc", &sums.to_uppercase(), "BINARY.EXE"), Ok(()));
        let msi = "MetaboliteDetector-0.1.2-windows-x64.msi";
        assert!(
            verify(b"abc", &sums, msi)
                .unwrap_err()
                .contains("does not match")
        );
        assert!(verify(b"abd", &sums, linux).is_err());
        assert!(
            verify(b"abc", &sums, "other.exe")
                .unwrap_err()
                .contains("does not list")
        );
    }

    #[test]
    fn asset_names_follow_the_release_workflow() {
        let ver = v("0.2.0-rc1");
        let msi = Kind::Msi { all_users: true };
        assert_eq!(
            asset_name(msi, &ver),
            "MetaboliteDetector-0.2.0-rc1-windows-x64.msi"
        );
        assert_eq!(
            asset_name(Kind::Portable, &v("0.1.2")),
            "MetaboliteDetector-0.1.2-windows-x64-portable.exe"
        );
        assert_eq!(
            asset_name(Kind::Linux, &v("0.1.2")),
            "MetaboliteDetector-0.1.2-linux-x64.tar.gz"
        );
    }

    #[test]
    fn install_kind_comes_from_the_path() {
        let local = Some(r"C:\Users\Ana\AppData\Local");
        let pf = Some(r"C:\Program Files\");
        let k = |exe| kind("windows", exe, local, pf);
        assert_eq!(
            k(r"C:\Users\Ana\AppData\Local\Programs\MetaboliteDetector\metabolite-detector.exe"),
            Some(Kind::Msi { all_users: false })
        );
        assert_eq!(
            k(r"c:\users\ana\appdata\local\PROGRAMS\metabolitedetector\metabolite-detector.exe"),
            Some(Kind::Msi { all_users: false })
        );
        assert_eq!(
            k(r"C:\Program Files\MetaboliteDetector\metabolite-detector.exe"),
            Some(Kind::Msi { all_users: true })
        );
        assert_eq!(
            k(r"C:\Users\Ana\Downloads\MetaboliteDetector-0.1.1-windows-x64-portable.exe"),
            Some(Kind::Portable)
        );
        // A subfolder of the install dir is not the MSI's.
        assert_eq!(
            k(r"C:\Program Files\MetaboliteDetector\old\metabolite-detector.exe"),
            Some(Kind::Portable)
        );
        assert_eq!(
            kind("windows", r"D:\md.exe", None, None),
            Some(Kind::Portable)
        );
        assert_eq!(
            kind("linux", "/opt/md/metabolite-detector", None, None),
            Some(Kind::Linux)
        );
        assert_eq!(kind("macos", "/Applications/md", None, None), None);
    }

    #[test]
    fn config_round_trips_and_garbage_is_default() {
        let dir = std::env::temp_dir().join(format!("md-update-{}", std::process::id()));
        let path = dir.join("sub").join("update.txt");
        assert_eq!(Config::read(&path), Config::default());
        let c = Config {
            auto: false,
            last_check: 1_760_000_000,
            pending: true,
        };
        c.write(&path);
        assert_eq!(Config::read(&path), c);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            Config::parse("\u{0}auto=maybe\nlast_check=-3\n=="),
            Config::default()
        );
        assert_eq!(Config::parse("auto=0").last_check, 0);
    }

    #[test]
    fn checks_at_most_every_six_hours_when_enabled() {
        let c = Config {
            auto: true,
            last_check: 1000,
            pending: false,
        };
        assert!(!c.due(1000 + INTERVAL - 1));
        assert!(c.due(1000 + INTERVAL));
        assert!(c.due(10), "clock set back");
        assert!(!Config { auto: false, ..c }.due(1000 + 2 * INTERVAL));
        // A known update shows at every start until it is installed.
        assert!(Config { pending: true, ..c }.due(1001));
        assert!(Config::default().due(1_760_000_000));
    }
}
