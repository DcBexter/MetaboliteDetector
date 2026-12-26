//! View model of the tables: the rules that decide which number the user sees (missing values,
//! NaN ordering, digits, filters). The app draws what these functions return and rebuilds a
//! [`BatchView`] only when the table generation or the view changes.

use std::cmp::Ordering;

use crate::batch::{Table, group_label, group_names};
use crate::deconv::Component;
use crate::detail::component_detail;
use crate::library::LibraryCompound;
use crate::peaks::Peak;
use crate::results::area;
use crate::search::LibraryHit;
use crate::stats::Biomarker;

/// What the batch table lists.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mode {
    /// Summed quant ion integrals per run.
    #[default]
    Values,
    /// Retention time of the hit per run, in minutes.
    Times,
    /// Mean, relative standard error, hits and p-value against the blanks, per replicate group.
    Groups,
}

/// A statistic that is undefined (NaN) shows as a dash.
pub(crate) fn number(v: f64, decimals: usize) -> String {
    if v.is_finite() {
        format!("{v:.decimals$}")
    } else {
        "–".into()
    }
}

/// A mean with 6 significant digits, like the old table (Qt shows a double as `'g'` with 6), so
/// normalised fractions stay readable; without exponent.
pub(crate) fn significant(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return number(v, 0);
    }
    if v.abs() < 1e-10 {
        return format!("{v:.5e}");
    }
    let decimals = (5 - v.abs().log10().floor() as i32).clamp(0, 15) as usize;
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}

/// Retention time in minutes, two decimals.
pub fn minutes(rt_s: f64) -> String {
    format!("{:.2}", rt_s / 60.0)
}

/// A p-value with four decimals, a dash where the test is undefined.
pub(crate) fn p_fixed(p: Option<f64>) -> String {
    p.map_or("–".into(), |p| format!("{p:.4}"))
}

/// A p-value of the two-group comparison: tiny ones in scientific notation.
pub(crate) fn p_text(p: Option<f64>) -> String {
    match p {
        None => "–".into(),
        Some(p) if p < 1e-4 => format!("{p:.1e}"),
        Some(p) => format!("{p:.4}"),
    }
}

/// A missing value counts as 0, unless the table is z-scored: there 0 means "average", not
/// "not found".
pub fn missing_as_zero(wanted: bool, z_scored: bool) -> bool {
    wanted && !z_scored
}

/// The index an axis mark stands for. Plots hand the tick position over as a float; only a mark
/// within 1e-6 of a non-negative whole number is an index (else the tick is between two).
pub fn axis_index(v: f64) -> Option<usize> {
    let i = v.round();
    ((v - i).abs() < 1e-6 && i >= 0.0).then_some(i as usize)
}

/// Rows of the two-group comparison to show: p at most `p_max` (1 or more keeps all, also those
/// without p), ordered by the column (of [`biomarker_cells`]) and direction in `sort`.
pub fn biomarker_rows<'a>(
    t: &Table,
    rows: &'a [Biomarker],
    p_max: f64,
    sort: Option<(usize, bool)>,
) -> Vec<&'a Biomarker> {
    let mut shown: Vec<&Biomarker> = rows
        .iter()
        .filter(|r| p_max >= 1.0 || r.p.is_some_and(|p| p <= p_max))
        .collect();
    match sort {
        Some((0, desc)) => {
            shown.sort_by_cached_key(|r| t.rows[r.row].name.to_lowercase());
            if desc {
                shown.reverse();
            }
        }
        Some((col, desc)) => {
            let key = |r: &Biomarker| biomarker_number(t, r, col);
            shown.sort_by(|a, b| missing_last(key(a), key(b), desc));
        }
        None => {}
    }
    shown
}

