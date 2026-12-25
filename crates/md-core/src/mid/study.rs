//! A whole MID determination: the library's substances with fragments are scanned in the chosen runs
//! like a batch, and the integrals become the report the MID window shows.

use std::path::{Path, PathBuf};

use super::{Correction, Method, MidReport, determine, mid_library};
use crate::batch::{
    DEFAULT_PARALLEL, QuantSettings, ScanSettings, ShiftReference, Study, StudyResult, run_study,
};
use crate::job::{Cancel, Progress};
use crate::library::LibraryCompound;
use crate::search::PreparedLibrary;

/// The one column of the group methods.
pub const GROUP_COLUMN: &str = "labelled";

/// What [`run_mid_study`] analyses: the runs, the library and how.
pub struct MidStudy<'a> {
    pub labelled: &'a [PathBuf],
    /// Read for the reference correction only (old group `GUL`).
    pub unlabelled: &'a [PathBuf],
    /// The whole library; its substances without fragments are left out.
    pub library: &'a [LibraryCompound],
    /// Search by retention time only, without spectra.
    pub rt_only: bool,
    /// Its `shift` and quant settings are not read: the study sets its own.
    pub scan: &'a ScanSettings,
    /// Name of the RT shift reference and the score it must reach in a run. Without a calibration in
    /// `scan` there is nothing to shift.
    pub shift_reference: Option<(&'a str, f64)>,
    /// Look for fragment ions that were not deconvoluted in the ion traces.
    pub rescan: bool,
    pub correction: Correction<'a>,
}

/// What [`run_mid_study`] found.
pub struct MidStudyResult {
    pub report: MidReport,
    /// Files that could not be read.
    pub errors: Vec<String>,
    /// Runs that loaded and were scanned.
    pub scanned: usize,
    /// The shift reference is not a substance with fragments: the runs were scanned without RT shift.
    pub shift_reference_missing: bool,
}

/// Why there is no result.
#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum MidStudyError {
    #[error("no substance of the library has a fragment")]
    NoFragments,
    #[error("cancelled")]
    Cancelled,
}

/// Scans the runs against the substances with fragments ([`mid_library`]) and determines their MIDs.
/// The per-run methods give one column per labelled run as chosen, without values for a run that could
/// not be read; the group methods give the one column [`GROUP_COLUMN`]. `progress` counts the scanned files.
pub fn run_mid_study(
    study: &MidStudy,
    progress: &Progress,
    cancel: &Cancel,
) -> Result<MidStudyResult, MidStudyError> {
    let lib = mid_library(study.library);
    if lib.is_empty() {
        return Err(MidStudyError::NoFragments);
    }
    let method = study.correction.method;
    let unlabelled = match method {
        Method::Reference { .. } => study.unlabelled,
        _ => &[],
    };
    let paths = [study.labelled, unlabelled].concat();
    let mut scan = study.scan.clone();
    // The shift reference is an index into the scanned library, not into the whole one.
    let reference = (study.shift_reference).filter(|_| scan.calibration.is_some());
    scan.shift = reference.and_then(|(name, cutoff)| ShiftReference::find(&lib, name, cutoff));
    // The quant ions are the fragment ions, so the rescan fills those that were not deconvoluted.
    scan.analysis.quant = QuantSettings::default();
    let search = &scan.analysis.search;
    let prepared = match study.rt_only {
        true => PreparedLibrary::new_rt_only(&lib, search),
        false => PreparedLibrary::new(&lib, search),
    };
    let StudyResult { runs, errors, .. } = run_study(
        &Study {
            runs: &paths,
            library: &lib,
            prepared: &prepared,
            scan: &scan,
            rescan: study.rescan,
            parallel: DEFAULT_PARALLEL,
        },
        progress,
        cancel,
    )
    .ok_or(MidStudyError::Cancelled)?;

    // `input` is the position in `paths`; a run that could not be read is missing.
    let split = runs.partition_point(|r| r.input < study.labelled.len());
    let (labelled, unlabelled) = runs.split_at(split);
    let mut mids = determine(labelled, unlabelled, &lib, &study.correction, cancel)
        .ok_or(MidStudyError::Cancelled)?;
    let (columns, column_paths) = match method.per_run() {
        true => {
            for f in mids.compounds.iter_mut().flat_map(|c| &mut c.fragments) {
                let fits = std::mem::replace(&mut f.fits, vec![None; study.labelled.len()]);
                for (run, fit) in labelled.iter().zip(fits) {
                    f.fits[run.input] = fit;
                }
            }
            (study.labelled.iter())
                .map(|p| (base_name(p), p.display().to_string()))
                .unzip()
        }
        false => (vec![GROUP_COLUMN.into()], Vec::new()),
    };
    let mut report = MidReport {
        method,
        lib,
        columns,
        paths: column_paths,
        runs: Vec::new(),
        mids,
        stats: Vec::new(),
        text: String::new(),
        stats_text: None,
    };
    report.refresh();
    Ok(MidStudyResult {
        report,
        errors,
        scanned: runs.len(),
        shift_reference_missing: reference.is_some() && scan.shift.is_none(),
    })
}

