//! Batch quantification window: scans many runs on a worker thread against the open library and
//! shows the substance × run table (`md_core::batch`). Filters and groups apply without a rescan.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::errors;
use crate::lang::{self, Msg, msg, tf};
use crate::layout::{self, ToolWindow};
use crate::settings::{name_of, row};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use md_core::batch::{
    Act, DEFAULT_PARALLEL, Edits, Found, QuantSettings, RunResult, SampleGroups, SampleTable,
    ScanSettings, ShiftReference, Study, StudyResult, Table, TableSettings, path_key, run_key,
    run_study, table,
};
use md_core::batch::{
    ExportOptions, ExportPart, cell_ions, edited_runs, export_set, hit_index, hit_list, save_set,
};
use md_core::library::LibraryCompound;
use md_core::mid::frag_export;
use md_core::normalize::{Normalization, POOL_GROUP, Pool, apply, pool_mapping_text};
use md_core::ri::RiCalibration;
use md_core::settings::{AnalysisSettings, GcmsSettings, keys};
use md_core::view::{self, BatchView, BatchViewCache, Line, Mode, Sort, SortBy, Stat, Title};

use crate::Job;
use crate::identify::Library;

type Scanned = Option<StudyResult>;

struct Running {
    started: Instant,
    lib: Arc<Library>,
    /// Whether the scan runs the rescan (`Scan::rescan`).
    rescan: bool,
    job: Job<Scanned>,
}

struct Scan {
    lib: Arc<Library>,
    /// The runs, the pooled unknown substances (an untargeted scan), the scan errors and the quant ions.
    study: StudyResult,
    /// Whether the scan ran the rescan; then the quant ions of the window cannot change the table.
    rescan: bool,
    took: Duration,
    /// Per run: library index of a substance -> position in `RunResult::found`, so the details
    /// behind a cell are found without searching every frame.
    index: Vec<HashMap<usize, usize>>,
}

/// What `Batch::table` was built with: the table settings and the quant ions (`None`: the scan's own).
type TableKey = (TableSettings, Option<QuantSettings>);

/// Which normalisation (F13) the table shows; the table is derived again when this changes.
#[derive(Clone, PartialEq)]
struct Norm {
    kind: Kind,
    /// Library index of the internal standard.
    standard: Option<usize>,
    pool_group: String,
    pool_nearest: usize,
    pool_median: bool,
    z_score: bool,
    /// Runs and substances the user removed; part of the key because they change the shown table.
    edits: Edits,
}

/// How the shown table is displayed; changing it does not derive the table again.
struct View {
    mode: Mode,
    totals: bool,
    /// A line per quant ion under each substance (the old tree), with the raw ion integrals.
    ion_rows: bool,
    /// Also write the integral of every quant ion when exporting.
    export_ions: bool,
    /// Write the export for a spreadsheet with German locale (`;`, decimal comma).
    excel_de: bool,
    /// Replicate group of the blank runs (the old program's fixed name).
    blanks: String,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            totals: false,
            ion_rows: false,
            export_ions: false,
            excel_de: false,
            blanks: "BLANK".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    None,
    InternalStandard,
    TotalSignal,
    Pool,
}

impl Default for Norm {
    fn default() -> Self {
        Self {
            kind: Kind::None,
            standard: None,
            pool_group: POOL_GROUP.into(),
            pool_nearest: 2,
            pool_median: false,
            z_score: false,
            edits: Edits::default(),
        }
    }
}

/// Options of the scan itself: changing them needs a new run of the batch.
#[derive(Clone, PartialEq)]
struct ScanOptions {
    untargeted: bool,
    rescan: bool,
    /// Save the components of each run as `.cmp` (old Compound Detection Wizard).
    save_cmp: Option<md_core::batch::CmpTarget>,
    /// The Compound Detection Wizard's own "baseline correction" switch (algorithms.md §4b.4).
    baseline_correction: bool,
}

pub struct Batch {
    pub open: bool,
    paths: Vec<PathBuf>,
    options: ScanOptions,
    /// Runs in memory at once; each run is analysed in parallel anyway.
    parallel: usize,
    pub settings: TableSettings,
    /// The quant ions of the window; a change reaches the table of the scan (`results`).
    quant: QuantSettings,
    /// The sample table behind `settings.sample_groups`.
    samples: Option<Samples>,
    /// The applied settings (Analysis → Settings): scan settings and, when they change, the quant ions.
    applied: GcmsSettings,
    /// `applied.analysis()`, derived in `use_settings` when `applied` changes.
    analysis: AnalysisSettings,
    /// Whether the search is by retention time only (Analysis → RI calibration).
    rt_only: bool,
    job: Option<Running>,
    scan: Option<Scan>,
    /// Table of `scan` for these settings, or the pattern error; rebuilt when the settings change.
    table: Option<(TableKey, Result<Table, String>)>,
    norm: Norm,
    view: View,
    sort: Sort,
    /// Total intensities of the shown table (`generation`), when they are displayed.
    totals: (u64, Vec<f64>),
    /// `table` normalised as `norm` says.
    shown: Option<(Norm, Table)>,
    /// Counts the tables `shown` has held, so windows reading it know when it changed.
    generation: u64,
    /// Headings and lines of the table for `generation` and `view`.
    batch_view: BatchViewCache,
    /// File dates of the table's runs and how many could not be read; read once per table.
    times: Option<(Vec<i64>, usize)>,
    note: Msg,
    /// FRAG export being written; its note replaces `note` when done.
    frag_job: Option<Job<Msg>>,
}

/// A loaded sample table and the two columns that give run and group.
struct Samples {
    /// File name of the table, for the settings file.
    name: String,
    table: SampleTable,
    file: usize,
    group: usize,
    error: Option<String>,
}

impl Samples {
    /// File and chosen columns, for the settings file; none while the table gives no groups.
    fn source(&self) -> Option<String> {
        let col = |i: usize| &self.table.columns[i];
        self.error.is_none().then(|| {
            format!(
                "{} (files {}, groups {})",
                self.name,
                col(self.file),
                col(self.group)
            )
        })
    }

    /// Reads the chosen columns into `groups`; a bad table leaves no groups.
    fn apply(&mut self, groups: &mut SampleGroups) {
        match self.table.groups(self.file, self.group) {
            Ok(g) => (*groups, self.error) = (g, None),
            Err(e) => (*groups, self.error) = (SampleGroups::new(), Some(e)),
        }
    }
}

/// "Groups from table": replicate groups from a CSV/TSV table of file name → group, for runs whose
/// names do not tell them. Runs the table lacks keep the pattern's group.
fn samples_row(
    ui: &mut egui::Ui,
    samples: &mut Option<Samples>,
    groups: &mut SampleGroups,
    paths: &[PathBuf],
    note: &mut Msg,
) {
    let hint = lang::t(
        "Load a CSV, TSV or semicolon table with a column of run file names and a column \
         with the replicate group (e.g. samples.txt: CDF_FILE, TIME_POINT). It wins over \
         the pattern for the runs it names; other runs keep the pattern's group.",
        "Eine CSV-, TSV- oder Semikolon-Tabelle mit einer Spalte der Lauf-Dateinamen und einer \
         Spalte der Replikatgruppe laden (z. B. samples.txt: CDF_FILE, TIME_POINT). Sie hat Vorrang \
         vor dem Muster für die Läufe, die sie nennt; andere Läufe behalten die Gruppe des Musters.",
    );
    ui.label(lang::t(
        "Replicate groups from table",
        "Replikatgruppen aus Tabelle",
    ))
    .on_hover_text(hint);
    // The grid centres a cell that starts as one line in the row's last height, so wrapped lines
    // would run into the rows below; `vertical` starts at the top.
    ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(lang::t("Table…", "Tabelle…"))
                .on_hover_text(hint)
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter(
                        lang::t("Sample table", "Probentabelle"),
                        &["txt", "tsv", "csv"],
                    )
                    .pick_file()
            {
                match std::fs::read_to_string(&p)
                    .map_err(|e| e.to_string())
                    .and_then(|t| SampleTable::parse(&t))
                {
                    Ok(table) => {
                        let (file, group) = table.default_columns();
                        let mut s = Samples {
                            name: p.file_name().unwrap_or_default().to_string_lossy().into(),
                            table,
                            file,
                            group,
                            error: None,
                        };
                        s.apply(groups);
                        *samples = Some(s);
                    }
                    Err(e) => *note = msg!("{}: {}", "{}: {}", p.display(), errors::text(&e)),
                }
            }
            let Some(s) = samples else { return };
            let mut changed = false;
            let cols = [
                (
                    "File column",
                    lang::t("File column", "Dateispalte"),
                    lang::t(
                        "Column with the run file names.",
                        "Spalte mit den Lauf-Dateinamen.",
                    ),
                    &mut s.file,
                ),
                (
                    "Group column",
                    lang::t("Group column", "Gruppenspalte"),
                    lang::t(
                        "Column with the replicate group.",
                        "Spalte mit der Replikatgruppe.",
                    ),
                    &mut s.group,
                ),
            ];
            for (id, label, hover, col) in cols {
                egui::ComboBox::new(id, label)
                    .selected_text(&s.table.columns[*col])
                    .show_ui(ui, |ui| {
                        for (i, c) in s.table.columns.iter().enumerate() {
                            changed |= ui.selectable_value(col, i, c).changed();
                        }
                    })
                    .response
                    .on_hover_text(hover);
            }
            if changed {
                s.apply(groups);
            }
            match &s.error {
                Some(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, errors::text(e));
                }
                None => {
                    let found = (paths.iter())
                        .filter(|p| groups.contains_key(&run_key(&p.to_string_lossy())))
                        .count();
                    let n = paths.len();
                    ui.label(tf!(
                        "{found} of {n} runs in the table",
                        "{found} von {n} Läufen in der Tabelle"
                    ));
                }
            }
            if ui
                .button(lang::t("Remove", "Entfernen"))
                .on_hover_text(lang::t(
                    "Forget the table; the groups come from the pattern again.",
                    "Die Tabelle verwerfen; die Gruppen kommen wieder aus dem Muster.",
                ))
                .clicked()
            {
                (*samples, *groups) = (None, SampleGroups::new());
            }
        })
    });
    ui.end_row();
}

/// What a run without a group by hand gets: the table's group, else the pattern's, else (like
/// `table`) a group of its own or "all runs".
fn hint_text(from_table: Option<&String>, has_pattern: bool, has_table: bool) -> &str {
    match (from_table, has_pattern, has_table) {
        (Some(g), ..) => g,
        (None, true, _) => lang::t("pattern", "Muster"),
        (None, false, true) => lang::t("own group", "eigene Gruppe"),
        (None, false, false) => lang::t("all runs", "alle Läufe"),
    }
}