/// The number behind cell `col` of [`biomarker_cells`].
fn biomarker_number(t: &Table, r: &Biomarker, col: usize) -> Option<f64> {
    match col {
        1 => Some(t.rows[r.row].rt_s),
        2 | 3 => Some(r.hits[col - 2] as f64),
        4 | 5 => Some(r.mean[col - 4]),
        6 | 7 => Some(r.sd[col - 6]),
        8 => Some(r.ratio),
        _ => r.p,
    }
}

/// The order of two numbers of a column; a missing or undefined (NaN) one is last either way.
fn missing_last(a: Option<f64>, b: Option<f64>, desc: bool) -> Ordering {
    let [a, b] = [a, b].map(|v| v.filter(|v| !v.is_nan()));
    match (a, b) {
        (Some(a), Some(b)) if desc => b.total_cmp(&a),
        (Some(a), Some(b)) => a.total_cmp(&b),
        _ => a.is_none().cmp(&b.is_none()),
    }
}

/// The ten cells of a row of the two-group comparison.
pub fn biomarker_cells(t: &Table, r: &Biomarker) -> [String; 10] {
    let s = &t.rows[r.row];
    [
        s.name.clone(),
        minutes(s.rt_s),
        r.hits[0].to_string(),
        r.hits[1].to_string(),
        significant(r.mean[0]),
        significant(r.mean[1]),
        significant(r.sd[0]),
        significant(r.sd[1]),
        format!("{:.4}", r.ratio),
        p_text(r.p),
    ]
}

/// The area and the mean S/N the component list shows for a component. The area is the match's,
/// else (no match) that of the three largest peaks; S/N is `None` for a component without peaks
/// (saved by the old program).
pub fn component_area_sn(
    matched_area: Option<f64>,
    c: &Component,
    peaks: &[Peak],
    peak_masses: &[u32],
) -> (f64, Option<f64>) {
    let d = component_detail(c, peaks, peak_masses);
    (
        matched_area.unwrap_or_else(|| area(c, &[], peak_masses)),
        (!d.peaks.is_empty()).then_some(d.mean_signal_to_noise),
    )
}

/// The sort key of a column where a missing value sorts first.
pub(crate) fn missing_first(v: Option<f64>) -> f64 {
    v.unwrap_or(f64::NEG_INFINITY)
}

/// The statistics a group has in "Group statistics", in column order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stat {
    Mean,
    RelStdErr,
    Hits,
    PBlank,
}

/// What a heading of the batch table is called, before translation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Title {
    /// File name of a run.
    Run(String),
    Stat(Stat),
    /// The ANOVA column over all groups.
    Anova,
}

/// A column heading: title and the group it belongs to ("all runs" for a run without group).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Head {
    pub title: Title,
    pub group: String,
}

/// One line of the table body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Line {
    Total,
    Substance(usize),
    /// Quant ion `k` of substance `row`.
    Ion(usize, usize),
}

/// What the batch table is sorted by. A run or statistic keeps its sort when columns move.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SortBy {
    Name,
    Rt,
    /// The column of the run with this index in `Table::sources`.
    Run(usize),
    /// A column of the group statistics.
    Stat(Head),
}

/// The sorted column and whether it is descending; `None` is the order of the table.
pub type Sort = Option<(SortBy, bool)>;

/// Headings and lines of the batch table, and the data the cells need.
#[derive(Debug, Default)]
pub struct BatchView {
    pub mode: Mode,
    pub groups: Vec<String>,
    /// Group statistics also have the blank group's p-value column.
    pub blank: Option<String>,
    pub heads: Vec<Head>,
    pub lines: Vec<Line>,
}

impl BatchView {
    /// `blanks` is the replicate group of the blank runs; `with_total` adds the total line (values
    /// only); `ion_rows` a line per quant ion (values only).
    pub fn new(t: &Table, mode: Mode, ion_rows: bool, with_total: bool, blanks: &str) -> Self {
        let groups: Vec<String> = group_names(t).into_iter().map(String::from).collect();
        let blank = (mode == Mode::Groups && groups.iter().any(|g| g == blanks))
            .then(|| blanks.to_string());
        let heads = heads(t, mode, &groups, blank.is_some());
        let lines = body_lines(t, mode, ion_rows, with_total && mode == Mode::Values);
        Self {
            mode,
            groups,
            blank,
            heads,
            lines,
        }
    }

