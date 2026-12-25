//! The files of a batch export next to the results CSV, built in memory: the results table, the
//! replicate groups, the group statistics, the settings and the quant ion integrals. [`save_set`]
//! then writes them and removes the stale ones.

use std::io;
use std::path::{Path, PathBuf};

use super::{QuantSettings, RunResult, Table, TableSettings};
use super::{group_stats_path, groups_path, ions_path, settings_path};

/// Which file of the export it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPart {
    Results,
    Groups,
    GroupStats,
    Settings,
    Ions,
}

/// A file to write. `contents` is the error that stops it, e.g. ion integrals of runs that do not
/// match the table.
pub struct ExportFile {
    pub part: ExportPart,
    pub path: PathBuf,
    pub contents: io::Result<Vec<u8>>,
    /// Leading text columns the German spreadsheet variant keeps as text.
    pub text_cols: usize,
}

/// One step of an export: a file to write, or a file of an earlier export that must go because
/// this one has no such part (a script would read its old numbers).
pub enum ExportEntry {
    File(ExportFile),
    Stale(ExportPart, PathBuf),
}

/// What an export writes besides the table itself.
pub struct ExportOptions<'a> {
    pub quant: &'a QuantSettings,
    pub settings: &'a TableSettings,
    /// Settings of the shown table that `TableSettings` does not hold.
    pub extra: &'a [(&'static str, String)],
    /// The runs in the order of the table, when the quant ion integrals are written.
    pub ions: Option<&'a [&'a RunResult]>,
    /// Write the group statistics against `blank` (if the table has groups).
    pub group_stats: bool,
    pub blank: &'a str,
}

fn bytes(write: impl FnOnce(&mut Vec<u8>) -> io::Result<()>) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    write(&mut out)?;
    Ok(out)
}

/// Every file an export to the results CSV `csv` may write or remove.
pub fn export_paths(csv: &Path) -> [PathBuf; 5] {
    [
        csv.to_path_buf(),
        groups_path(csv),
        group_stats_path(csv),
        settings_path(csv),
        ions_path(csv),
    ]
}

/// The export of `t` next to the results CSV `csv`, in the order the files are written.
pub fn export_set(t: &Table, csv: &Path, o: &ExportOptions) -> Vec<ExportEntry> {
    let file = |part, path: PathBuf, contents, text_cols| {
        ExportEntry::File(ExportFile {
            part,
            path,
            contents,
            text_cols,
        })
    };
    let mut out = vec![file(
        ExportPart::Results,
        csv.to_path_buf(),
        bytes(|w| t.write_csv(w)),
        1,
    )];
    let groups = t.has_groups();
    out.push(match groups {
        true => file(
            ExportPart::Groups,
            groups_path(csv),
            bytes(|w| t.write_groups_csv(w)),
            2,
        ),
        false => ExportEntry::Stale(ExportPart::Groups, groups_path(csv)),
    });
    out.push(match o.group_stats && groups {
        true => file(
            ExportPart::GroupStats,
            group_stats_path(csv),
            bytes(|w| t.write_group_stats_csv(Some(o.blank), w)),
            1,
        ),
        false => ExportEntry::Stale(ExportPart::GroupStats, group_stats_path(csv)),
    });
    out.push(file(
        ExportPart::Settings,
        settings_path(csv),
        bytes(|w| o.settings.write_csv(o.quant, o.extra, w)),
        2,
    ));
    out.push(match o.ions {
        Some(runs) => file(
            ExportPart::Ions,
            ions_path(csv),
            bytes(|w| t.write_ions_csv(runs, o.settings, w)),
            2,
        ),
        None => ExportEntry::Stale(ExportPart::Ions, ions_path(csv)),
    });
    out
}

/// What [`save_set`] did.
#[derive(Debug, Default)]
pub struct Saved {
    pub written: Vec<PathBuf>,
    /// The files beside the results that are missing or, as the text then says, still the old ones.
    pub failed: Vec<(ExportPart, PathBuf, String)>,
}