/// "Group per run": type a replicate group for a run; it wins over the table and the pattern. An
/// empty field takes the run back to them. `table` only fills the field's hint.
fn manual_groups_row(
    ui: &mut egui::Ui,
    manual: &mut SampleGroups,
    table: &SampleGroups,
    has_pattern: bool,
    paths: &[PathBuf],
) {
    let hint = lang::t(
        "Set the replicate group of single runs by hand. It wins over the table and the \
         pattern; an empty field leaves the run to them.",
        "Die Replikatgruppe einzelner Läufe von Hand setzen. Sie hat Vorrang vor Tabelle und \
         Muster; ein leeres Feld überlässt den Lauf ihnen.",
    );
    ui.label(lang::t("Group per run", "Gruppe pro Lauf"))
        .on_hover_text(hint);
    let set = (paths.iter())
        .filter(|p| manual.contains_key(&path_key(p)))
        .count();
    let n = paths.len();
    egui::CollapsingHeader::new(tf!("{set} of {n} runs set", "{set} von {n} Läufen gesetzt"))
        .id_salt("manual groups")
        .show(ui, |ui| {
            if ui
                .add_enabled(
                    !manual.is_empty(),
                    egui::Button::new(lang::t("Clear all", "Alle leeren")),
                )
                .clicked()
            {
                manual.clear();
            }
            let height = crate::layout::button_height(ui);
            let area =
                (egui::ScrollArea::vertical().id_salt("manual groups list")).max_height(200.0);
            crate::layout::rows(area, ui, height, paths.len(), |ui, row| {
                let path = &paths[row];
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let key = path_key(path);
                let mut text = manual.get(&key).cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    let edit = crate::style::line_edit(&mut text)
                        .desired_width(100.0)
                        .hint_text(hint_text(
                            table.get(&run_key(&name)),
                            has_pattern,
                            !table.is_empty(),
                        ));
                    let edit = ui.add(edit);
                    // After the field, so a long name does not push it out of the window.
                    let label = (ui.label(name.as_ref())).on_hover_text(path.display().to_string());
                    if edit.labelled_by(label.id).changed() {
                        if text.trim().is_empty() {
                            manual.remove(&key);
                        } else {
                            manual.insert(key, text);
                        }
                    }
                });
            });
        });
    ui.end_row();
}

/// "Save components as .cmp": off, next to each run, or into a chosen folder.
fn save_cmp_row(ui: &mut egui::Ui, target: &mut Option<md_core::batch::CmpTarget>) {
    use md_core::batch::CmpTarget;
    let hint = lang::t(
        "Also save the components of each run as run.cmp, with the RI of the search, \
         like the old Compound Detection Wizard. Saved runs load in \"Results of the \
         active run\" and scan faster as batch input. Applies to the next scan.",
        "Die Komponenten jedes Laufs zusätzlich als run.cmp speichern, mit dem RI der Suche, \
         wie der alte Compound Detection Wizard. Gespeicherte Läufe laden in „Ergebnisse des \
         aktiven Laufs“ und werden als Batch-Eingabe schneller durchsucht. Gilt ab dem nächsten Scan.",
    );
    let name = ui
        .label(lang::t(
            "Save components as .cmp",
            "Komponenten als .cmp speichern",
        ))
        .on_hover_text(hint);
    ui.horizontal(|ui| {
        let mut on = target.is_some();
        if ui
            .add(egui::Checkbox::without_text(&mut on))
            .labelled_by(name.id)
            .on_hover_text(hint)
            .changed()
        {
            *target = on.then_some(CmpTarget::BesideRun);
        }
        let Some(t) = target else { return };
        ui.label(match t {
            CmpTarget::BesideRun => lang::t("next to each run", "neben jedem Lauf").into(),
            CmpTarget::Dir(d) => d.display().to_string(),
        });
        if ui.button(lang::t("Folder…", "Ordner…")).clicked()
            && let Some(d) = rfd::FileDialog::new().pick_folder()
        {
            *t = CmpTarget::Dir(d);
        }
        if matches!(t, CmpTarget::Dir(_))
            && ui
                .button(lang::t("Next to runs", "Neben die Läufe"))
                .clicked()
        {
            *t = CmpTarget::BesideRun;
        }
    });
    ui.end_row();
}

impl Default for Batch {
    fn default() -> Self {
        Self {
            open: false,
            paths: Vec::new(),
            // 15 example runs: 1.1 s with 1, 0.17 s with 4 (90 MiB), 0.10 s with 15 (189 MiB).
            parallel: DEFAULT_PARALLEL,
            options: ScanOptions {
                untargeted: false,
                rescan: false,
                save_cmp: None,
                baseline_correction: false,
            },
            settings: TableSettings::default(),
            quant: QuantSettings::default(),
            samples: None,
            applied: GcmsSettings::default(),
            analysis: GcmsSettings::default().analysis(),
            rt_only: false,
            job: None,
            scan: None,
            table: None,
            norm: Norm::default(),
            view: View::default(),
            totals: (0, Vec::new()),
            shown: None,
            generation: 0,
            sort: None,
            batch_view: BatchViewCache::default(),
            times: None,
            note: Msg::default(),
            frag_job: None,
        }
    }
}

impl Batch {
    /// Takes the applied settings; changed `QUANT_*` values replace those of the window.
    pub fn use_settings(&mut self, applied: &GcmsSettings, rt_only: bool) {
        self.rt_only = rt_only;
        if self.applied != *applied {
            let analysis = applied.analysis();
            if analysis.quant != self.analysis.quant {
                self.quant = analysis.quant.clone();
            }
            self.applied = applied.clone();
            self.analysis = analysis;
        }
    }

    /// The table as shown (normalised) with a number that changes whenever it is rebuilt.
    pub fn shown_table(&self) -> Option<(u64, &Table)> {
        self.shown.as_ref().map(|s| (self.generation, &s.1))
    }

    /// A finished scan, as if the batch had run; for tests that draw the result table.
    #[cfg(test)]
    pub fn finished(&mut self, lib: Arc<Library>, runs: Vec<RunResult>) {
        self.scan = Some(Scan {
            lib,
            index: hit_index(&runs),
            study: StudyResult {
                runs,
                ..Default::default()
            },
            rescan: false,
            took: Duration::ZERO,
        });
    }

    /// A loaded sample table, as if picked with "Table…"; for the layout tests.
    #[cfg(test)]
    pub fn sample_table(&mut self, name: &str, text: &str) {
        let table = SampleTable::parse(text).unwrap();
        let (file, group) = table.default_columns();
        self.samples = Some(Samples {
            name: name.into(),
            table,
            file,
            group,
            error: None,
        });
    }