    /// What column `j` after "Quant ions" sorts by.
    pub fn sort_by(&self, t: &Table, j: usize) -> SortBy {
        match self.mode {
            Mode::Groups => SortBy::Stat(self.heads[j].clone()),
            _ => SortBy::Run(t.sources[j]),
        }
    }

    /// The lines in the order of `sort`: the total stays first, ions stay under their substance.
    /// A column the table does not have leaves the order as it is.
    pub fn sorted(mut self, t: &Table, sort: &Sort) -> Self {
        let Some((by, desc)) = sort else { return self };
        let mut order: Vec<usize> = (0..t.rows.len()).collect();
        if *by == SortBy::Name {
            order.sort_by_cached_key(|i| t.rows[*i].name.to_lowercase());
            if *desc {
                order.reverse();
            }
        } else {
            let col = (0..self.heads.len()).find(|j| self.sort_by(t, *j) == *by);
            let keys: Vec<Option<f64>> = (0..t.rows.len())
                .map(|i| match col {
                    None => (*by == SortBy::Rt).then_some(t.rows[i].rt_s),
                    Some(j) => self.number(t, i, j),
                })
                .collect();
            order.sort_by(|a, b| missing_last(keys[*a], keys[*b], *desc));
        }
        let mut rank = vec![0; order.len()];
        for (k, i) in order.into_iter().enumerate() {
            rank[i] = k + 1;
        }
        self.lines.sort_by_key(|l| match l {
            Line::Total => 0,
            Line::Substance(i) | Line::Ion(i, _) => rank[*i],
        });
        self
    }

    /// The number behind cell `j` of [`cells`](Self::cells).
    fn number(&self, t: &Table, row: usize, j: usize) -> Option<f64> {
        match self.mode {
            Mode::Values => t.rows[row].values[j],
            Mode::Times => t.rows[row].rts_s[j],
            Mode::Groups => {
                let groups: Vec<&str> = self.groups.iter().map(String::as_str).collect();
                let stats = t.group_stats(row, &groups, self.blank.as_deref());
                let k = j / if self.blank.is_some() { 4 } else { 3 };
                match self.heads[j].title {
                    Title::Stat(Stat::Mean) => Some(stats.groups[k].mean),
                    Title::Stat(Stat::RelStdErr) => Some(stats.groups[k].rel_std_err),
                    Title::Stat(Stat::Hits) => Some(stats.groups[k].hits as f64),
                    Title::Stat(Stat::PBlank) => stats.p_blank[k],
                    _ => stats.anova,
                }
            }
        }
    }

    /// Cells of substance `row` after "Quant ions".
    pub fn cells(&self, t: &Table, row: usize) -> Vec<String> {
        let groups: Vec<&str> = self.groups.iter().map(String::as_str).collect();
        cells(t, self.mode, &groups, self.blank.as_deref(), row)
    }
}

/// What a [`BatchView`] was built from.
type Key = (u64, Mode, bool, bool, String, Sort);

/// Keeps the [`BatchView`] of the shown table: rebuilt only when the table generation or the view
/// options change, else every frame reuses it.
#[derive(Debug, Default)]
pub struct BatchViewCache {
    key: Option<Key>,
    view: BatchView,
    /// How often the view was built, for the test that frames do not rebuild it.
    pub rebuilds: usize,
}