/// Old `QFileInfo::baseName`: the file name up to the first dot.
fn base_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.split('.').next().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::tests::{two_substances, two_substances_library};
    use crate::isotope::IsotopeTable;
    use crate::ri::RiCalibration;

    /// `plain.cdf`, and `heavy.cdf` whose fragment ions 62..=65 of "early" are those of `plain` one
    /// mass further up, as if every molecule carried one label.
    fn files(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("md-mid-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (plain, mut heavy) = (two_substances(), two_substances());
        for scan in heavy.intensity.chunks_mut(24) {
            scan.copy_within(2..5, 3);
            scan[2] = 1000.0;
        }
        let (p, h) = (dir.join("plain.x.cdf"), dir.join("heavy.cdf"));
        crate::andi::write(&p, &plain).unwrap();
        crate::andi::write(&h, &heavy).unwrap();
        (dir, p, h)
    }

    /// "late" without and "early" with a fragment.
    fn library() -> Vec<LibraryCompound> {
        let mut lib = two_substances_library();
        lib[1].formulas.push((62, 65, "C3H8".into()));
        lib
    }

    fn run(study: &MidStudy) -> Result<MidStudyResult, MidStudyError> {
        run_mid_study(study, &Progress::default(), &Cancel::default())
    }

    #[test]
    fn a_run_that_cannot_be_read_keeps_its_place() {
        let (dir, plain, heavy) = files("missing");
        let (lib, table, scan) = (library(), IsotopeTable::standard(), ScanSettings::default());
        let labelled = [plain.clone(), dir.join("gone.cdf"), heavy.clone()];
        let formula = Correction {
            method: Method::Formula,
            tracer: "C",
            table: &table,
        };
        let study = MidStudy {
            labelled: &labelled,
            unlabelled: std::slice::from_ref(&plain),
            library: &lib,
            rt_only: false,
            scan: &scan,
            shift_reference: None,
            rescan: true,
            correction: formula,
        };
        let progress = Progress::default();
        let r = run_mid_study(&study, &progress, &Cancel::default()).unwrap();
        // The unlabelled run takes no part in this method.
        assert_eq!((r.scanned, r.errors.len(), progress.total()), (2, 1, 3));
        assert!(r.errors[0].contains("gone.cdf"));
        assert_eq!(r.report.columns, ["plain", "gone", "heavy"]);
        assert_eq!(
            r.report.paths,
            labelled.each_ref().map(|p| p.display().to_string())
        );
        assert_eq!(r.report.lib.len(), 1);
        let fits = &r.report.mids.compounds[0].fragments[0].fits;
        let share = |k: usize| fits[k].as_ref().map(|f| f.mids[0]);
        assert!(share(0).unwrap() > 0.1 && share(1).is_none() && share(2).unwrap() < 0.05);
        assert!(r.report.stats_text.is_some() && r.report.text.starts_with("\tplain\tgone\theavy"));

        // Reference correction: the split into labelled and unlabelled survives a gap on either side.
        let study = MidStudy {
            labelled: &[dir.join("gone.cdf"), heavy.clone()],
            unlabelled: &[dir.join("gone.cdf"), plain.clone()],
            correction: Correction {
                method: Method::Reference { m1: 0.0 },
                ..formula
            },
            ..study
        };
        let r = run(&study).unwrap();
        assert_eq!((r.scanned, r.errors.len()), (2, 2));
        assert_eq!(r.report.columns, [GROUP_COLUMN]);
        let fits = &r.report.mids.compounds[0].fragments[0].fits;
        let mids = &fits[0].as_ref().unwrap().mids;
        // All of it carries one label; more than 1, as the last ion falls out of the fragment.
        assert!(mids[1] > 1.0, "{mids:?}");
        assert!([0, 2, 3].iter().all(|k| mids[*k].abs() < 0.1), "{mids:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_shift_reference_is_reported() {
        let (dir, plain, _) = files("shift");
        let (mut lib, table) = (library(), IsotopeTable::standard());
        lib.iter_mut().for_each(|c| c.spectrum.ri = 1300.0);
        let mut scan = ScanSettings::default();
        let missing = |scan: &ScanSettings, name: &str| {
            let r = run(&MidStudy {
                labelled: std::slice::from_ref(&plain),
                unlabelled: &[],
                library: &lib,
                rt_only: false,
                scan,
                shift_reference: Some((name, 0.5)),
                rescan: false,
                correction: Correction {
                    method: Method::Uncorrected,
                    tracer: "",
                    table: &table,
                },
            });
            let r = r.unwrap();
            assert_eq!((r.scanned, r.errors.len()), (1, 0));
            r.shift_reference_missing
        };
        assert!(!missing(&scan, "late"), "nothing to shift");
        scan.calibration = Some(RiCalibration::new([(0.0, 1000.0), (100.0, 2000.0)]).unwrap());
        // "late" is in the library, but has no fragment.
        assert!(missing(&scan, "late"));
        assert!(!missing(&scan, "early"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_fragments_and_cancel_give_no_result() {
        let (dir, plain, _) = files("cancel");
        let (lib, table, scan) = (library(), IsotopeTable::standard(), ScanSettings::default());
        let study = |method| MidStudy {
            labelled: std::slice::from_ref(&plain),
            unlabelled: &[],
            library: &lib,
            rt_only: false,
            scan: &scan,
            shift_reference: None,
            rescan: true,
            correction: Correction {
                method,
                tracer: "C",
                table: &table,
            },
        };
        let progress = Progress::default();
        let cancelled = |method, polls| {
            let r = run_mid_study(&study(method), &progress, &Cancel::after(polls));
            r.err() == Some(MidStudyError::Cancelled)
        };
        assert!(cancelled(Method::Formula, 1));
        assert_eq!(progress.done(), 0, "the scan did not see the cancel");
        // The methods differ in `determine` only: it sees the cancel if the longer one asks more often.
        let polls = |method| (1..).take_while(|n| cancelled(method, *n)).count();
        let (short, long) = (polls(Method::Uncorrected), polls(Method::Formula));
        assert!(short < long, "{short} and {long} polls");
        let none = MidStudy {
            library: &lib[..1],
            ..study(Method::Formula)
        };
        assert_eq!(run(&none).err(), Some(MidStudyError::NoFragments));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