    /// Whether the shown table is z-scored; a missing value cannot count as 0 there.
    pub fn z_scored(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| s.0.z_score)
    }

    pub fn window(
        &mut self,
        ctx: &egui::Context,
        lib: Option<&Arc<Library>>,
        cal: Option<&RiCalibration>,
        reference: Option<(&str, f64)>,
    ) {
        self.poll(ctx);
        let mut open = self.open;
        // As tall as the room below its spot (`tool_window` caps it), so the result table gets the
        // room the settings leave.
        egui::Window::new(lang::t("Batch quantification", "Batch-Quantifizierung"))
            .id(egui::Id::unique("Batch quantification"))
            .tool_window(ctx, 2, [900.0, 2000.0])
            .open(&mut open)
            .show(ctx, |ui| self.contents(ui, lib, cal, reference));
        self.open = open;
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.frag_job
            && let Some(r) = job.poll(|| lang::t("MID export", "MID-Export").into())
        {
            (self.note, self.frag_job) = (r.unwrap_or_else(|e| e), None);
        }
        let Some(job) = &self.job else { return };
        match job.job.poll(|| lang::t("Batch", "Der Batch").into()) {
            Some(Ok(Some(done))) => {
                self.scan = Some(Scan {
                    lib: job.lib.clone(),
                    index: hit_index(&done.runs),
                    study: done,
                    rescan: job.rescan,
                    took: job.started.elapsed(),
                });
                (self.table, self.note) = (None, Msg::default());
            }
            Some(Ok(None)) => self.note = msg!("Cancelled.", "Abgebrochen."),
            None => {
                // Keeps the progress bar moving.
                ctx.request_repaint_after(Duration::from_millis(200));
                return;
            }
            Some(Err(e)) => self.note = e,
        }
        self.job = None;
    }

    fn start(
        &mut self,
        ctx: &egui::Context,
        lib: &Arc<Library>,
        cal: Option<&RiCalibration>,
        reference: Option<(&str, f64)>,
    ) {
        let mut s = ScanSettings {
            // Like the single-run search: only a substance with an RI can be the reference.
            shift: cal
                .and(reference)
                .and_then(|(name, cutoff)| ShiftReference::find(&lib.compounds, name, cutoff)),
            untargeted: self.options.untargeted,
            save_cmp: self.options.save_cmp.clone(),
            baseline_correction: self.options.baseline_correction,
            ..self.applied.scan(cal.cloned())
        };
        // The window's own quant ions (they may differ from the applied ones).
        s.analysis.quant = self.quant.clone();
        let rescan = self.options.rescan;
        let (paths, l, parallel) = (self.paths.clone(), lib.clone(), self.parallel);
        let total = paths.len();
        let job = Job::spawn(ctx, move |done, cancel| {
            let study = Study {
                runs: &paths,
                library: &l.compounds,
                prepared: &l.prepared,
                scan: &s,
                rescan,
                parallel,
            };
            run_study(&study, done, cancel)
        });
        job.progress.set_total(total);
        self.job = Some(Running {
            started: Instant::now(),
            lib: lib.clone(),
            rescan: self.options.rescan,
            job,
        });
    }

    /// Scan options, quant ions and the filters of the table.
    pub fn settings_grid(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        let quant = &mut self.quant;
        egui::Grid::new("batch settings").num_columns(2).show(ui, |ui| {
            row(
                ui,
                lang::t(
                    "Replicate groups (regex on file name)",
                    "Replikatgruppen (Regex auf Dateinamen)",
                ),
                "",
                lang::t(
                    "Group = first capture group, else the whole match. A file without a match is a \
                     group of its own, so it passes any reproducibility filter. Empty: one group.",
                    "Gruppe = erste Erfassungsgruppe, sonst der ganze Treffer. Eine Datei ohne Treffer \
                     ist eine eigene Gruppe und besteht so jeden Reproduzierbarkeitsfilter. Leer: eine Gruppe.",
                ),
                crate::style::line_edit(&mut s.replicates)
                    .hint_text(lang::t(r"e.g. ^(.+)_\d+\.cdf$", r"z. B. ^(.+)_\d+\.cdf$")),
            );
            samples_row(
                ui,
                &mut self.samples,
                &mut s.sample_groups,
                &self.paths,
                &mut self.note,
            );
            manual_groups_row(
                ui,
                &mut s.manual_groups,
                &s.sample_groups,
                !s.replicates.is_empty(),
                &self.paths,
            );
            row(
                ui,
                lang::t(
                    "Min. reproducibility in a group",
                    "Min. Reproduzierbarkeit in einer Gruppe",
                ),
                "",
                lang::t(
                    "Keep a substance only if some replicate group quantifies it in at least this share \
                     of its runs.",
                    "Eine Substanz nur behalten, wenn eine Replikatgruppe sie in mindestens diesem Anteil \
                     ihrer Läufe quantifiziert.",
                ),
                egui::Slider::new(&mut s.min_reproducibility, 0.0..=1.0),
            );
            row(
                ui,
                lang::t("Untargeted", "Ungezielt"),
                "",
                lang::t(
                    "Also list components without a library hit: they are pooled over all runs into \
                     unknown substances. Applies to the next scan.",
                    "Auch Komponenten ohne Bibliothekstreffer aufführen: Sie werden über alle Läufe zu \
                     unbekannten Substanzen zusammengefasst. Gilt ab dem nächsten Scan.",
                ),
                egui::Checkbox::without_text(&mut self.options.untargeted),
            );
            save_cmp_row(ui, &mut self.options.save_cmp);
            row(
                ui,
                name_of(keys::BASELINE_CORRECTION),
                "",
                lang::t(
                    "Subtract each scan's stored baseline from every run, like the switch in the old \
                     Compound Detection Wizard. Only old type 1 caches (FastFlight .bin/.idx) store \
                     one; other runs stay unchanged. Applies to the next scan.",
                    "Die gespeicherte Basislinie jedes Scans von jedem Lauf abziehen, wie der Schalter im \
                     alten Compound Detection Wizard. Nur alte Typ-1-Caches (FastFlight .bin/.idx) \
                     speichern eine; andere Läufe bleiben unverändert. Gilt ab dem nächsten Scan.",
                ),
                egui::Checkbox::without_text(&mut self.options.baseline_correction),
            );
        });
        crate::guided::advanced(ui, "batch settings", |ui| {
            egui::Grid::new("batch advanced").show(ui, |ui| {
                row(
                    ui,
                    lang::t("Runs in memory at once", "Läufe gleichzeitig im Speicher"),
                    "",
                    lang::t(
                        "How many files are read at the same time; each run is analysed in parallel anyway. \
                         Fewer need less memory.",
                        "Wie viele Dateien gleichzeitig gelesen werden; jeder Lauf wird ohnehin parallel analysiert. \
                         Weniger braucht weniger Speicher.",
                    ),
                    egui::DragValue::new(&mut self.parallel).range(1..=64),
                );
                row(
                    ui,
                    lang::t("Quant ions per substance", "Quant-Ionen pro Substanz"),
                    keys::QUANT_ION_NUMBER,
                    lang::t(
                        "How many ions of each substance are integrated and summed. Only for substances whose library entry names no quant ions.",
                        "Wie viele Ionen jeder Substanz integriert und summiert werden. Nur für Substanzen, deren Bibliothekseintrag keine Quant-Ionen nennt.",
                    ),
                    egui::DragValue::new(&mut quant.ion_number).range(1..=20),
                );
                row(
                    ui,
                    lang::t("Min. distance of quant ions", "Min. Abstand der Quant-Ionen"),
                    keys::QUANT_MIN_DIST_IONS,
                    lang::t(
                        "Quant ions of one substance are preferably at least this many m/z apart. Only for substances whose library entry names no quant ions.",
                        "Quant-Ionen einer Substanz liegen möglichst mindestens so viele m/z auseinander. Nur für Substanzen, deren Bibliothekseintrag keine Quant-Ionen nennt.",
                    ),
                    egui::DragValue::new(&mut quant.min_dist)
                        .range(0.0..=100.0)
                        .speed(0.1),
                );
                row(
                    ui,
                    lang::t("Quant ion quality cut-off", "Qualitätsschwelle der Quant-Ionen"),
                    keys::QUANT_QUALITY_CUTOFF,
                    lang::t(
                        "Ions whose peak quality is below this (lower is better) are picked first. Only for substances whose library entry names no quant ions.",
                        "Ionen, deren Peak-Qualität darunter liegt (niedriger ist besser), werden zuerst gewählt. Nur für Substanzen, deren Bibliothekseintrag keine Quant-Ionen nennt.",
                    ),
                    egui::DragValue::new(&mut quant.quality_cutoff)
                        .range(0.0..=100.0)
                        .speed(0.1),
                );
                row(
                    ui,
                    lang::t("Min. quant ions found", "Min. gefundene Quant-Ionen"),
                    "",
                    lang::t(
                        "A value counts only if at least this many of the substance's quant ions were found.",
                        "Ein Wert zählt nur, wenn mindestens so viele Quant-Ionen der Substanz gefunden wurden.",
                    ),
                    egui::DragValue::new(&mut s.min_ions).range(1..=20),
                );
                row(
                    ui,
                    lang::t(
                        "Min. signal-to-noise of an ion",
                        "Min. Signal-Rausch-Verhältnis eines Ions",
                    ),
                    "",
                    lang::t(
                        "An ion counts only if its peak has at least this signal-to-noise ratio (old \
                         \"Req. S/N\").",
                        "Ein Ion zählt nur, wenn sein Peak mindestens dieses Signal-Rausch-Verhältnis hat (alt \
                         „Req. S/N“).",
                    ),
                    egui::DragValue::new(&mut s.min_sn)
                        .range(0.0..=1e6)
                        .speed(0.1),
                );
                let hint = lang::t(
                    "A value counts only if the mean peak quality of its ions is at most this. \
                     Off: no limit.",
                    "Ein Wert zählt nur, wenn die mittlere Peak-Qualität seiner Ionen höchstens so groß ist. \
                     Aus: keine Grenze.",
                );
                let name = ui
                    .label(lang::t("Max. discrepancy index", "Max. Diskrepanzindex"))
                    .on_hover_text(hint);
                let mut limit = s.max_discrepancy.is_finite();
                ui.horizontal(|ui| {
                    ui.add(egui::Checkbox::without_text(&mut limit))
                        .labelled_by(name.id)
                        .on_hover_text(hint);
                    let mut v = if limit { s.max_discrepancy } else { 0.0 };
                    ui.add_enabled(limit, egui::DragValue::new(&mut v).range(0.0..=1e6).speed(0.1))
                        .labelled_by(name.id)
                        .on_hover_text(hint)
                        .on_disabled_hover_text(lang::t(
                            "Tick the box to set a limit.",
                            "Das Kästchen ankreuzen, um eine Grenze zu setzen.",
                        ));
                    s.max_discrepancy = if limit { v } else { f32::INFINITY };
                });
                ui.end_row();
                row(
                    ui,
                    lang::t("Rescan missing ions", "Fehlende Ionen erneut suchen"),
                    "",
                    lang::t(
                        "Search the ion traces again in the window of the RI difference around the expected \
                         positions. Applies to the next scan, with the quant ions chosen now.",
                        "Die Ionenspuren im Fenster der RI-Differenz um die erwarteten Positionen erneut \
                         durchsuchen. Gilt ab dem nächsten Scan, mit den jetzt gewählten Quant-Ionen.",
                    ),
                    egui::Checkbox::without_text(&mut self.options.rescan),
                );
            });
            crate::settings::ranges(
                ui,
                keys::QUANT_EXCL_IONS,
                lang::t(
                    "Ions avoided as quant ions",
                    "Als Quant-Ionen gemiedene Ionen",
                ),
                lang::t(
                    "Ion ranges (m/z from–to) not picked as quant ions while other ions are left. Only for substances whose library entry names no quant ions.\nOld key: QUANT_EXCL_IONS",
                    "Ionenbereiche (m/z von–bis), die nicht als Quant-Ionen gewählt werden, solange andere Ionen übrig sind. Nur für Substanzen, deren Bibliothekseintrag keine Quant-Ionen nennt.\nAlter Schlüssel: QUANT_EXCL_IONS",
                ),
                &mut quant.excluded,
            );
        });
    }

    /// Whether `lib` was prepared for the search settings and the RT-only mode that apply now.
    fn library_ready(&self, lib: &Library) -> bool {
        lib.settings == self.analysis.search && lib.prepared.is_rt_only() == self.rt_only
    }

    /// Progress and Cancel while a scan runs, else Start and what it will use.
    pub fn job_row(
        &mut self,
        ui: &mut egui::Ui,
        lib: Option<&Arc<Library>>,
        cal: Option<&RiCalibration>,
        reference: Option<(&str, f64)>,
    ) {
        ui.horizontal(|ui| match &self.job {
            Some(job) => {
                let (d, total) = (job.job.progress.done(), job.job.progress.total());
                let text = match d >= total {
                    // Pooling and the rescan run after the last file.
                    true => lang::t("pooling and rescanning…", "zusammenfassen und erneut suchen…")
                        .into(),
                    false => tf!("{d} / {} runs", "{d} / {} Läufe", total),
                };
                ui.add(
                    egui::ProgressBar::new(d as f32 / total.max(1) as f32)
                        .text(text)
                        .desired_width(300.0),
                );
                if ui.button(lang::t("Cancel", "Abbrechen")).clicked() {
                    job.job.cancel.cancel();
                }
            }
            None => {
                // Not while the library is rebuilt for new search settings or a switch of RT-only: it
                // would be scaled differently, and the calibration is hidden meanwhile.
                let ready = lib.filter(|l| !self.paths.is_empty() && self.library_ready(l));
                if ui
                    .add_enabled(ready.is_some(), egui::Button::new(lang::t("Start", "Starten")))
                    .clicked()
                    && let Some(l) = ready
                {
                    self.start(ui.ctx(), l, cal, reference);
                }
                match lib {
                    Some(l) => ui.label(match cal.is_some() {
                        true => tf!("Library {}, RI calibrated", "Bibliothek {}, RI kalibriert", l.name),
                        false => tf!(
                            "Library {}, no RI calibration",
                            "Bibliothek {}, keine RI-Kalibrierung",
                            l.name
                        ),
                    }),
                    None => ui.label(lang::t(
                        "Open a library first (File → Open library).",
                        "Erst eine Bibliothek öffnen (Datei → Bibliothek öffnen).",
                    )),
                };
                if lib.is_some_and(|l| !self.library_ready(l)) {
                    ui.label(lang::t(
                        "Library is being prepared for the new search or RT-only settings.",
                        "Die Bibliothek wird für die neuen Such- oder Nur-RT-Einstellungen vorbereitet.",
                    ));
                }
                if self.paths.is_empty() {
                    ui.label(lang::t("Add runs first.", "Läufe fehlen."));
                }
                ui.label(&*self.note);
            }
        });
    }

    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        lib: Option<&Arc<Library>>,
        cal: Option<&RiCalibration>,
        reference: Option<(&str, f64)>,
    ) {
        self.runs_row(ui);
        // A short screen scrolls the settings, so the result table below stays on it. Measured on
        // the screen: the window's own height follows its content and would shrink with the cap.
        egui::ScrollArea::vertical()
            .id_salt("batch settings")
            .auto_shrink([false, true])
            .max_height(ui.ctx().content_rect().height() * 0.4)
            .show(ui, |ui| self.settings_grid(ui));
        self.job_row(ui, lib, cal, reference);
        self.results(ui);
    }

    /// Runs scanned and errors of the last scan, for the guided Start step.
    pub fn summary(&self) -> Option<(usize, usize)> {
        self.scan
            .as_ref()
            .map(|s| (s.study.runs.len(), s.study.errors.len()))
    }

    /// Whether runs are chosen; the guided steps go on once they are.
    pub fn has_runs(&self) -> bool {
        !self.paths.is_empty()
    }

    /// The guided component detection is the batch that saves the components; it starts with that on.
    /// Returns whether it was off, so a cancelled detection can switch it off again.
    pub fn save_cmp_by_default(&mut self) -> bool {
        let off = self.options.save_cmp.is_none();
        (self.options.save_cmp).get_or_insert(md_core::batch::CmpTarget::BesideRun);
        off
    }

    pub fn stop_saving_cmp(&mut self) {
        self.options.save_cmp = None;
    }

    #[cfg(test)]
    pub fn saves_cmp(&self) -> bool {
        self.options.save_cmp.is_some()
    }

    /// The `.cmp` choice alone, for the guided component detection.
    pub fn cmp_grid(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("batch cmp").show(ui, |ui| save_cmp_row(ui, &mut self.options.save_cmp));
    }

    pub fn runs_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .button(lang::t("Add runs…", "Läufe hinzufügen…"))
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("NetCDF", &["cdf", "CDF", "nc"])
                    .add_filter(
                        lang::t(
                            "Old MetaboliteDetector (.bin + .idx)",
                            "Alter MetaboliteDetector (.bin + .idx)",
                        ),
                        &["bin"],
                    )
                    .add_filter(
                        lang::t(
                            "FastFlight raw data (MsData.FFT)",
                            "FastFlight-Rohdaten (MsData.FFT)",
                        ),
                        &["FFT", "fft"],
                    )
                    .add_filter(
                        lang::t("Saved components (.cmp)", "Gespeicherte Komponenten (.cmp)"),
                        &["cmp", "CMP"],
                    )
                    .pick_files()
            {
                self.paths.extend(p);
                self.paths.sort();
                self.paths.dedup();
            }
            if ui.button(lang::t("Clear", "Leeren")).clicked() {
                self.paths.clear();
            }
            ui.label(tf!("{} runs", "{} Läufe", self.paths.len()));
        });
    }

    /// The last scan: its summary, normalisation, exports and the table.
    fn results(&mut self, ui: &mut egui::Ui) {
        let Some(scan) = &self.scan else { return };
        // Without a rescan the window's quant ions can still pick from the scanned ions; with one,
        // they would need ions the scan did not look for, so the table keeps the scan's own.
        let quant = (!scan.rescan).then(|| self.quant.clone());
        let quant_changed = scan.rescan && self.quant != scan.study.quant;
        let table_quant = quant.as_ref().unwrap_or(&scan.study.quant);
        let stale = self
            .table
            .as_ref()
            .is_none_or(|t| t.0.0 != self.settings || t.0.1 != quant);
        if stale {
            let t = table(
                &scan.study,
                &scan.lib.compounds,
                &self.settings,
                quant.as_ref(),
            )
            .map_err(|e| e.to_string());
            self.table = Some(((self.settings.clone(), quant.clone()), t));
            (self.shown, self.times, self.norm.edits) = (None, None, Edits::default());
        }
        ui.separator();
        ui.label(tf!(
            "{} runs scanned in {} against {}; {} unknown substances, {} ions added by the rescan",
            "{} Läufe in {} gegen {} durchsucht; {} unbekannte Substanzen, {} Ionen durch die erneute Suche ergänzt",
            scan.study.runs.len(),
            crate::view::took(scan.took),
            scan.lib.name,
            scan.study.extra.len(),
            scan.study.rescanned
        ));
        if quant_changed {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                lang::t(
                    "Quant ions changed: scan again to apply them",
                    "Quant-Ionen geändert, erneut scannen",
                ),
            );
        }
        for e in &scan.study.errors {
            ui.colored_label(ui.visuals().error_fg_color, errors::text(e));
        }
        match self.table.as_ref().map(|t| &t.1) {
            Some(Ok(t)) => {
                norm_controls(ui, &mut self.norm, t);
                pool_notes(ui, &self.norm, t, &scan.study.runs, &mut self.times);
                if self.shown.as_ref().is_none_or(|s| s.0 != self.norm) {
                    let times = self.times.as_ref().map(|t| t.0.as_slice());
                    self.shown = Some((self.norm.clone(), shown_table(t, &self.norm, times)));
                    self.generation += 1;
                }
                if let Some((_, shown)) = &self.shown {
                    ui.horizontal_wrapped(|ui| {
                        let ex = Export {
                            scan,
                            settings: &self.settings,
                            quant: table_quant,
                            extra: [
                                vec![(
                                    "GROUP_SOURCE",
                                    self.settings.group_source(
                                        self.samples.as_ref().and_then(Samples::source).as_deref(),
                                        &scan
                                            .study
                                            .runs
                                            .iter()
                                            .map(|r| r.path.clone())
                                            .collect::<Vec<_>>(),
                                    ),
                                )],
                                shown_settings(&self.norm, shown, t.runs.len()),
                                scan_settings(scan),
                                vec![(
                                    "QUANT_CHANGED_AFTER_SCAN",
                                    (table_quant != &scan.study.quant).to_string(),
                                )],
                            ]
                            .concat(),
                            ions: self.view.export_ions,
                            excel_de: self.view.excel_de,
                            blank: &self.view.blanks,
                            group_stats: !self.norm.z_score,
                        };
                        if let Some(note) = export_button(ui, shown, &ex) {
                            self.note = note;
                        }
                        let times = self.times.as_ref().map(|t| t.0.as_slice());
                        pool_mapping_button(ui, t, &self.norm, times, &mut self.note);
                        if self.frag_job.is_none()
                            && let Some(rx) = frag_button(ui, shown, scan)
                        {
                            (self.note, self.frag_job) =
                                (msg!("Exporting MIDs…", "MIDs werden exportiert…"), Some(rx));
                        }
                    });
                    let shape = |v: &View| (v.mode, v.ion_rows, v.totals);
                    let groups = &self
                        .batch_view
                        .get(
                            self.generation,
                            shown,
                            shape(&self.view),
                            &self.view.blanks,
                            &self.sort,
                        )
                        .groups;
                    view_controls(
                        ui,
                        &mut self.view,
                        &mut self.norm.edits,
                        groups,
                        self.norm.z_score,
                    );
                    // The controls may have changed the view; a hit when they did not.
                    let bv = self.batch_view.get(
                        self.generation,
                        shown,
                        shape(&self.view),
                        &self.view.blanks,
                        &self.sort,
                    );
                    if self.view.totals && self.totals.0 != self.generation {
                        self.totals = (self.generation, shown.total_intensities());
                    }
                    let totals = self.view.totals.then_some(self.totals.1.as_slice());
                    let d = Detail {
                        scan,
                        settings: &self.settings,
                    };
                    let sort = &mut self.sort;
                    if let Some(act) =
                        table_view(ui, shown, &self.norm, &self.view, sort, totals, bv, &d)
                    {
                        self.norm.edits.apply(act, t.runs.len());
                    }
                }
            }
            Some(Err(e)) => {
                let e = errors::text(e);
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    tf!("Replicate pattern: {e}", "Replikatmuster: {e}"),
                );
            }
            None => {}
        }
    }
}