/// Writes the files of `set`, with `excel_de` in the German spreadsheet variant, and removes the stale
/// ones. The results come first: if they cannot be written it is an error and every file is as it was.
/// Any other file that fails is listed, and its old version removed (a script would read its numbers).
pub fn save_set(set: Vec<ExportEntry>, excel_de: bool) -> io::Result<Saved> {
    let mut saved = Saved::default();
    for entry in set {
        let (part, path, error) = match entry {
            ExportEntry::Stale(part, path) => (part, path, None),
            ExportEntry::File(f) => {
                let written = f.contents.and_then(|bytes| match excel_de {
                    true => {
                        let text = String::from_utf8(bytes).map_err(io::Error::other)?;
                        crate::atomic::write(&f.path, crate::csv::to_excel_de(&text, f.text_cols))
                    }
                    false => crate::atomic::write(&f.path, bytes),
                });
                match written {
                    Ok(()) => {
                        saved.written.push(f.path);
                        continue;
                    }
                    Err(e) if f.part == ExportPart::Results => return Err(e),
                    Err(e) => (f.part, f.path, Some(e)),
                }
            }
        };
        let removed = match std::fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
        let what = match (error, removed) {
            (None, Ok(())) => continue,
            (Some(e), Ok(())) => e.to_string(),
            (_, Err(e)) => format!("the old file does not match and cannot be removed: {e}"),
        };
        saved.failed.push((part, path, what));
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(groups: &[&str]) -> Table {
        Table {
            runs: (0..groups.len()).map(|i| format!("r{i}")).collect(),
            sources: (0..groups.len()).collect(),
            groups: groups.iter().map(|g| g.to_string()).collect(),
            rows: Vec::new(),
        }
    }

    fn parts(set: &[ExportEntry]) -> Vec<(ExportPart, Option<PathBuf>)> {
        set.iter()
            .map(|e| match e {
                ExportEntry::File(f) => (f.part, Some(f.path.clone())),
                ExportEntry::Stale(p, _) => (*p, None),
            })
            .collect()
    }

    fn options<'a>(quant: &'a QuantSettings, settings: &'a TableSettings) -> ExportOptions<'a> {
        ExportOptions {
            quant,
            settings,
            extra: &[],
            ions: None,
            group_stats: true,
            blank: "x",
        }
    }

    #[test]
    fn a_table_with_groups_writes_every_companion_next_to_the_csv() {
        let (quant, settings) = (QuantSettings::default(), TableSettings::default());
        let t = table(&["x", "x", "y"]);
        let set = export_set(&t, Path::new("out.csv"), &options(&quant, &settings));
        let names: Vec<_> = parts(&set);
        assert_eq!(
            names,
            [
                (ExportPart::Results, Some(PathBuf::from("out.csv"))),
                (ExportPart::Groups, Some(PathBuf::from("out.groups.csv"))),
                (
                    ExportPart::GroupStats,
                    Some(PathBuf::from("out.groupstats.csv"))
                ),
                (
                    ExportPart::Settings,
                    Some(PathBuf::from("out.settings.csv"))
                ),
                // No ions asked: an older ion file must go.
                (ExportPart::Ions, None),
            ]
        );
        let ExportEntry::File(results) = &set[0] else {
            panic!("the results file comes first");
        };
        let mut direct = Vec::new();
        t.write_csv(&mut direct).unwrap();
        assert_eq!(results.contents.as_ref().unwrap(), &direct);
        assert_eq!(results.text_cols, 1);
        let paths = set.iter().map(|e| match e {
            ExportEntry::File(f) => &f.path,
            ExportEntry::Stale(_, p) => p,
        });
        assert!(paths.eq(&export_paths(Path::new("out.csv"))));
    }

    #[test]
    fn without_groups_or_group_statistics_their_old_files_are_removed() {
        let (quant, settings) = (QuantSettings::default(), TableSettings::default());
        let t = table(&["", ""]);
        let o = ExportOptions {
            group_stats: false,
            ..options(&quant, &settings)
        };
        let set = export_set(&t, Path::new("out.csv"), &o);
        let names: Vec<_> = parts(&set);
        assert_eq!(names[1], (ExportPart::Groups, None));
        assert_eq!(names[2], (ExportPart::GroupStats, None));
        assert!(matches!(&set[1], ExportEntry::Stale(_, p) if p.ends_with("out.groups.csv")));
    }

    #[test]
    fn saving_replaces_or_removes_every_file_and_names_what_is_left() {
        let dir = std::env::temp_dir().join(format!("md-save-set-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let csv = dir.join("out.csv");
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let (quant, settings) = (QuantSettings::default(), TableSettings::default());
        let o = options(&quant, &settings);

        let saved = save_set(export_set(&table(&["x", "y"]), &csv, &o), false).unwrap();
        assert_eq!((saved.written.len(), saved.failed.len()), (4, 0));
        assert_eq!(read("out.groups.csv").unwrap().lines().count(), 3);
        // Without groups their files go; nothing to remove is not an error.
        for _ in 0..2 {
            let saved = save_set(export_set(&table(&["", ""]), &csv, &o), true).unwrap();
            assert_eq!((saved.written.len(), saved.failed.len()), (2, 0));
            assert!(read("out.groups.csv").is_none() && read("out.groupstats.csv").is_none());
        }
        assert!(read("out.csv").unwrap().contains("Substance;RT_s;"));

        // A file whose contents fail does not keep the old numbers.
        std::fs::write(dir.join("out.ions.csv"), "old").unwrap();
        let none: Vec<&RunResult> = Vec::new();
        let ions = Some(&none[..]);
        let set = export_set(&table(&[""]), &csv, &ExportOptions { ions, ..o });
        let saved = save_set(set, false).unwrap();
        assert_eq!(saved.failed[0].0, ExportPart::Ions);
        assert!(saved.failed[0].2.contains("one scanned run per column"));
        assert!(read("out.ions.csv").is_none());

        // An old file that cannot go (here a folder of that name) is named, needed or not.
        std::fs::create_dir_all(dir.join("out.groups.csv/x")).unwrap();
        for groups in [["", ""], ["x", "y"]] {
            let o = options(&quant, &settings);
            let saved = save_set(export_set(&table(&groups), &csv, &o), false).unwrap();
            assert_eq!(saved.failed[0].1, dir.join("out.groups.csv"));
            assert!(saved.failed[0].2.contains("cannot be removed"), "{saved:?}");
        }

        // Without the results nothing else is touched.
        let kept = read("out.settings.csv");
        std::fs::remove_file(&csv).unwrap();
        std::fs::create_dir(&csv).unwrap();
        assert!(save_set(export_set(&table(&["", ""]), &csv, &o), true).is_err());
        assert_eq!(read("out.settings.csv"), kept);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ion_integrals_need_one_scanned_run_per_column() {
        let (quant, settings) = (QuantSettings::default(), TableSettings::default());
        let t = table(&["x", "x", "y"]);
        let none: Vec<&RunResult> = Vec::new();
        let o = ExportOptions {
            ions: Some(&none),
            ..options(&quant, &settings)
        };
        let set = export_set(&t, Path::new("out.csv"), &o);
        let ExportEntry::File(ions) = &set[4] else {
            panic!("the ion file is written, its contents may fail");
        };
        assert_eq!(ions.part, ExportPart::Ions);
        assert_eq!(
            ions.contents.as_ref().unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