impl BatchViewCache {
    pub fn get(
        &mut self,
        generation: u64,
        t: &Table,
        (mode, ion_rows, with_total): (Mode, bool, bool),
        blanks: &str,
        sort: &Sort,
    ) -> &BatchView {
        let blank = blanks.to_string();
        let key = (generation, mode, ion_rows, with_total, blank, sort.clone());
        if self.key.as_ref() != Some(&key) {
            self.view = BatchView::new(t, mode, ion_rows, with_total, blanks).sorted(t, sort);
            self.key = Some(key);
            self.rebuilds += 1;
        }
        &self.view
    }
}

/// Headings of the columns after "Quant ions".
pub(crate) fn heads(t: &Table, mode: Mode, groups: &[String], blank: bool) -> Vec<Head> {
    if mode != Mode::Groups {
        return (t.runs.iter().zip(&t.groups))
            .map(|(r, g)| Head {
                title: Title::Run(r.clone()),
                group: group_label(g).into(),
            })
            .collect();
    }
    let stats = [Stat::Mean, Stat::RelStdErr, Stat::Hits, Stat::PBlank];
    let per_group = if blank { 4 } else { 3 };
    (groups.iter())
        .flat_map(|g| {
            stats[..per_group].iter().map(move |s| Head {
                title: Title::Stat(*s),
                group: group_label(g).into(),
            })
        })
        .chain([Head {
            title: Title::Anova,
            group: String::new(),
        }])
        .collect()
}

/// The lines of the table body.
pub fn body_lines(t: &Table, mode: Mode, ion_rows: bool, with_total: bool) -> Vec<Line> {
    let ions = ion_rows && mode == Mode::Values;
    let mut lines = Vec::with_capacity(t.rows.len() + 1);
    lines.extend(with_total.then_some(Line::Total));
    for (i, r) in t.rows.iter().enumerate() {
        lines.push(Line::Substance(i));
        if ions {
            lines.extend((0..r.ions.len()).map(|k| Line::Ion(i, k)));
        }
    }
    lines
}

/// The cells of one substance in "Group statistics": per group mean, relative standard error,
/// hits and (with a blank group) the p-value against the blanks; last the ANOVA p-value over all
/// the groups, blanks included, like the old "p-value" column.
pub fn group_cells(t: &Table, row: usize, groups: &[&str], blank: Option<&str>) -> Vec<String> {
    let stats = t.group_stats(row, groups, blank);
    let mut out = Vec::new();
    for (k, s) in stats.groups.iter().enumerate() {
        out.push(significant(s.mean));
        out.push(number(s.rel_std_err, 3));
        out.push(s.hits.to_string());
        if blank.is_some() {
            out.push(p_fixed(stats.p_blank[k]));
        }
    }
    out.push(p_fixed(stats.anova));
    out
}

/// Cells of substance `row` after "Quant ions".
pub(crate) fn cells(
    t: &Table,
    mode: Mode,
    groups: &[&str],
    blank: Option<&str>,
    row: usize,
) -> Vec<String> {
    let r = &t.rows[row];
    match mode {
        Mode::Values => (r.values.iter())
            .map(|v| v.map_or("–".into(), |v| format!("{v:.0}")))
            .collect(),
        Mode::Times => (r.rts_s.iter())
            .map(|rt| rt.map_or("–".into(), minutes))
            .collect(),
        Mode::Groups => group_cells(t, row, groups, blank),
    }
}

/// How many of the highest peaks in view the spectrum labels with their m/z (old `LABELLED_PEAKS`).
pub const LABELLED_PEAKS: usize = 5;

/// Old `SpectrumPlot::plotPeakLabels`: the [`LABELLED_PEAKS`] highest peaks with m/z in `lo..=hi`,
/// as (m/z, intensity).
pub fn highest_in_view(peaks: &[(f64, f64)], lo: f64, hi: f64) -> Vec<(f64, f64)> {
    let mut shown: Vec<(f64, f64)> = (peaks.iter().copied())
        .filter(|(m, v)| (lo..=hi).contains(m) && *v > 0.0)
        .collect();
    shown.sort_by(|a, b| b.1.total_cmp(&a.1));
    shown.truncate(LABELLED_PEAKS);
    shown
}