/// "Export MIDs" of the old batch table: isotopomer shares of the fragments in each shown
/// substance's `FRAG` feature, written on a worker thread that sends back a note.
fn frag_button(ui: &mut egui::Ui, t: &Table, scan: &Scan) -> Option<Job<Msg>> {
    if !ui
        .button(lang::t("Export MIDs (FRAG)…", "MIDs exportieren (FRAG)…"))
        .on_hover_text(lang::t(
            "Total ion counts and isotopomer shares of the fragments in each substance's FRAG feature, e.g. (174/8)(261/5).",
            "Gesamtionenzahlen und Isotopomer-Anteile der Fragmente im FRAG-Merkmal jeder Substanz, z. B. (174/8)(261/5).",
        ))
        .clicked()
    {
        return None;
    }
    let p = rfd::FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name("mids.csv")
        .save_file()?;
    let rows: Vec<usize> = t.rows.iter().map(|r| r.compound).collect();
    let sources = t.sources.clone();
    let (lib, extra, runs) = (
        scan.lib.clone(),
        scan.study.extra.clone(),
        scan.study.runs.clone(),
    );
    Some(Job::spawn(ui.ctx(), move |_, _| {
        let n = lib.compounds.len();
        // Unknowns of an untargeted scan follow the library's entries.
        let compounds: Vec<(usize, &LibraryCompound)> = (rows.into_iter())
            .filter_map(|i| {
                Some((
                    i,
                    lib.compounds
                        .get(i)
                        .or_else(|| extra.get(i.checked_sub(n)?))?,
                ))
            })
            .collect();
        let e = frag_export(&shown_runs(&runs, &sources), &compounds);
        let written = md_core::atomic::write(&p, &e.csv);
        Msg::new(|| {
            let mut note = match &written {
                Ok(()) => tf!("Saved {}", "Gespeichert: {}", p.display()),
                Err(err) => tf!("Export failed: {err}", "Export fehlgeschlagen: {err}"),
            };
            for m in &e.errors {
                note += &format!("\n{}", errors::text(m));
            }
            match e.warnings.len() {
                0 => {}
                1 => note += &format!("\n{}", errors::text(&e.warnings[0])),
                n => {
                    note += &tf!(
                        "\n{n} substances have no fragment (FRAG) defined.",
                        "\nFür {n} Substanzen ist kein Fragment (FRAG) definiert."
                    )
                }
            }
            note
        })
    }))
}

/// The scanned runs of the shown table's columns, in its order: removed runs stay out of exports.
fn shown_runs(runs: &[RunResult], sources: &[usize]) -> Vec<RunResult> {
    sources
        .iter()
        .filter_map(|i| runs.get(*i).cloned())
        .collect()
}

/// What an export writes besides the table itself.
struct Export<'a> {
    scan: &'a Scan,
    settings: &'a TableSettings,
    /// The quant ions the table was built with.
    quant: &'a QuantSettings,
    /// Settings of the shown table that `TableSettings` does not hold (normalisation, removals).
    extra: Vec<(&'static str, String)>,
    /// Also write the integral of every quant ion.
    ions: bool,
    /// Convert the files for a spreadsheet with German locale (`md_core::csv::to_excel_de`).
    excel_de: bool,
    /// The replicate group the group statistics test against (if the table has it).
    blank: &'a str,
    /// Write the group statistics; not for z-scores, which the view does not show them for either.
    group_stats: bool,
}

/// Normalisation and edits of the shown table, for the settings file next to an export.
fn shown_settings(n: &Norm, t: &Table, base_runs: usize) -> Vec<(&'static str, String)> {
    let name = |c: Option<usize>| {
        (t.rows.iter().find(|r| Some(r.compound) == c))
            .map_or_else(|| "none chosen".into(), |r| r.name.clone())
    };
    let normalisation = match n.kind {
        Kind::None => "none".into(),
        Kind::InternalStandard => format!("internal standard {}", name(n.standard)),
        Kind::TotalSignal => "total signal".into(),
        Kind::Pool => format!(
            "pool group {}, nearest {} runs, {}",
            n.pool_group,
            n.pool_nearest,
            if n.pool_median { "median" } else { "mean" }
        ),
    };
    vec![
        ("NORMALISATION", normalisation),
        ("Z_SCORE", n.z_score.to_string()),
        (
            "REMOVED_RUNS",
            (base_runs - t.runs.len().min(base_runs)).to_string(),
        ),
        ("REMOVED_SUBSTANCES", n.edits.rows.len().to_string()),
    ]
}

/// How the runs were scanned, for the settings file next to an export.
fn scan_settings(scan: &Scan) -> Vec<(&'static str, String)> {
    vec![
        ("LIBRARY", scan.lib.name.clone()),
        ("RT_ONLY", scan.lib.prepared.is_rt_only().to_string()),
        ("SEARCH_CUTOFF", scan.lib.settings.cutoff.to_string()),
        ("RUNS_SCANNED", scan.study.runs.len().to_string()),
        ("UNKNOWN_SUBSTANCES", scan.study.extra.len().to_string()),
        ("IONS_ADDED_BY_RESCAN", scan.study.rescanned.to_string()),
    ]
}

/// The export has the values the table shows, plus the replicate groups and the settings used
/// next to it, and with `ex.ions` the raw integral of every quant ion. Returns a note after a
/// save attempt.
fn export_button(ui: &mut egui::Ui, t: &Table, ex: &Export) -> Option<Msg> {
    if !ui
        .button(lang::t("Export CSV…", "CSV exportieren…"))
        .clicked()
    {
        return None;
    }
    let p = rfd::FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name("results.csv")
        .save_file()?;
    Some(match save_results(&p, t, ex) {
        Ok(note) => note,
        Err(e) => msg!("Export failed: {e}", "Export fehlgeschlagen: {e}"),
    })
}

/// Writes the files of the export next to the results CSV `p` (`md_core::batch::export_set`);
/// the note names what was saved and what could not be.
fn save_results(p: &Path, t: &Table, ex: &Export) -> std::io::Result<Msg> {
    let runs: Option<Vec<&RunResult>> = ex.ions.then(|| {
        (t.sources.iter())
            .filter_map(|i| ex.scan.study.runs.get(*i))
            .collect()
    });
    let options = ExportOptions {
        quant: ex.quant,
        settings: ex.settings,
        extra: &ex.extra,
        ions: runs.as_deref(),
        group_stats: ex.group_stats,
        blank: ex.blank,
    };
    let saved = save_set(export_set(t, p, &options), ex.excel_de)?;
    let written: Vec<String> = (saved.written.iter())
        .map(|p| p.display().to_string())
        .collect();
    let failed: Vec<Msg> = (saved.failed.into_iter())
        .map(|(part, _, e)| {
            let what = part_name(part);
            msg!("{what}: {e}", "{what}: {e}")
        })
        .collect();
    Ok(Msg::new(|| {
        let mut text = tf!("Saved {}", "Gespeichert: {}", written.join(", "));
        if !failed.is_empty() {
            let failed: Vec<&str> = failed.iter().map(|m| &**m).collect();
            text += &tf!(
                "; not saved: {}",
                "; nicht gespeichert: {}",
                failed.join("; ")
            );
        }
        text
    }))
}

