//! "Export MIDs" of the batch table (old `BatchQuantificationResultWidget::exportMIDs`,
//! algorithms.md §7g.5): the `FRAG` feature of a substance, e.g. `(174/8)(261/5)`, names fragments
//! by first ion and number of ions, and the export lists their uncorrected isotopomer shares per run.

use std::fmt::Write;
use std::sync::LazyLock;

use rayon::prelude::*;
use regex::Regex;

use super::{MAX_FRAGMENT_IONS, qt_g};
use crate::batch::{Found, RunResult};
use crate::csv::one_line;
use crate::library::LibraryCompound;

/// `(174/8)(261/5)` → `[(174, 8), (261, 5)]`: (first ion, number of ions), sorted by ion; repeated
/// ions come latest first, as in the old `QMultiMap`. Empty when nothing parses. Fragments of more
/// than [`MAX_FRAGMENT_IONS`] ions are dropped; the old program would loop over all of them.
pub(crate) fn parse_fragments(text: &str) -> Vec<(u32, u32)> {
    static FRAGMENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\((\d+)/(\d+)\)").expect("valid pattern"));
    let mut out: Vec<(u32, u32)> = (FRAGMENT.captures_iter(text))
        // Old `QString::toInt`: up to i32::MAX, so `ion + size` cannot overflow a u32.
        .filter_map(|c| {
            let n = |i: usize| c[i].parse::<i32>().ok().map(|v| v as u32);
            Some((n(1)?, n(2).filter(|&s| s <= MAX_FRAGMENT_IONS)?))
        })
        .collect();
    out.reverse();
    out.sort_by_key(|f| f.0);
    out
}

/// The export file and the messages the old program shows after writing it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FragExport {
    pub csv: String,
    /// Substances without `FRAG`.
    pub warnings: Vec<String>,
    /// `FRAG` values that do not parse.
    pub errors: Vec<String>,
}

/// The `FRAG` text of a substance, if it has one.
fn frag(c: &LibraryCompound) -> Option<&String> {
    c.features.get("FRAG").filter(|v| !v.is_empty())
}