/// A name drawn at a component's apex on the TIC: position (minutes, TIC), library name, score.
#[derive(Debug, Clone, PartialEq)]
pub struct HitLabel {
    pub at: [f64; 2],
    pub name: String,
    pub score: f64,
}

/// The labels of the assigned library hits at the component apexes, the ones `show` accepts
/// (by minute and score). `minutes` and `tic` are per scan.
pub fn hit_labels(
    components: &[Component],
    assigned: &[Option<LibraryHit>],
    lib: &[LibraryCompound],
    minutes: &[f64],
    tic: &[f64],
    show: impl Fn(f64, f64) -> bool,
) -> Vec<HitLabel> {
    components
        .iter()
        .zip(assigned)
        .filter_map(|(k, hit)| {
            let s = k.apex_scan as usize;
            let h = hit.as_ref().filter(|h| show(minutes[s], h.overall))?;
            Some(HitLabel {
                at: [minutes[s], tic[s]],
                name: lib[h.compound].name.clone(),
                score: h.overall,
            })
        })
        .collect()
}

/// Which labels stay visible when they are drawn left-aligned at `starts` (pixels) with the
/// given `widths`: the highest score wins, a label overlapping a kept one is hidden.
pub fn visible_labels(starts: &[f32], widths: &[f32], scores: &[f64]) -> Vec<bool> {
    let mut order: Vec<usize> = (0..starts.len()).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    let mut keep = vec![false; starts.len()];
    let mut kept: Vec<usize> = Vec::new();
    for i in order {
        if kept
            .iter()
            .all(|k| starts[i] >= starts[*k] + widths[*k] || starts[*k] >= starts[i] + widths[i])
        {
            keep[i] = true;
            kept.push(i);
        }
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::Row;

    #[test]
    fn labels_go_to_the_highest_peaks_in_view() {
        let peaks = [(73.0, 50.0), (147.0, 90.0), (200.0, 10.0), (300.0, 99.0)];
        assert_eq!(
            highest_in_view(&peaks, 0.0, 250.0),
            [(147.0, 90.0), (73.0, 50.0), (200.0, 10.0)]
        );
        let many: Vec<(f64, f64)> = (1..=8).map(|i| (f64::from(i), f64::from(i))).collect();
        let top = highest_in_view(&many, 0.0, 100.0);
        assert_eq!(
            top.iter().map(|p| p.0).collect::<Vec<_>>(),
            [8.0, 7.0, 6.0, 5.0, 4.0]
        );
    }

    #[test]
    fn overlapping_labels_keep_the_best_score() {
        // 0 and 1 overlap (1 scores higher), 2 is clear of both.
        let keep = visible_labels(&[0.0, 30.0, 100.0], &[50.0, 50.0, 40.0], &[0.8, 0.95, 0.5]);
        assert_eq!(keep, [false, true, true]);
        // Touching labels do not overlap.
        assert_eq!(
            visible_labels(&[0.0, 50.0], &[50.0, 50.0], &[0.9, 0.8]),
            [true, true]
        );
    }

    #[test]
    fn hit_labels_sit_at_the_apex_and_follow_the_filter() {
        use crate::deconv::Component;
        use crate::search::LibraryHit;
        let comp = |apex| Component {
            first_scan: 0,
            apex_scan: apex,
            last_scan: 2,
            model: Vec::new(),
            spectrum: Vec::new(),
            peaks: Vec::new(),
            exact_spectrum: Vec::new(),
        };
        let hit = |compound, overall| LibraryHit {
            compound,
            spec_sim: 0.0,
            ri_sim: None,
            overall,
        };
        let lib = [
            LibraryCompound::new("Alanine"),
            LibraryCompound::new("Glycine"),
        ];
        let comps = [comp(1), comp(2)];
        let assigned = [Some(hit(0, 0.95)), Some(hit(1, 0.5))];
        let minutes = [0.0, 1.0, 2.0];
        let tic = [10.0, 20.0, 30.0];
        let shown = hit_labels(&comps, &assigned, &lib, &minutes, &tic, |_, s| s > 0.7);
        assert_eq!(
            shown,
            [HitLabel {
                at: [1.0, 20.0],
                name: "Alanine".into(),
                score: 0.95,
            }]
        );
        let all = hit_labels(&comps, &assigned, &lib, &minutes, &tic, |_, _| true);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].at, [2.0, 30.0]);
    }

    fn table(values: &[f64], groups: &[&str]) -> Table {
        Table {
            runs: (0..values.len()).map(|i| i.to_string()).collect(),
            groups: groups.iter().map(|g| g.to_string()).collect(),
            rows: vec![Row {
                compound: 0,
                name: "s0".into(),
                rt_s: 60.0,
                ions: vec![73, 147],
                values: values.iter().map(|v| Some(*v)).collect(),
                rts_s: vec![Some(90.0); values.len()],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn digits() {
        assert_eq!(significant(1_234_567.0), "1234567");
        assert_eq!(significant(-0.0123456789), "-0.0123457");
        assert_eq!(significant(f64::NAN), "–");
        assert_eq!(significant(-1e-20), "-1.00000e-20");
        assert_eq!(significant(0.0), "0");
        assert_eq!(number(f64::INFINITY, 3), "–");
        assert_eq!(minutes(90.0), "1.50");
        assert_eq!(p_text(Some(1e-5)), "1.0e-5");
        assert_eq!(p_text(Some(0.5)), "0.5000");
        assert_eq!(p_text(None), "–");
        assert_eq!(p_fixed(Some(1e-5)), "0.0000");
    }

    #[test]
    fn missing_value_counts_as_zero_unless_z_scored() {
        assert!(missing_as_zero(true, false));
        assert!(!missing_as_zero(true, true));
        assert!(!missing_as_zero(false, false));
    }

    #[test]
    fn axis_index_tolerates_float_noise_only() {
        assert_eq!(axis_index(2.0), Some(2));
        assert_eq!(axis_index(2.0 + 5e-7), Some(2));
        assert_eq!(axis_index(2.0 - 5e-7), Some(2));
        assert_eq!(axis_index(2.0 + 2e-6), None);
        assert_eq!(axis_index(1.5), None);
        assert_eq!(axis_index(-1.0), None);
        assert_eq!(axis_index(0.0), Some(0));
    }

    fn bm(row: usize, p: Option<f64>) -> Biomarker {
        Biomarker {
            row,
            hits: [1, 1],
            mean: [1.0, 1.0],
            sd: [0.0, 0.0],
            ratio: 1.0,
            p,
        }
    }

    #[test]
    fn biomarkers_filter_by_p_and_sort_undefined_p_last() {
        let rows = [
            bm(0, Some(0.5)),
            bm(1, None),
            bm(2, Some(0.01)),
            bm(3, Some(f64::NAN)),
        ];
        let order = |p_max, sort: bool| -> Vec<usize> {
            biomarker_rows(&table(&[], &[]), &rows, p_max, sort.then_some((9, false)))
                .iter()
                .map(|r| r.row)
                .collect()
        };
        // 1 or more keeps rows without p; below it they are dropped (NaN <= p_max is false).
        assert_eq!(order(1.0, false), [0, 1, 2, 3]);
        assert_eq!(order(0.05, false), [2]);
        assert_eq!(order(1.0, true)[..3], [2, 0, 1]);
        // NaN sorts after the undefined p (total_cmp puts positive NaN last).
        assert_eq!(order(1.0, true)[3], 3);
    }

    #[test]
    fn group_cells_count_missing_as_zero_and_an_anova_stands_last() {
        let t = table(
            &[1.0, 2.0, 3.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
            &["A", "A", "A", "B", "B", "B", "C", "C", "C"],
        );
        let groups = ["A", "B", "C"];
        let cells = group_cells(&t, 0, &groups, None);
        assert_eq!(cells.len(), 3 * 3 + 1);
        assert_eq!(cells.last().unwrap(), "0.0066");
        let cells = group_cells(&t, 0, &groups, Some("C"));
        assert_eq!(cells.len(), 3 * 4 + 1);
        assert_eq!(cells.last().unwrap(), "0.0066");
        let g: Vec<String> = groups.map(String::from).to_vec();
        assert_eq!(heads(&t, Mode::Groups, &g, true).len(), cells.len());
        assert_eq!(heads(&t, Mode::Groups, &g, false).len(), 3 * 3 + 1);
    }

    #[test]
    fn group_cells_are_readable() {
        let t = table(&[1.0, 2.0, 10.0], &["A"; 3]);
        assert_eq!(
            group_cells(&t, 0, &["A"], None)[..3],
            ["4.33333", "0.657", "3"]
        );
        // One group: nothing to compare, p = 1 like the old code.
        assert_eq!(group_cells(&t, 0, &["A"], None)[3], "1.0000");
    }

    #[test]
    fn lines_follow_the_mode() {
        let t = table(&[1.0], &[""]);
        assert_eq!(
            body_lines(&t, Mode::Values, false, false),
            [Line::Substance(0)]
        );
        assert_eq!(
            body_lines(&t, Mode::Values, true, true),
            [
                Line::Total,
                Line::Substance(0),
                Line::Ion(0, 0),
                Line::Ion(0, 1)
            ]
        );
        assert_eq!(body_lines(&t, Mode::Times, true, false).len(), 1);
    }

    #[test]
    fn view_has_blank_only_in_group_mode_and_total_only_for_values() {
        let t = table(&[1.0, 2.0], &["A", "BLANK"]);
        let v = BatchView::new(&t, Mode::Groups, false, true, "BLANK");
        assert_eq!(v.blank.as_deref(), Some("BLANK"));
        assert_eq!(v.heads.len(), 2 * 4 + 1);
        assert_eq!(v.lines, [Line::Substance(0)]);
        let v = BatchView::new(&t, Mode::Values, false, true, "BLANK");
        assert_eq!(v.blank, None);
        assert_eq!(v.lines, [Line::Total, Line::Substance(0)]);
        assert_eq!(v.cells(&t, 0), ["1", "2"]);
        assert_eq!(
            BatchView::new(&t, Mode::Times, false, true, "BLANK").cells(&t, 0),
            ["1.50", "1.50"]
        );
    }

    #[test]
    fn the_view_is_rebuilt_only_when_generation_or_view_change() {
        let t = table(&[1.0, 2.0], &["A", "BLANK"]);
        let mut c = BatchViewCache::default();
        for _ in 0..5 {
            c.get(1, &t, (Mode::Values, false, false), "BLANK", &None);
        }
        assert_eq!(c.rebuilds, 1);
        c.get(2, &t, (Mode::Values, false, false), "BLANK", &None);
        c.get(2, &t, (Mode::Groups, false, false), "BLANK", &None);
        c.get(2, &t, (Mode::Groups, true, false), "BLANK", &None);
        c.get(2, &t, (Mode::Groups, true, false), "OTHER", &None);
        assert_eq!(c.rebuilds, 5);
        let sort = Some((SortBy::Name, true));
        c.get(2, &t, (Mode::Groups, true, false), "OTHER", &sort);
        assert_eq!(c.rebuilds, 6);
    }

    #[test]
    fn biomarkers_sort_by_every_column_with_undefined_numbers_last() {
        let mut t = table(&[], &[]);
        t.rows = ["b", "C", "a"].map(|n| named(n, 60.0, &[])).into();
        t.rows[1].rt_s = 30.0;
        let mut rows = [bm(0, Some(0.5)), bm(1, None), bm(2, Some(0.01))];
        rows[0].ratio = f64::NAN;
        rows[1].ratio = 3.0;
        rows[2].hits = [0, 5];
        let order = |col, desc| -> Vec<usize> {
            let shown = biomarker_rows(&t, &rows, 1.0, Some((col, desc)));
            shown.iter().map(|r| r.row).collect()
        };
        assert_eq!(order(0, false), [2, 0, 1]);
        assert_eq!(order(0, true), [1, 0, 2]);
        assert_eq!(order(1, false)[0], 1);
        assert_eq!(order(2, false)[0], 2);
        assert_eq!(order(3, true)[0], 2);
        assert_eq!(order(8, false), [2, 1, 0]);
        assert_eq!(order(8, true), [1, 2, 0]);
        assert_eq!(order(9, false), [2, 0, 1]);
        assert_eq!(order(9, true), [0, 2, 1]);
    }

    fn named(name: &str, rt_s: f64, values: &[Option<f64>]) -> Row {
        Row {
            compound: 0,
            name: name.into(),
            rt_s,
            ions: vec![73],
            values: values.to_vec(),
            rts_s: values.to_vec(),
        }
    }

    #[test]
    fn the_batch_table_sorts_substances_with_their_ions_below_the_total() {
        let mut t = table(&[1.0, 2.0], &["A", "BLANK"]);
        t.sources = vec![4, 7];
        t.rows = vec![
            named("b", 10.0, &[Some(5.0), None]),
            named("C", 30.0, &[None, Some(1.0)]),
            named("a", 20.0, &[Some(9.0), Some(2.0)]),
        ];
        let view = |mode, ions, by: SortBy, desc| {
            BatchView::new(&t, mode, ions, true, "BLANK").sorted(&t, &Some((by, desc)))
        };
        let order = |mode, by, desc| -> Vec<usize> {
            let lines = view(mode, false, by, desc).lines.into_iter();
            lines
                .filter_map(|l| match l {
                    Line::Substance(i) => Some(i),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(order(Mode::Values, SortBy::Name, false), [2, 0, 1]);
        assert_eq!(order(Mode::Values, SortBy::Rt, true), [1, 2, 0]);
        // Not found in the run is last in both directions.
        assert_eq!(order(Mode::Values, SortBy::Run(4), false), [0, 2, 1]);
        assert_eq!(order(Mode::Times, SortBy::Run(4), true), [2, 0, 1]);
        assert_eq!(order(Mode::Values, SortBy::Run(7), true), [2, 1, 0]);
        // A run that is not in the table, or the other kind of column, changes nothing.
        assert_eq!(order(Mode::Values, SortBy::Run(5), true), [0, 1, 2]);
        assert_eq!(order(Mode::Groups, SortBy::Run(4), true), [0, 1, 2]);
        // Every statistic sorts by the number its cell shows.
        let v = BatchView::new(&t, Mode::Groups, false, true, "BLANK");
        for j in 0..v.heads.len() {
            let numbers: Vec<f64> = order(Mode::Groups, v.sort_by(&t, j), false)
                .into_iter()
                .map(|i| v.cells(&t, i)[j].parse().unwrap_or(f64::INFINITY))
                .collect();
            assert!(numbers.is_sorted(), "{:?}: {numbers:?}", v.heads[j]);
        }
        assert_eq!(
            view(Mode::Values, true, SortBy::Run(4), true).lines,
            [
                Line::Total,
                Line::Substance(2),
                Line::Ion(2, 0),
                Line::Substance(0),
                Line::Ion(0, 0),
                Line::Substance(1),
                Line::Ion(1, 0),
            ]
        );
    }

    #[test]
    fn missing_sorts_first() {
        assert!(missing_first(None) < missing_first(Some(-1e300)));
    }
}