/// The name of an export file in the note.
fn part_name(part: ExportPart) -> Msg {
    match part {
        ExportPart::Results => msg!("results", "Ergebnisse"),
        ExportPart::Groups => msg!("replicate groups", "Replikatgruppen"),
        ExportPart::GroupStats => msg!("group statistics", "Gruppenstatistik"),
        ExportPart::Settings => msg!("settings", "Einstellungen"),
        ExportPart::Ions => msg!("quant ions", "Quant-Ionen"),
    }
}

/// The table as the user's edits and the normalisation leave it: runs are removed and moved
/// first, substances are removed last.
fn shown_table(t: &Table, n: &Norm, times: Option<&[i64]>) -> Table {
    let (base, times) = edited_runs(t, &n.edits, times);
    apply(&base, &mode(n, &base, &times), n.z_score).without_rows(&n.edits.rows)
}

/// The old program's "Export pool mapping": which pool runs each run was divided by, for the runs
/// the table shows. A save attempt leaves a note.
fn pool_mapping_button(
    ui: &mut egui::Ui,
    t: &Table,
    n: &Norm,
    times: Option<&[i64]>,
    note: &mut Msg,
) {
    if n.kind != Kind::Pool
        || !ui
            .button(lang::t(
                "Export pool mapping…",
                "Pool-Zuordnung exportieren…",
            ))
            .clicked()
    {
        return;
    }
    let (base, times) = edited_runs(t, &n.edits, times);
    let Normalization::Pool(p) = mode(n, &base, &times) else {
        return;
    };
    let Some(mut path) = rfd::FileDialog::new()
        .add_filter(lang::t("Text", "Text"), &["txt"])
        .set_file_name("pool_mapping.txt")
        .save_file()
    else {
        return;
    };
    if path.extension().is_none_or(|e| e != "txt") {
        path.as_mut_os_string().push(".txt");
    }
    *note = match md_core::atomic::write(&path, pool_mapping_text(&base, &p)) {
        Ok(()) => msg!("Saved {}", "Gespeichert: {}", path.display()),
        Err(e) => msg!("Export failed: {e}", "Export fehlgeschlagen: {e}"),
    };
}

/// With `z_scored` there are no group statistics: the old program computes them on the normalised
/// values only, and a mean, hits above 0 or a missing value as 0 say nothing about z-scores.
fn view_controls(
    ui: &mut egui::Ui,
    v: &mut View,
    edits: &mut Edits,
    groups: &[String],
    z_scored: bool,
) {
    if z_scored && v.mode == Mode::Groups {
        v.mode = Mode::Values;
    }
    // Two rows: the window must not need more than the room beside the run list.
    ui.horizontal(|ui| {
        for (mode, title) in [
            (Mode::Values, lang::t("Values", "Werte")),
            (
                Mode::Times,
                lang::t("Retention times (min)", "Retentionszeiten (min)"),
            ),
            (Mode::Groups, lang::t("Group statistics", "Gruppenstatistik")),
        ] {
            let locked = mode == Mode::Groups && z_scored;
            let r = ui
                .add_enabled_ui(!locked, |ui| ui.selectable_value(&mut v.mode, mode, title))
                .inner;
            if mode == Mode::Groups {
                r.on_hover_text(lang::t(
                    "Per replicate group: mean, relative standard error (standard error / mean), hits (#) and the p-value of Student's t-test against the blank group.",
                    "Pro Replikatgruppe: Mittelwert, relativer Standardfehler (Standardfehler / Mittelwert), Treffer (#) und der p-Wert des Student-t-Tests gegen die Blindwertgruppe.",
                ))
                .on_disabled_hover_text(lang::t(
                    "Not with z-scores: a missing value cannot count as 0 there, and \"#\" (values above 0) means nothing. Turn the z-score off; the group statistics then use the normalised values, like the old program.",
                    "Nicht mit z-Scores: Dort kann ein fehlender Wert nicht als 0 zählen, und „#“ (Werte über 0) sagt nichts aus. Den z-Score ausschalten; die Gruppenstatistik nutzt dann die normalisierten Werte, wie das alte Programm.",
                ));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_enabled(
            v.mode == Mode::Values,
            egui::Checkbox::new(
                &mut v.totals,
                lang::t("Total sample intensities", "Probensummen"),
            ),
        )
        .on_hover_text(lang::t(
            "Adds a first row with the sum of each run's values (a missing value counts as 0).",
            "Fügt eine erste Zeile mit der Summe der Werte jedes Laufs hinzu (ein fehlender Wert zählt als 0).",
        ))
        .on_disabled_hover_text(lang::t(
            "Only in the Values view.",
            "Nur in der Ansicht Werte.",
        ));
        ui.add_enabled(
            v.mode == Mode::Values,
            egui::Checkbox::new(
                &mut v.ion_rows,
                lang::t("Quant ion lines", "Quant-Ion-Zeilen"),
            ),
        )
        .on_hover_text(lang::t(
            "Adds a line under each substance for every quant ion, with its raw integral per run.",
            "Fügt unter jeder Substanz eine Zeile pro Quant-Ion hinzu, mit seinem Rohintegral pro Lauf.",
        ))
        .on_disabled_hover_text(lang::t(
            "Only in the Values view.",
            "Nur in der Ansicht Werte.",
        ));
        ui.checkbox(
            &mut v.export_ions,
            lang::t("Export quant ions", "Quant-Ionen-Export"),
        )
        .on_hover_text(lang::t(
            "Also writes results.ions.csv with the raw integral of every quant ion.",
            "Schreibt zusätzlich results.ions.csv mit dem Rohintegral jedes Quant-Ions.",
        ));
        ui.checkbox(&mut v.excel_de, lang::t("Excel (German)", "Excel (deutsch)"))
            .on_hover_text(lang::t(
                "Exports with semicolons and decimal commas, for a spreadsheet with German locale. Off: commas and decimal points; open those with locale English (USA) in the import dialog.",
                "Exportiert mit Semikolons und Dezimalkommas, für eine Tabellenkalkulation mit deutschem Gebietsschema. Aus: Kommas und Dezimalpunkte; diese im Importdialog mit dem Gebietsschema Englisch (USA) öffnen.",
            ));
        if v.excel_de && groups.iter().any(|g| md_core::csv::is_zero_name(g)) {
            // No CSV encoding keeps `01` text on a plain open; only the import option does.
            ui.weak(lang::t(
                "A group like 01 opens as the number 1 unless you tick \"Quoted field as text\" in the import dialog.",
                "Eine Gruppe wie 01 öffnet sich als Zahl 1, außer im Importdialog ist \"Feld in Anführungszeichen als Text\" angehakt.",
            ));
        }
        if v.mode == Mode::Groups {
            let blank = ui.label(lang::t("Blank group", "Blindwertgruppe"));
            ui.add(crate::style::line_edit(&mut v.blanks).desired_width(80.0))
                .labelled_by(blank.id)
                .on_hover_text(lang::t(
                    "Replicate group of the blank runs; every other group gets a p-value against it.",
                    "Replikatgruppe der Blindwertläufe; jede andere Gruppe bekommt einen p-Wert dagegen.",
                ));
            if !groups.contains(&v.blanks) {
                ui.weak(lang::t(
                    "no such group, so no p-values",
                    "keine solche Gruppe, daher keine p-Werte",
                ));
            }
        }
        if !edits.is_empty()
            && ui
                .button(lang::t("Restore removed", "Entferntes wiederherstellen"))
                .on_hover_text(lang::t(
                    "Brings back the removed runs and substances and the original order of the runs.",
                    "Holt die entfernten Läufe und Substanzen und die ursprüngliche Reihenfolge der Läufe zurück.",
                ))
                .clicked()
        {
            edits.restore();
        }
    });
}

/// Buttons in the header of run `j` of `n`: move left, move right, remove.
fn run_buttons(ui: &mut egui::Ui, j: usize, n: usize) -> Option<Act> {
    let mut act = None;
    ui.horizontal(|ui| {
        if j > 0
            && ui
                .small_button("‹")
                .on_hover_text(lang::t("Move run left", "Lauf nach links"))
                .clicked()
        {
            act = Some(Act::MoveRun(j, j - 1));
        }
        if j + 1 < n
            && ui
                .small_button("›")
                .on_hover_text(lang::t("Move run right", "Lauf nach rechts"))
                .clicked()
        {
            act = Some(Act::MoveRun(j, j + 1));
        }
        if ui
            .small_button("×")
            .on_hover_text(lang::t(
                "Remove this run from the results (Restore removed brings it back)",
                "Diesen Lauf aus den Ergebnissen entfernen (Entferntes wiederherstellen holt ihn zurück)",
            ))
            .clicked()
        {
            act = Some(Act::DropRun(j));
        }
    });
    act
}

/// Where the cells of the shown table come from, for the details behind a cell.
struct Detail<'a> {
    scan: &'a Scan,
    settings: &'a TableSettings,
}

impl Detail<'_> {
    /// The hit of `compound` in the run behind column `col` of `t`.
    fn found(&self, t: &Table, col: usize, compound: usize) -> Option<&Found> {
        let run = *t.sources.get(col)?;
        let hit = *self.scan.index.get(run)?.get(&compound)?;
        self.scan.study.runs.get(run)?.found.get(hit)
    }

    /// The library hits of the component behind a cell: the assigned one first (red), then the
    /// alternatives, like the old tooltip.
    fn hits_ui(&self, ui: &mut egui::Ui, t: &Table, col: usize, compound: usize) {
        let Some(f) = self.found(t, col, compound) else {
            ui.label(lang::t(
                "Not found in this run.",
                "In diesem Lauf nicht gefunden.",
            ));
            return;
        };
        let lib = &self.scan.lib.compounds;
        for (k, (name, score)) in hit_list(f, lib, &self.scan.study.extra)
            .into_iter()
            .enumerate()
        {
            let text = format!("{name} ({score:.3})");
            match k {
                0 => ui.colored_label(ui.visuals().error_fg_color, text),
                _ => ui.label(text),
            };
        }
    }

    /// The raw integral of quant ion `k` of substance `row` in column `col`, where the cell counts
    /// as quantified (whatever the normalisation made of its value).
    fn ion(&self, t: &Table, row: usize, col: usize, k: usize) -> Option<f64> {
        let r = &t.rows[row];
        let f = self.found(t, col, r.compound)?;
        cell_ions(f, &r.ions, self.settings)[k]
    }
}

/// What the table body needs to draw a line.
struct Body<'a> {
    t: &'a Table,
    v: &'a View,
    d: &'a Detail<'a>,
    bv: &'a BatchView,
    totals: &'a [f64],
    /// What the header fills of each value column.
    heads: Vec<egui::Rect>,
    /// The right edge of what is on screen.
    right: f32,
    /// The width of a digit and of the widest other character of a value.
    glyphs: [f32; 2],
    /// Every cell is drawn, because a screen reader gets them all.
    all: bool,
}