/// Writes the three tables of the old export for `compounds` (library substance and its index in
/// `Found::compound`, in table order): retention times in minutes (-1 where a run lacks the
/// substance), total ion counts of each fragment, and each ion's share of its fragment's total. A tab or
/// line break in a name, which would shift the columns, becomes a space. No formula guard as in
/// [`crate::csv`]: this is the tab-separated format of 3.3, whose readers would take the `'` for a part of the name.
pub fn frag_export(runs: &[RunResult], compounds: &[(usize, &LibraryCompound)]) -> FragExport {
    let names: Vec<String> = (runs.iter())
        .map(|r| {
            let name = r.path.file_name().unwrap_or_default().to_string_lossy();
            one_line(name.strip_suffix(".bin").unwrap_or(&name))
        })
        .collect();
    let n = compounds.iter().map(|c| c.0 + 1).max().unwrap_or(0);
    let hits = super::series::hits(runs, n);
    let found = |i: usize| &hits[i];
    let integral = |f: Option<&Found>, m: u32| {
        f.and_then(|f| f.ions.iter().find(|p| p.mass == m))
            .map_or(0.0, |p| p.integral)
    };
    let mut out = FragExport::default();
    let csv = &mut out.csv;

    csv.push_str("Retention Times (Min)\nMetabolite\t");
    names.iter().for_each(|n| _ = write!(csv, "{n}\t"));
    csv.push('\n');
    for &(i, c) in compounds.iter().filter(|(_, c)| frag(c).is_some()) {
        csv.push_str(&one_line(&c.name));
        for f in found(i) {
            _ = write!(csv, "\t{}", qt_g(f.map_or(-1.0, |f| f.rt_s / 60.0)));
        }
        csv.push('\n');
    }

    csv.push_str("\nTotal ion counts\nFragment\t");
    names.iter().for_each(|n| _ = write!(csv, "{n}\t"));
    csv.push('\n');
    // Per substance: per fragment, the total of each run.
    let mut totals: Vec<Vec<Vec<f64>>> = Vec::new();
    for &(i, c) in compounds {
        let Some(text) = frag(c) else {
            out.warnings.push(format!(
                "Warning: No fragment (FRAG) defined for substance {}",
                c.name
            ));
            totals.push(Vec::new());
            continue;
        };
        let parsed = parse_fragments(text);
        if parsed.is_empty() {
            out.errors.push(format!(
                "Error: Can not parse \"{text}\". SYNTAX(e.g): (174/8)(261/5)"
            ));
        }
        let hits = found(i);
        let name = one_line(&c.name);
        let mut mine = Vec::new();
        for (ion, size) in parsed {
            _ = write!(csv, "{name}_{ion}");
            let sums: Vec<f64> = (hits.iter())
                .map(|f| (ion..ion + size).map(|m| integral(*f, m)).sum())
                .collect();
            sums.iter().for_each(|s| _ = write!(csv, "\t{}", qt_g(*s)));
            csv.push('\n');
            mine.push(sums);
        }
        totals.push(mine);
    }

    csv.push_str("\nMass Isotopomer Abundances\nIon");
    names.iter().for_each(|n| _ = write!(csv, "\t{n}"));
    csv.push('\n');
    // One line per ion of every fragment: by far the largest table, so each substance is a task of its own.
    let shares = |(&(i, c), sums): (&(usize, &LibraryCompound), &Vec<Vec<f64>>)| {
        let mut csv = String::new();
        let Some(text) = frag(c) else { return csv };
        let (hits, name) = (found(i), one_line(&c.name));
        for ((ion, size), sums) in parse_fragments(text).into_iter().zip(sums) {
            for m in ion..ion + size {
                _ = write!(csv, "{name}_{m} (M{})", m - ion);
                for (f, total) in hits.iter().zip(sums) {
                    _ = write!(csv, "\t{}", qt_g(integral(*f, m) / total));
                }
                csv.push('\n');
            }
            csv.push('\n');
        }
        csv
    };
    let shares: Vec<String> = compounds.par_iter().zip(&totals).map(shares).collect();
    csv.extend(shares);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::IonPeak;
    use std::path::PathBuf;

    #[test]
    fn fragments_parse_like_the_old_program() {
        assert_eq!(parse_fragments("(174/8)(261/5)"), [(174, 8), (261, 5)]);
        assert_eq!(parse_fragments("x (261/5) (174/8)"), [(174, 8), (261, 5)]);
        // Repeated ions: the later entry first.
        assert_eq!(parse_fragments("(5/1)(5/2)"), [(5, 2), (5, 1)]);
        assert!(parse_fragments("174/8").is_empty());
        assert!(parse_fragments("(99999999999/1)").is_empty());
        assert!(parse_fragments("(2147483648/1)").is_empty());
        assert!(parse_fragments("(1/1001)").is_empty());
        assert_eq!(
            parse_fragments("(2147483647/1000)"),
            [(i32::MAX as u32, 1000)]
        );
    }

    #[test]
    fn export_lists_totals_and_shares() {
        let ion = |mass, integral| IonPeak {
            mass,
            integral,
            quality: 0.0,
            signal_to_noise: 0.0,
        };
        let run = |name: &str, found: Vec<Found>| RunResult {
            input: 0,
            path: PathBuf::from(name),
            found,
            unknown: Vec::new(),
            calibration: None,
        };
        let hit = |ions| Found {
            compound: 0,
            score: 1.0,
            rt_s: 90.0,
            ions,
            rescanned: false,
            rescued: Vec::new(),
            alternatives: Vec::new(),
        };
        let mut ala = LibraryCompound::new("Ala");
        ala.features.insert("FRAG".into(), "(10/2)".into());
        let gly = LibraryCompound::new("Gly");
        let runs = [
            run("a.bin", vec![hit(vec![ion(10, 3.0), ion(11, 1.0)])]),
            run("b.cdf", vec![]),
        ];
        let e = frag_export(&runs, &[(0, &ala), (1, &gly)]);
        assert_eq!(
            e.csv,
            "Retention Times (Min)\nMetabolite\ta\tb.cdf\t\nAla\t1.5\t-1\n\
             \nTotal ion counts\nFragment\ta\tb.cdf\t\nAla_10\t4\t0\n\
             \nMass Isotopomer Abundances\nIon\ta\tb.cdf\nAla_10 (M0)\t0.75\tnan\nAla_11 (M1)\t0.25\tnan\n\n"
        );
        assert_eq!(
            e.warnings,
            ["Warning: No fragment (FRAG) defined for substance Gly"]
        );
        assert!(e.errors.is_empty());

        // A name cannot shift the columns or start a line of its own.
        ala.name = "A\tl\na".into();
        let odd = frag_export(&runs, &[(0, &ala), (1, &gly)]).csv;
        assert_eq!(odd, e.csv.replace("Ala", "A l a"));
    }
}