impl Body<'_> {
    /// Draws one line; returns what the user clicked in it.
    fn draw(&self, row: &mut egui_extras::TableRow, line: Line) -> Option<Act> {
        match line {
            Line::Total => self.total(row),
            Line::Substance(i) => return self.substance(row, i),
            Line::Ion(i, k) => self.ion(row, i, k),
        }
        None
    }

    fn substance(&self, row: &mut egui_extras::TableRow, i: usize) -> Option<Act> {
        let (t, r) = (self.t, &self.t.rows[i]);
        let mut act = None;
        row.col(|ui| {
            if ui
                .small_button("×")
                .on_hover_text(lang::t(
                    "Remove this substance from the results (Restore removed brings it back)",
                    "Diese Substanz aus den Ergebnissen entfernen (Entferntes wiederherstellen holt sie zurück)",
                ))
                .clicked()
            {
                act = Some(Act::DropRow(r.compound));
            }
        });
        let ions: Vec<String> = r.ions.iter().map(u32::to_string).collect();
        let lead = [r.name.clone(), view::minutes(r.rt_s), ions.join(" ")];
        for text in lead {
            row.col(|ui| {
                ui.label(text);
            });
        }
        self.values(row, &self.bv.cells(t, i), |ui, col, text| {
            let label = ui.label(text);
            if self.v.mode == Mode::Values {
                label.on_hover_ui(|ui| self.d.hits_ui(ui, t, col, r.compound));
            }
        });
        act
    }

    /// The cells after "Quant ions". One out of sight stays empty, which is most of a frame when a
    /// study has hundreds of runs; a text that could widen its column is always drawn, so the
    /// columns are as wide as with every cell drawn.
    fn values(
        &self,
        row: &mut egui_extras::TableRow,
        texts: &[String],
        draw: impl Fn(&mut egui::Ui, usize, &str),
    ) {
        let [digit, other] = self.glyphs;
        let glyph = |c: char| if c.is_ascii_digit() { digit } else { other };
        let always = |(col, text): (usize, &String)| {
            let least = self.heads[col].width().max(VALUE_WIDTH);
            // One point for rounding.
            self.all || text.chars().map(glyph).sum::<f32>() + 1.0 > least
        };
        let last = texts.iter().enumerate().rposition(always);
        for (col, text) in texts.iter().enumerate() {
            let (cell, _) = row.col(|ui| {
                if always((col, text)) || ui.is_rect_visible(ui.max_rect()) {
                    draw(ui, col, text);
                }
            });
            // The header holds the room for the rest, unless something made this row wider.
            let left = cell.left();
            if left > self.right && left == self.heads[col].left() && last.is_none_or(|l| l <= col)
            {
                break;
            }
        }
    }

    fn ion(&self, row: &mut egui_extras::TableRow, i: usize, k: usize) {
        let mass = self.t.rows[i].ions[k];
        row.col(|_| {});
        row.col(|ui| {
            ui.weak(tf!("    ion {mass}", "    Ion {mass}"));
        });
        row.col(|_| {});
        row.col(|_| {});
        let texts: Vec<String> = (0..self.t.runs.len())
            .map(|col| self.d.ion(self.t, i, col, k))
            .map(|v| v.map_or("–".into(), |v| format!("{v:.0}")))
            .collect();
        self.values(row, &texts, |ui, _, text| {
            ui.weak(text);
        });
    }

    fn total(&self, row: &mut egui_extras::TableRow) {
        row.col(|_| {});
        row.col(|ui| {
            ui.strong(lang::t(
                "Total sample intensity",
                "Gesamtintensität der Probe",
            ));
        });
        row.col(|_| {});
        row.col(|_| {});
        let texts: Vec<String> = self.totals.iter().map(|t| format!("{t:.0}")).collect();
        self.values(row, &texts, |ui, _, text| {
            ui.strong(text);
        });
    }
}

/// The least width of a value column.
const VALUE_WIDTH: f32 = 70.0;

/// Rows are virtualised, so only the visible ones are laid out each frame; of their value cells only
/// those on screen ([`Body::values`]). The header has every column: its buttons take the focus in turn.
/// Returns what the user clicked to change the table.
/// shortcut: the total row scrolls with the rows instead of sticking.
#[allow(clippy::too_many_arguments)]
fn table_view(
    ui: &mut egui::Ui,
    t: &Table,
    norm: &Norm,
    v: &View,
    sort: &mut Sort,
    totals: Option<&[f64]>,
    bv: &BatchView,
    d: &Detail,
) -> Option<Act> {
    let what = match (v.mode, norm.kind, norm.z_score) {
        (Mode::Times, ..) => lang::t(
            "retention times of the hits in minutes",
            "Retentionszeiten der Treffer in Minuten",
        ),
        (Mode::Groups, ..) => lang::t(
            "per replicate group; a missing value counts as 0",
            "pro Replikatgruppe; ein fehlender Wert zählt als 0",
        ),
        (_, Kind::None, false) => lang::t(
            "summed quant ion integrals",
            "summierte Integrale der Quant-Ionen",
        ),
        (_, _, false) => lang::t(
            "normalised quant ion integrals",
            "normalisierte Integrale der Quant-Ionen",
        ),
        (_, Kind::None, true) => lang::t(
            "z-scores of the summed integrals",
            "z-Scores der summierten Integrale",
        ),
        (_, _, true) => lang::t(
            "z-scores of the normalised integrals",
            "z-Scores der normalisierten Integrale",
        ),
    };
    let (rows, runs) = (t.rows.len(), t.runs.len());
    ui.label(tf!(
        "{rows} substances × {runs} runs; values are {what}",
        "{rows} Substanzen × {runs} Läufe; Werte sind {what}"
    ));
    let (heads, lines) = (&bv.heads, &bv.lines);
    let totals = totals.filter(|_| v.mode == Mode::Values);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let glyphs = ["0123456789", "-–.eNainf"].map(|set| {
        let width = |c| ui.fonts_mut(|f| f.glyph_width(&font, c));
        set.chars().map(width).fold(0.0, f32::max)
    });
    let accesskit = ui.ctx().has_accesskit_node(egui::accesskit_root_id());
    let mut act = None;
    // Both bars belong to this area, so they sit at the window edges. The table's own vertical bar
    // would be at the far end of the wide table, out of sight; the header then scrolls with the rows.
    egui::ScrollArea::both()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Rows have a fixed height, so cells must not wrap.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let right = ui.clip_rect().right();
            let mut filled = Vec::with_capacity(heads.len());
            TableBuilder::new(ui)
                .id_salt("batch table")
                .vscroll(false)
                .striped(true)
                .cell_margin(crate::style::TABLE_CELL_MARGIN)
                .edge_margin(false)
                .column(Column::exact(28.0))
                .column(Column::auto().at_least(160.0))
                .columns(Column::auto(), 2)
                .columns(Column::auto().at_least(VALUE_WIDTH), heads.len())
                .header(54.0, |mut h| {
                    h.col(|_| {});
                    for (by, title) in [
                        (SortBy::Name, lang::t("Substance", "Substanz")),
                        (SortBy::Rt, "RT (min)"),
                    ] {
                        h.col(|ui| layout::sort_header(ui, sort, by, title));
                    }
                    h.col(|ui| {
                        ui.strong(lang::t("Quant ions", "Quant-Ionen"));
                    });
                    for (j, head) in heads.iter().enumerate() {
                        let (cell, _) = h.col(|ui| {
                            ui.vertical(|ui| {
                                let title = title_text(&head.title);
                                layout::sort_header(ui, sort, bv.sort_by(t, j), title);
                                ui.label(match head.title {
                                    Title::Anova => lang::t("all groups", "alle Gruppen"),
                                    _ => &head.group,
                                });
                                if v.mode != Mode::Groups {
                                    act = run_buttons(ui, j, heads.len()).or(act);
                                }
                            });
                        });
                        filled.push(cell);
                    }
                })
                .body(|rows| {
                    let body = Body {
                        t,
                        v,
                        d,
                        bv,
                        totals: totals.unwrap_or_default(),
                        heads: filled,
                        right,
                        glyphs,
                        all: accesskit,
                    };
                    rows.rows(18.0, lines.len(), |mut row| {
                        let line = lines[row.index()];
                        act = body.draw(&mut row, line).or(act);
                    });
                });
        });
    act
}

/// A column title in the language of the UI.
fn title_text(t: &Title) -> &str {
    match t {
        Title::Run(r) => r,
        Title::Stat(Stat::Mean) => lang::t("Mean", "Mittelwert"),
        Title::Stat(Stat::RelStdErr) => lang::t("Rel. Std. Err.", "Rel. Std.-Fehler"),
        Title::Stat(Stat::Hits) => "#",
        Title::Stat(Stat::PBlank) => lang::t("P (blank)", "P (Blindwert)"),
        Title::Anova => "P (ANOVA)",
    }
}

fn norm_controls(ui: &mut egui::Ui, n: &mut Norm, t: &Table) {
    ui.horizontal(|ui| {
        ui.label(lang::t("Normalise by", "Normieren nach"));
        for (kind, title) in [
            (Kind::None, lang::t("nothing", "nichts")),
            (
                Kind::InternalStandard,
                lang::t("internal standard", "internem Standard"),
            ),
            (Kind::TotalSignal, lang::t("total signal", "Gesamtsignal")),
            (Kind::Pool, lang::t("pool", "Pool")),
        ] {
            ui.selectable_value(&mut n.kind, kind, title);
        }
        ui.checkbox(&mut n.z_score, lang::t("z-score", "z-Score"));
    });
    match n.kind {
        Kind::InternalStandard => {
            ui.horizontal(|ui| {
                let label = ui.label(lang::t("Internal standard", "Interner Standard"));
                let name = |c: Option<usize>| {
                    t.rows
                        .iter()
                        .find(|r| Some(r.compound) == c)
                        .map_or(lang::t("choose…", "wählen…"), |r| r.name.as_str())
                };
                egui::ComboBox::from_id_salt("norm standard")
                    .selected_text(name(n.standard))
                    .show_ui(ui, |ui| {
                        for r in &t.rows {
                            ui.selectable_value(&mut n.standard, Some(r.compound), &r.name);
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
        }
        Kind::Pool => {
            ui.horizontal(|ui| {
                let group = ui.label(lang::t(
                    "Pool runs are the replicate group",
                    "Pool-Läufe sind die Replikatgruppe",
                ));
                ui.add(crate::style::line_edit(&mut n.pool_group).desired_width(80.0))
                    .labelled_by(group.id);
                let nearest = ui.add(egui::DragValue::new(&mut n.pool_nearest).range(1..=99));
                let label = ui.label(lang::t("nearest pool runs", "nächste Pool-Läufe"));
                nearest.labelled_by(label.id);
                ui.checkbox(&mut n.pool_median, lang::t("median", "Median"));
            })
            .response
            .on_hover_text(lang::t(
                "Each run is divided by the mean or median of the nearest pool runs in time (file date). Pool runs keep their raw values.",
                "Jeder Lauf wird durch Mittelwert oder Median der zeitlich nächsten Pool-Läufe (Dateidatum) geteilt. Pool-Läufe behalten ihre Rohwerte.",
            ));
        }
        Kind::None | Kind::TotalSignal => {}
    }
}

fn mode(n: &Norm, t: &Table, times: &[i64]) -> Normalization {
    match n.kind {
        Kind::None => Normalization::None,
        Kind::TotalSignal => Normalization::TotalSignal,
        Kind::InternalStandard => Normalization::InternalStandard(
            t.rows
                .iter()
                .position(|r| Some(r.compound) == n.standard)
                .unwrap_or(usize::MAX),
        ),
        Kind::Pool => Normalization::Pool(Pool {
            group: n.pool_group.clone(),
            times: times.to_vec(),
            nearest: n.pool_nearest,
            median: n.pool_median,
        }),
    }
}

/// The old program orders runs by acquisition date; the file date stands in for it.
fn run_times(t: &Table, runs: &[RunResult]) -> (Vec<i64>, usize) {
    let mut missing = 0;
    let times = t
        .sources
        .iter()
        .map(|i| {
            runs.get(*i)
                .and_then(|r| std::fs::metadata(&r.path).ok()?.modified().ok())
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or_else(
                    || {
                        missing += 1;
                        0
                    },
                    |d| d.as_secs() as i64,
                )
        })
        .collect();
    (times, missing)
}

/// Reads the run dates once and warns when the pool settings cannot work.
fn pool_notes(
    ui: &mut egui::Ui,
    n: &Norm,
    t: &Table,
    runs: &[RunResult],
    times: &mut Option<(Vec<i64>, usize)>,
) {
    if n.kind != Kind::Pool {
        return;
    }
    let (_, missing) = times.get_or_insert_with(|| run_times(t, runs));
    if *missing > 0 {
        ui.label(tf!(
            "No file date for {missing} runs; they count as time 0.",
            "Kein Dateidatum für {missing} Läufe; sie zählen als Zeitpunkt 0."
        ));
    }
    if !t.groups.contains(&n.pool_group) {
        ui.label(lang::t(
            "No run is in the pool group: every normalised value is empty.",
            "Kein Lauf ist in der Pool-Gruppe: Jeder normalisierte Wert ist leer.",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quant_settings_follow_the_applied_ones_but_keep_local_edits() {
        let mut b = Batch::default();
        let mut applied = GcmsSettings {
            quant_ion_number: 5,
            ..Default::default()
        };
        b.use_settings(&applied, false);
        assert_eq!(b.quant.ion_number, 5);
        // An edit in the window survives settings that leave QUANT_* alone ...
        b.quant.ion_number = 2;
        applied.ls_ri_diff += 1.0;
        b.use_settings(&applied, false);
        assert_eq!(b.quant.ion_number, 2);
        // ... and the next change of QUANT_* replaces it.
        applied.quant_ion_number = 4;
        b.use_settings(&applied, false);
        assert_eq!(b.quant.ion_number, 4);
    }

    #[test]
    fn a_quant_change_after_a_rescan_keeps_the_table_and_asks_for_a_scan() {
        let (mut scan, _) = one_hit_scan();
        scan.rescan = true;
        let mut b = Batch {
            scan: Some(scan),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let draw = |b: &mut Batch| {
            let mut out = ctx.run_ui(Default::default(), |ui| b.results(ui));
            out.textures_delta.clear();
            format!("{:?}", out.shapes)
        };
        let hint = |text: &str| {
            text.contains("Quant ions changed") || text.contains("Quant-Ionen geändert")
        };
        assert!(!hint(&draw(&mut b)));
        let built = b.table.clone();
        b.quant.ion_number += 1;
        assert!(hint(&draw(&mut b)));
        assert!(b.table == built, "the table of a rescanned scan stays");
    }

    #[test]
    fn a_quant_change_without_a_rescan_rebuilds_the_table_and_keeps_the_scan_quant() {
        let (scan, _) = one_hit_scan();
        let scanned = scan.study.quant.clone();
        let mut b = Batch {
            scan: Some(scan),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let draw = |b: &mut Batch| {
            let mut out = ctx.run_ui(Default::default(), |ui| b.results(ui));
            out.textures_delta.clear();
            format!("{:?}", out.shapes)
        };
        draw(&mut b);
        b.quant.ion_number += 1;
        let shapes = draw(&mut b);
        let key = &b.table.as_ref().unwrap().0;
        assert_eq!(
            key.1.as_ref(),
            Some(&b.quant),
            "the table uses the override"
        );
        assert_eq!(b.scan.as_ref().unwrap().study.quant, scanned);
        let scan = b.scan.as_ref().unwrap();
        let rebuilt = md_core::batch::table(
            &scan.study,
            &scan.lib.compounds,
            &b.settings,
            Some(&b.quant),
        );
        assert_eq!(
            b.table.as_ref().unwrap().1.as_ref().unwrap(),
            rebuilt.as_ref().unwrap()
        );
        assert!(!shapes.contains("Quant ions changed") && !shapes.contains("Quant-Ionen geändert"));
    }

    #[test]
    fn group_statistics_are_readable_after_normalising_and_locked_for_z_scores() {
        let t = Table {
            runs: vec!["a".into(), "b".into(), "c".into()],
            groups: vec!["A".into(); 3],
            rows: vec![md_core::batch::Row {
                compound: 0,
                name: "s0".into(),
                rt_s: 60.0,
                ions: vec![73],
                values: vec![Some(1.0), Some(2.0), Some(10.0)],
                rts_s: vec![Some(60.0); 3],
            }],
            ..Default::default()
        };
        assert_eq!(
            view::group_cells(&t, 0, &["A"], None)[..3],
            ["4.33333", "0.657", "3"]
        );
        // One group: nothing to compare, p = 1 like the old code.
        assert_eq!(view::group_cells(&t, 0, &["A"], None)[3], "1.0000");
        // By total signal every value is 1: the old code rounded the mean to "1" and fractions to 0.
        let mut n = Norm {
            kind: Kind::TotalSignal,
            ..Default::default()
        };
        let shown = shown_table(&t, &n, None);
        assert_eq!(view::group_cells(&shown, 0, &["A"], None)[0], "1");
        let shown = Table {
            rows: vec![md_core::batch::Row {
                values: vec![Some(0.0123), Some(0.0124), Some(0.0128)],
                ..t.rows[0].clone()
            }],
            ..t.clone()
        };
        assert_eq!(view::group_cells(&shown, 0, &["A"], None)[0], "0.0125");

        // z-scores of 1, 2, 10: only one is above 0, so "#" would say 1 of 3 hits.
        n = Norm {
            z_score: true,
            ..Default::default()
        };
        let z: Vec<String> = (shown_table(&t, &n, None).rows[0].values.iter())
            .map(|v| format!("{:.2}", v.unwrap()))
            .collect();
        assert_eq!(z, ["-0.68", "-0.47", "1.15"]);
        let mut v = View {
            mode: Mode::Groups,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            view_controls(ui, &mut v, &mut Edits::default(), &["A".to_string()], true);
        });
        out.textures_delta.clear();
        assert!(v.mode == Mode::Values);
    }

    #[test]
    fn the_shown_table_has_no_removed_runs_or_substances() {
        let row = |compound, values: [f64; 3]| md_core::batch::Row {
            compound,
            name: format!("s{compound}"),
            rt_s: 60.0,
            ions: vec![73],
            values: values.map(Some).to_vec(),
            rts_s: vec![Some(60.0); 3],
        };
        let t = Table {
            runs: vec!["a".into(), "b".into(), "c".into()],
            groups: vec![String::new(); 3],
            rows: vec![row(0, [1.0, 2.0, 3.0]), row(1, [4.0, 5.0, 6.0])],
            ..Default::default()
        };
        let mut n = Norm::default();
        n.edits.apply(Act::DropRun(0), 3);
        n.edits.apply(Act::DropRow(0), 3);
        let shown = shown_table(&t, &n, None);
        assert_eq!(shown.runs, ["b", "c"]);
        assert_eq!(shown.rows.len(), 1);
        assert_eq!(shown.rows[0].values, [Some(5.0), Some(6.0)]);
        // Normalised by total signal: the removed run no longer counts, the removed row still does.
        n.kind = Kind::TotalSignal;
        let shown = shown_table(&t, &n, None);
        assert_eq!(shown.rows[0].values, [Some(5.0 / 7.0), Some(6.0 / 9.0)]);
        // "Restore removed" brings back the runs, the substances and the original order.
        n.kind = Kind::None;
        n.edits.apply(Act::MoveRun(0, 1), 3);
        n.edits.restore();
        let shown = shown_table(&t, &n, None);
        assert_eq!(shown.runs, t.runs);
        assert_eq!(shown.rows, t.rows);
    }

    #[test]
    fn exports_use_the_runs_of_the_shown_table_in_its_order() {
        let run = |n: &str| RunResult {
            path: format!("dir/{n}.cdf").into(),
            ..Default::default()
        };
        let runs = [run("a"), run("b"), run("c")];
        let shown = shown_runs(&runs, &[2, 0]);
        let names: Vec<_> = shown
            .iter()
            .map(|r| r.path.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["c.cdf", "a.cdf"]);
    }

    #[test]
    fn runs_with_the_same_name_in_two_folders_are_told_apart() {
        let root = std::env::temp_dir().join(format!("md-same-name-{}", std::process::id()));
        let at = |dir: &str, secs: u64| {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            let path = root.join(dir).join("a.cdf");
            let file = std::fs::File::create(&path).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
                .unwrap();
            RunResult {
                path,
                ..Default::default()
            }
        };
        let runs = [at("d1", 100), at("d2", 200)];
        let study = StudyResult {
            runs: runs.to_vec(),
            ..Default::default()
        };
        let t = md_core::batch::table(&study, &[], &Default::default(), None).unwrap();
        assert_eq!(run_times(&t, &runs), (vec![100, 200], 0));
        let t = t.select_runs(&[1, 0]);
        let shown: Vec<_> = shown_runs(&runs, &t.sources)
            .into_iter()
            .map(|r| r.path)
            .collect();
        assert_eq!(shown, [runs[1].path.clone(), runs[0].path.clone()]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn start_waits_for_the_library_to_match_search_settings_and_rt_only() {
        let search = GcmsSettings::default().analysis().search;
        let lib = |rt_only: bool| Library {
            path: PathBuf::new(),
            name: String::new(),
            prepared: if rt_only {
                md_core::search::PreparedLibrary::new_rt_only(&[], &search)
            } else {
                md_core::search::PreparedLibrary::new(&[], &search)
            },
            compounds: Vec::new(),
            settings: search.clone(),
        };
        let mut b = Batch::default();
        assert!(b.library_ready(&lib(false)));
        assert!(!b.library_ready(&lib(true)));
        b.use_settings(&GcmsSettings::default(), true);
        assert!(b.library_ready(&lib(true)));
        assert!(!b.library_ready(&lib(false)));
    }

    /// One run with one hit of two quant ions and an alternative library entry.
    fn one_hit_scan() -> (Scan, Table) {
        use md_core::batch::{IonPeak, Row};
        let search = GcmsSettings::default().analysis().search;
        let compound = |n: &str| LibraryCompound::new(n);
        let ion = |mass, integral| IonPeak {
            mass,
            integral,
            quality: 0.5,
            signal_to_noise: 10.0,
        };
        let run = RunResult {
            path: "dir/a.cdf".into(),
            found: vec![Found {
                compound: 0,
                score: 0.9,
                rt_s: 60.0,
                ions: vec![ion(73, 500.0), ion(147, 100.0)],
                rescanned: false,
                rescued: Vec::new(),
                alternatives: vec![(1, 0.8)],
            }],
            ..Default::default()
        };
        let lib = Library {
            path: PathBuf::new(),
            name: String::new(),
            prepared: md_core::search::PreparedLibrary::new(&[], &search),
            compounds: vec![compound("Glucose"), compound("Fructose")],
            settings: search,
        };
        let scan = Scan {
            lib: Arc::new(lib),
            index: hit_index(std::slice::from_ref(&run)),
            study: StudyResult {
                runs: vec![run],
                ..Default::default()
            },
            rescan: false,
            took: Duration::ZERO,
        };
        let table = Table {
            runs: vec!["a.cdf".into()],
            sources: vec![0],
            groups: vec![String::new()],
            rows: vec![Row {
                compound: 0,
                name: "Glucose".into(),
                rt_s: 60.0,
                ions: vec![73, 147],
                values: vec![Some(600.0)],
                rts_s: vec![Some(60.0)],
            }],
        };
        (scan, table)
    }

    #[test]
    fn a_cell_shows_its_ion_integrals_and_the_other_hits_of_its_component() {
        let (scan, t) = one_hit_scan();
        let settings = TableSettings::default();
        let d = Detail {
            scan: &scan,
            settings: &settings,
        };
        assert_eq!(d.ion(&t, 0, 0, 0), Some(500.0));
        assert_eq!(d.ion(&t, 0, 0, 1), Some(100.0));
        let f = d.found(&t, 0, 0).unwrap();
        let hits = hit_list(f, &scan.lib.compounds, &scan.study.extra);
        assert_eq!(hits, [("Glucose".into(), 0.9), ("Fructose".into(), 0.8)]);
        // The ion lines follow their substance; without the checkbox there are none.
        let mut v = View::default();
        assert_eq!(view::body_lines(&t, v.mode, v.ion_rows, false).len(), 1);
        v.ion_rows = true;
        assert_eq!(
            view::body_lines(&t, v.mode, v.ion_rows, true).len(),
            1 + 1 + 2
        );
        v.mode = Mode::Times;
        assert_eq!(view::body_lines(&t, v.mode, v.ion_rows, false).len(), 1);
    }

    /// What `table_view` made of a frame.
    struct Frame {
        /// The corners and colours of every triangle on screen; where a glyph lies in the font
        /// texture depends on the order of its first use.
        drawn: Vec<Vec<(egui::Pos2, egui::Color32)>>,
        /// How many widgets it laid out.
        widgets: usize,
        tooltip: bool,
    }

    /// The frames of a session that scrolls down, right and back and rests on a cell; with
    /// AccessKit every cell is laid out.
    fn scrolled_frames(accesskit: bool, v: &View) -> Vec<Frame> {
        let (mut scan, _) = one_hit_scan();
        // Values of many lengths, so the column widths change while scrolling.
        let size = |r: usize, k: usize| match k % 40 {
            0..20 => 4,
            20..31 => 5 + r % 8,
            _ => 14,
        };
        let found = |r: usize, k: usize| Found {
            compound: k,
            rt_s: 60.0 * k as f64,
            ions: vec![md_core::batch::IonPeak {
                mass: 73,
                integral: 10_f64.powi(size(r, k) as i32) + (r * k) as f64,
                quality: 0.5,
                signal_to_noise: 10.0,
            }],
            ..scan.study.runs[0].found[0].clone()
        };
        let runs: Vec<RunResult> = (0..60)
            .map(|r| RunResult {
                path: format!("{r}.cdf").into(),
                found: (0..120)
                    .filter(|k| (r + k) % 5 > 0)
                    .map(|k| found(r, k))
                    .collect(),
                ..Default::default()
            })
            .collect();
        let extra = (0..120).map(|k| LibraryCompound::new(&format!("s{k}")));
        scan.index = hit_index(&runs);
        scan.study.runs = runs;
        scan.study.extra = extra.collect();
        // Ten groups by the first digit, for enough columns in the group statistics.
        let settings = TableSettings {
            replicates: r"\d".into(),
            ..Default::default()
        };
        let lib = &scan.lib.compounds;
        let t = table(&scan.study, lib, &settings, None).unwrap();
        let bv = BatchView::new(&t, v.mode, v.ion_rows, v.totals, "");
        let totals = t.total_intensities();
        let d = Detail {
            scan: &scan,
            settings: &settings,
        };

        let ctx = egui::Context::default();
        crate::style::apply(&ctx);
        if accesskit {
            ctx.enable_accesskit();
        }
        let wheel = |x: f32, y: f32| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(x, y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        (0..60)
            .map(|frame| {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 500.0),
                    )),
                    time: Some(f64::from(frame) / 8.0),
                    ..Default::default()
                };
                input.events.extend(match frame {
                    2 => Some(egui::Event::PointerMoved(egui::pos2(600.0, 300.0))),
                    4 | 30 => Some(wheel(0.0, -500.0)),
                    14 => Some(wheel(-1500.0, 0.0)),
                    22 => Some(wheel(-20000.0, 0.0)),
                    40 => Some(wheel(900.0, 300.0)),
                    _ => None,
                });
                let mut out = ctx.run_ui(input, |ui| {
                    let totals = v.totals.then_some(totals.as_slice());
                    table_view(ui, &t, &Norm::default(), v, &mut None, totals, &bv, &d);
                });
                out.textures_delta.clear();
                let mut drawn = Vec::new();
                for p in ctx.tessellate(out.shapes, 1.0) {
                    let egui::epaint::Primitive::Mesh(mesh) = p.primitive else {
                        panic!("only meshes")
                    };
                    let corner = |i: &u32| mesh.vertices[*i as usize];
                    for t in mesh.indices.chunks(3) {
                        let t: Vec<_> = t.iter().map(corner).map(|v| (v.pos, v.color)).collect();
                        let area = egui::Rect::from_points(&[t[0].0, t[1].0, t[2].0]);
                        if area.intersects(p.clip_rect) {
                            drawn.push(t);
                        }
                    }
                }
                ctx.viewport(|v| Frame {
                    drawn,
                    widgets: v.prev_pass.widgets.layers().map(|(_, w)| w.len()).sum(),
                    tooltip: (v.prev_pass.widgets.layer_ids())
                        .any(|l| l.order == egui::Order::Tooltip),
                })
            })
            .collect()
    }

    /// Each run has its group field in reach, also those out of view for a screen reader and those with a
    /// name longer than the window is wide.
    #[test]
    fn every_run_has_its_group_field() {
        use egui_kittest::kittest::{Queryable, by};
        let long = |i: usize| "long name ".repeat(i % 3 * 20);
        let paths: Vec<PathBuf> = (0..40)
            .map(|i| format!("run_{i:02}_{}.cdf", long(i)).into())
            .collect();
        for zoom in [1.0, 1.5] {
            let mut manual = SampleGroups::default();
            let mut h = egui_kittest::Harness::builder()
                .with_pixels_per_point(zoom)
                .with_size(egui::vec2(600.0, 500.0) / zoom)
                .with_context_setup(crate::style::apply)
                .build_ui(|ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("settings").show(ui, |ui| {
                            manual_groups_row(
                                ui,
                                &mut manual,
                                &SampleGroups::default(),
                                false,
                                &paths,
                            );
                        });
                    });
                });
            h.get_by_label("0 of 40 runs set").click();
            h.run();
            for path in &paths {
                let name = path.to_str().unwrap();
                let field = by().role(egui::accesskit::Role::TextInput).label(name);
                let right = h.get(field).rect().right();
                assert!(right < 600.0 / zoom, "{name}: {right}");
            }
        }
    }

    #[test]
    fn cells_out_of_sight_change_nothing_on_screen() {
        let mut views = [(); 3].map(|_| View::default());
        (views[1].ion_rows, views[1].totals) = (true, true);
        views[2].mode = Mode::Groups;
        for v in &views {
            let (all, seen) = (scrolled_frames(true, v), scrolled_frames(false, v));
            for (i, (a, b)) in all.iter().zip(&seen).enumerate() {
                assert!(a.drawn == b.drawn, "frame {i} differs in {:?}", v.mode);
                assert!(b.widgets < a.widgets, "frame {i}: {}", b.widgets);
                assert_eq!(a.tooltip, b.tooltip, "frame {i}");
            }
            // The session does scroll, and the cell shows its hits.
            let steps = [3, 13, 29, 39, 59].map(|i| &all[i].drawn);
            assert!(steps.windows(2).all(|w| w[0] != w[1]));
            assert_eq!(all[59].tooltip, v.mode == Mode::Values);
        }
    }

    #[test]
    fn the_settings_file_names_the_quant_ions_of_the_table() {
        let (scan, t) = one_hit_scan();
        let dir = std::env::temp_dir().join(format!("md-app-quant-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let quant = QuantSettings {
            ion_number: 9,
            ..scan.study.quant.clone()
        };
        let settings = TableSettings::default();
        let ex = Export {
            scan: &scan,
            settings: &settings,
            quant: &quant,
            extra: Vec::new(),
            ions: false,
            excel_de: false,
            blank: "BLANK",
            group_stats: false,
        };
        save_results(&dir.join("results.csv"), &t, &ex).unwrap();
        let text = std::fs::read_to_string(dir.join("results.settings.csv")).unwrap();
        assert!(text.contains("QUANT_ION_NUMBER,9"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_export_writes_the_settings_and_on_request_the_ion_integrals() {
        let (scan, t) = one_hit_scan();
        let dir = std::env::temp_dir().join(format!("md-app-export-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok(); // leftovers of an aborted run
        std::fs::create_dir_all(&dir).unwrap();
        let csv = dir.join("results.csv");
        let settings = TableSettings::default();
        let quant = scan.study.quant.clone();
        let mut ex = Export {
            scan: &scan,
            settings: &settings,
            quant: &quant,
            extra: [vec![("NORMALISATION", "none".into())], scan_settings(&scan)].concat(),
            ions: false,
            excel_de: false,
            blank: "BLANK",
            group_stats: true,
        };
        let note = save_results(&csv, &t, &ex).unwrap();
        assert!(note.contains("results.settings.csv"), "{note}");
        assert!(!dir.join("results.ions.csv").exists());
        let text = std::fs::read_to_string(dir.join("results.settings.csv")).unwrap();
        assert!(text.contains("\nNORMALISATION,none\n"), "{text}");
        assert!(text.contains("\nRUNS_SCANNED,1\n"), "{text}");
        assert!(text.contains("\nIONS_ADDED_BY_RESCAN,0\n"), "{text}");

        ex.ions = true;
        save_results(&csv, &t, &ex).unwrap();
        let ions = std::fs::read_to_string(dir.join("results.ions.csv")).unwrap();
        assert_eq!(
            ions,
            "\u{feff}Substance,Quant_ion,a.cdf\nGlucose,73,500\nGlucose,147,100\n"
        );

        // The German spreadsheet variant converts every file of the export.
        ex.excel_de = true;
        save_results(&csv, &t, &ex).unwrap();
        let ions = std::fs::read_to_string(dir.join("results.ions.csv")).unwrap();
        assert_eq!(
            ions,
            "\u{feff}Substance;Quant_ion;a.cdf\nGlucose;73;500\nGlucose;147;100\n"
        );
        let main = std::fs::read_to_string(&csv).unwrap();
        assert!(
            main.starts_with("\u{feff}Substance;RT_s;Quant_ions;"),
            "{main}"
        );
        let text = std::fs::read_to_string(dir.join("results.settings.csv")).unwrap();
        assert!(text.contains("\nNORMALISATION;none\n"), "{text}");
        ex.excel_de = false;

        // Group statistics only for a table that has groups, and not for z-scores (the view has none).
        let grouped = Table {
            groups: vec!["ctrl".into()],
            ..t.clone()
        };
        save_results(&csv, &grouped, &ex).unwrap();
        assert!(dir.join("results.groupstats.csv").exists());
        ex.group_stats = false;
        save_results(&csv, &grouped, &ex).unwrap();
        assert!(!dir.join("results.groupstats.csv").exists());
        // Without groups there is no file either, and an old one goes.
        std::fs::write(dir.join("results.groupstats.csv"), "old").unwrap();
        ex.group_stats = true;
        save_results(&csv, &t, &ex).unwrap();
        assert!(!dir.join("results.groupstats.csv").exists());

        // An old file that cannot be removed (here a directory of that name) is reported.
        std::fs::create_dir_all(dir.join("results.groupstats.csv").join("x")).unwrap();
        ex.group_stats = false;
        let note = save_results(&csv, &grouped, &ex).unwrap();
        assert!(note.contains("not saved: group statistics"), "{note}");
        // The same for an old ions file.
        std::fs::remove_file(dir.join("results.ions.csv")).unwrap();
        std::fs::create_dir_all(dir.join("results.ions.csv").join("x")).unwrap();
        let note = save_results(&csv, &grouped, &ex).unwrap();
        assert!(note.contains("quant ions:"), "{note}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
