//! Biomarker statistics window (F14, F15): two-group table, box plots and PCA of the batch table
//! the user sees. The numbers come from `md_core::stats`.

use crate::errors;
use crate::lang::{self, Msg, msg, tf};
use crate::layout::{self, ToolWindow};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use egui_plot::{
    Bar, BarChart, BoxElem, BoxPlot, BoxSpread, Legend, Line, PlotPoints, Points, Text,
};
use md_core::batch::Table;
use md_core::normalize::POOL_GROUP;
use md_core::stats::{self, Biomarker, Pca, Samples, TwoGroups};

use crate::export::write_file;
use crate::plot_export;
use md_core::view::{self, axis_index, biomarker_cells, biomarker_rows};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Table,
    Box,
    Pca,
}

#[derive(Clone, Copy, PartialEq)]
enum PcaView {
    Scores,
    Loadings,
    Variance,
}

pub struct Statistics {
    pub open: bool,
    /// Replicate groups of the two sides, in the order the box plot shows them.
    sides: [Vec<String>; 2],
    paste: String,
    samples: Samples,
    /// The user's choice; see `zero`.
    missing_as_zero: bool,
    /// The shown table is z-scored.
    z_scored: bool,
    /// Table generation `selected` belongs to.
    seen: u64,
    /// Show only substances with p at most this.
    p_max: f64,
    /// Column of the comparison table and whether it is descending.
    sort: Option<(usize, bool)>,
    tab: Tab,
    /// Substance (table row) of the box plot.
    selected: Option<usize>,
    pca_view: PcaView,
    /// Zero-based components of the score and loading plots.
    pc: [usize; 2],
    cache: Option<Cache>,
    pca: Option<(u64, bool, Result<Pca, String>)>,
    note: Msg,
}

/// Comparison of the table generation `0` with the groups and options in `1`.
struct Cache(u64, TwoGroups, Vec<Biomarker>);

impl Default for Statistics {
    fn default() -> Self {
        Self {
            open: false,
            sides: Default::default(),
            paste: String::new(),
            samples: Samples::Independent,
            missing_as_zero: true,
            z_scored: false,
            seen: 0,
            p_max: 1.0,
            // By p.
            sort: Some((9, false)),
            tab: Tab::Table,
            selected: None,
            pca_view: PcaView::Scores,
            pc: [0, 1],
            cache: None,
            pca: None,
            note: Msg::default(),
        }
    }
}

/// Replicate groups of the table in column order, without the pool.
fn groups_of(t: &Table) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for g in &t.groups {
        if g != POOL_GROUP && !out.contains(&g.as_str()) {
            out.push(g);
        }
    }
    out
}

/// Same colour per replicate group in every plot.
fn color(i: usize) -> egui::Color32 {
    egui::ecolor::Hsva::new(i as f32 * 0.618_034, 0.7, 0.8, 1.0).into()
}

/// Check boxes that put each replicate group on side 1 or 2 (or neither).
fn group_grid(ui: &mut egui::Ui, sides: &mut [Vec<String>; 2], all: &[&str]) {
    egui::Grid::new("group picker")
        .striped(true)
        .show(ui, |ui| {
            ui.strong(lang::t("Replicate group", "Replikatgruppe"));
            ui.strong(lang::t("Group 1", "Gruppe 1"));
            ui.strong(lang::t("Group 2", "Gruppe 2"));
            ui.end_row();
            for g in all {
                ui.label(*g);
                for side in 0..2 {
                    let mut on = sides[side].iter().any(|s| s == g);
                    // The column title is not a label of the box, so name each one for screen readers.
                    let n = side + 1;
                    let name = tf!("{g} in group {n}", "{g} in Gruppe {n}");
                    let r = ui.add(egui::Checkbox::without_text(&mut on));
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &name)
                    });
                    if r.changed() {
                        sides.iter_mut().for_each(|s| s.retain(|s| s != g));
                        if on {
                            sides[side].push((*g).into());
                        }
                    }
                }
                ui.end_row();
            }
        });
}

/// Text field to paste group names and the buttons that fill a side from it.
fn paste_box(ui: &mut egui::Ui, paste: &mut String, sides: &mut [Vec<String>; 2], all: &[&str]) {
    ui.vertical(|ui| {
        let label = ui.label(lang::t(
            "Paste group names (one per line), then fill a side:",
            "Gruppennamen einfügen (einer pro Zeile), dann eine Seite füllen:",
        ));
        ui.add(egui::TextEdit::multiline(paste).desired_rows(4))
            .labelled_by(label.id);
        ui.horizontal(|ui| {
            for side in 0..2 {
                let n = side + 1;
                if ui
                    .button(tf!("Fill group {n}", "Gruppe {n} füllen"))
                    .clicked()
                {
                    fill(paste, sides, side, all);
                }
            }
        });
    });
}

/// Puts the pasted names that are replicate groups into `side` (exact match, like the old
/// program), taking them out of the other side.
fn fill(paste: &str, sides: &mut [Vec<String>; 2], side: usize, all: &[&str]) {
    let names = paste
        .split(['\n', '\r', '\t', ';', ','])
        .map(str::trim)
        .filter(|n| all.contains(n));
    for n in names {
        sides.iter_mut().for_each(|s| s.retain(|s| s != n));
        sides[side].push(n.into());
    }
}

/// The order of a side is the order of its boxes.
fn order_rows(ui: &mut egui::Ui, sides: &mut [Vec<String>; 2]) {
    for (side, groups) in sides.iter_mut().enumerate() {
        if groups.len() < 2 {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            let n = side + 1;
            ui.label(tf!("Order of group {n}:", "Reihenfolge von Gruppe {n}:"));
            let mut swap = None;
            for (i, g) in groups.iter().enumerate() {
                ui.label(g);
                if i > 0 && ui.small_button("◀").clicked() {
                    swap = Some(i);
                }
            }
            if let Some(i) = swap {
                groups.swap(i - 1, i);
            }
        });
    }
}

fn samples_picker(ui: &mut egui::Ui, samples: &mut Samples) {
    ui.horizontal(|ui| {
        ui.label(lang::t("Samples", "Proben"));
        ui.selectable_value(
            samples,
            Samples::Independent,
            lang::t("independent runs", "unabhängige Läufe"),
        )
        .on_hover_text(lang::t(
            "Welch's t-test over all runs of each side.",
            "Welch-t-Test über alle Läufe jeder Seite.",
        ));
        ui.selectable_value(
            samples,
            Samples::GroupMeans,
            lang::t("group means", "Gruppenmittelwerte"),
        )
        .on_hover_text(lang::t(
            "Welch's t-test over one mean per replicate group (old: not independent).",
            "Welch-t-Test über einen Mittelwert pro Replikatgruppe (alt: nicht unabhängig).",
        ));
        ui.selectable_value(samples, Samples::Paired, lang::t("paired", "gepaart"))
            .on_hover_text(lang::t(
                "Paired t-test: the i-th run of group 1 with the i-th run of group 2.",
                "Gepaarter t-Test: der i-te Lauf von Gruppe 1 mit dem i-ten Lauf von Gruppe 2.",
            ));
    });
}

fn filter_row(ui: &mut egui::Ui, t: &Table, p_max: &mut f64, c: &TwoGroups) {
    ui.horizontal(|ui| {
        let label = ui.label(lang::t("Show only p ≤", "Nur p ≤ zeigen"));
        ui.add(
            egui::DragValue::new(p_max)
                .range(0.0..=1.0)
                .speed(0.001)
                .max_decimals(4),
        )
        .labelled_by(label.id);
        if c.samples == Samples::Paired && !stats::pairs_match(t, c) {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                lang::t(
                    "Paired: group k of side 1 pairs with group k of side 2; the sides need the same number of groups and runs per pair.",
                    "Gepaart: Gruppe k von Seite 1 bildet ein Paar mit Gruppe k von Seite 2; beide Seiten brauchen gleich viele Gruppen und gleich viele Läufe pro Paar.",
                ),
            );
        }
    });
}

/// Count of the shown rows and the CSV button; returns the note to show after a save.
fn export_row(ui: &mut egui::Ui, t: &Table, shown: &[&Biomarker], total: usize) -> Option<Msg> {
    let mut note = None;
    ui.horizontal(|ui| {
        let n = shown.len();
        ui.label(tf!(
            "{n} of {total} substances",
            "{n} von {total} Substanzen"
        ));
        if ui
            .button(lang::t("Export CSV…", "CSV exportieren…"))
            .clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("CSV", &["csv"])
                .set_file_name("biomarkers.csv")
                .save_file()
        {
            let rows: Vec<Biomarker> = shown.iter().map(|r| (*r).clone()).collect();
            note = Some(match write_file(&p, |w| stats::write_csv(t, &rows, w)) {
                Ok(()) => msg!("Saved {}", "Gespeichert: {}", p.display()),
                Err(e) => msg!("Export failed: {e}", "Export fehlgeschlagen: {e}"),
            });
        }
    });
    note
}

/// Substance left, numbers right so the digits line up; the header uses the same layout, or its
/// titles sit over the neighbouring column.
fn cell_layout(col: usize) -> egui::Layout {
    if col == 0 {
        egui::Layout::left_to_right(egui::Align::Center)
    } else {
        egui::Layout::right_to_left(egui::Align::Center)
    }
}

/// The comparison table; returns the table row that was clicked.
fn biomarker_table(
    ui: &mut egui::Ui,
    t: &Table,
    shown: &[&Biomarker],
    selected: Option<usize>,
    sort: &mut Option<(usize, bool)>,
) -> Option<usize> {
    let titles: [&str; 10] = [
        lang::t("Substance", "Substanz"),
        "RT (min)",
        lang::t("Hits 1", "Treffer 1"),
        lang::t("Hits 2", "Treffer 2"),
        lang::t("Mean 1", "Mittelwert 1"),
        lang::t("Mean 2", "Mittelwert 2"),
        "SD 1",
        "SD 2",
        lang::t("Ratio", "Verhältnis"),
        lang::t("p-value", "p-Wert"),
    ];
    let mut clicked = None;
    // One scroll area for both directions, so both bars sit at the window's edges; a table that
    // scrolls vertically inside one that scrolls sideways has its bar at the far end of the rows.
    // The header scrolls away with the rows.
    egui::ScrollArea::both()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            TableBuilder::new(ui)
                .id_salt("biomarker table")
                .vscroll(false)
                .striped(true)
                .cell_margin(crate::style::TABLE_CELL_MARGIN)
                .edge_margin(false)
                .sense(egui::Sense::click())
                .column(Column::auto().at_least(160.0))
                .columns(Column::auto().at_least(60.0), 9)
                .header(20.0, |mut h| {
                    for (i, title) in titles.into_iter().enumerate() {
                        h.col(|ui| {
                            ui.with_layout(cell_layout(i), |ui| {
                                layout::sort_header(ui, sort, i, title);
                            });
                        });
                    }
                })
                .body(|body| {
                    body.rows(18.0, shown.len(), |mut row| {
                        let r = shown[row.index()];
                        row.set_selected(selected == Some(r.row));
                        for (i, c) in biomarker_cells(t, r).into_iter().enumerate() {
                            row.col(|ui| {
                                ui.with_layout(cell_layout(i), |ui| {
                                    ui.add(egui::Label::new(c).selectable(false));
                                });
                            });
                        }
                        if row.response().clicked() {
                            clicked = Some(r.row);
                        }
                    });
                });
        });
    clicked
}

#[cfg(test)]
impl Statistics {
    /// Compares replicate group `a` with `b`, for the screenshots.
    pub fn compare(&mut self, a: &str, b: &str) {
        self.sides = [vec![a.into()], vec![b.into()]];
    }
}

impl Statistics {
    /// `table` is the batch table as shown (normalised), with a number that changes with it.
    pub fn window(&mut self, ctx: &egui::Context, table: Option<(u64, &Table)>, z_scored: bool) {
        self.z_scored = z_scored;
        let mut open = self.open;
        egui::Window::new(lang::t("Biomarker statistics", "Biomarker-Statistik"))
            .id(egui::Id::unique("Biomarker statistics"))
            .tool_window(ctx, 4, [900.0, 620.0])
            .open(&mut open)
            .show(ctx, |ui| match table {
                Some((generation, t)) => self.contents(ui, generation, t),
                None => {
                    ui.label(lang::t(
                        "Run a batch quantification first (Analysis → Batch quantification).",
                        "Erst eine Batch-Quantifizierung ausführen (Analyse → Batch-Quantifizierung).",
                    ));
                }
            });
        self.open = open;
    }

    /// A missing value counts as 0, unless the table is z-scored: there 0 means "average", not
    /// "not found".
    fn zero(&self) -> bool {
        view::missing_as_zero(self.missing_as_zero, self.z_scored)
    }

    fn contents(&mut self, ui: &mut egui::Ui, generation: u64, t: &Table) {
        // Row numbers of an earlier table mean other substances now.
        if self.seen != generation {
            self.seen = generation;
            self.selected = None;
        }
        // Groups of an earlier table that the new one lacks.
        let all = groups_of(t);
        self.sides
            .iter_mut()
            .for_each(|s| s.retain(|g| all.contains(&g.as_str())));
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.tab,
                Tab::Table,
                lang::t("Two groups", "Zwei Gruppen"),
            );
            ui.selectable_value(&mut self.tab, Tab::Box, lang::t("Box plot", "Boxplot"));
            ui.selectable_value(&mut self.tab, Tab::Pca, "PCA");
            ui.separator();
            let hint = if self.z_scored {
                lang::t(
                    "Not available for a z-scored table: missing values are left out.",
                    "Für eine z-transformierte Tabelle nicht verfügbar: fehlende Werte bleiben weg.",
                )
            } else {
                lang::t(
                    "The old program stores 0 for a substance that was not found.",
                    "Das alte Programm speichert 0 für eine nicht gefundene Substanz.",
                )
            };
            ui.add_enabled(
                !self.z_scored,
                egui::Checkbox::new(
                    &mut self.missing_as_zero,
                    lang::t("Missing value counts as 0", "Fehlender Wert zählt als 0"),
                ),
            )
            .on_hover_text(hint)
            .on_disabled_hover_text(hint);
        });
        ui.separator();
        match self.tab {
            Tab::Pca => self.pca_tab(ui, generation, t),
            // Without a regex every run sits in one group, and the picker could never be satisfied.
            _ if all.len() < 2 => {
                ui.label(lang::t(
                    "Two groups and Box plot compare replicate groups, but this batch has fewer than two. \
                     Set \"Replicate groups (regex on file name)\" in the batch window; it applies \
                     at once, without running the batch again.",
                    "Zwei Gruppen und Boxplot vergleichen Replikatgruppen, aber dieser Batch hat weniger als zwei. \
                     Im Batch-Fenster „Replikatgruppen (Regex auf Dateinamen)“ setzen; das gilt \
                     sofort, ohne den Batch neu auszuführen.",
                ));
            }
            _ => {
                self.group_picker(ui, &all);
                let c = TwoGroups {
                    group1: self.sides[0].clone(),
                    group2: self.sides[1].clone(),
                    samples: self.samples,
                    missing_as_zero: self.zero(),
                };
                if self
                    .cache
                    .as_ref()
                    .is_none_or(|k| k.0 != generation || k.1 != c)
                {
                    let r = stats::compare(t, &c);
                    self.cache = Some(Cache(generation, c, r));
                }
                if self.tab == Tab::Table {
                    self.table_tab(ui, t);
                } else {
                    self.box_tab(ui, t);
                }
            }
        }
    }

    /// Which replicate groups are in group 1 and 2, with a field to paste group names.
    fn group_picker(&mut self, ui: &mut egui::Ui, all: &[&str]) {
        egui::CollapsingHeader::new(lang::t("Groups", "Gruppen"))
            .id_salt("Groups")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    group_grid(ui, &mut self.sides, all);
                    paste_box(ui, &mut self.paste, &mut self.sides, all);
                });
                order_rows(ui, &mut self.sides);
            });
        samples_picker(ui, &mut self.samples);
    }

    fn table_tab(&mut self, ui: &mut egui::Ui, t: &Table) {
        let Some(cache) = &self.cache else { return };
        if self.sides.iter().any(Vec::is_empty) {
            ui.label(lang::t(
                "Choose at least one replicate group on each side.",
                "Auf jeder Seite mindestens eine Replikatgruppe wählen.",
            ));
            return;
        }
        filter_row(ui, t, &mut self.p_max, &cache.1);
        let shown = biomarker_rows(t, &cache.2, self.p_max, self.sort);
        if let Some(note) = export_row(ui, t, &shown, cache.2.len()) {
            self.note = note;
        }
        if !self.note.is_empty() {
            ui.label(&*self.note);
        }
        ui.label(match self.selected.and_then(|r| t.rows.get(r)) {
            Some(s) => tf!(
                "Selected: {} (see Box plot)",
                "Ausgewählt: {} (siehe Boxplot)",
                s.name
            ),
            None => lang::t(
                "Click a substance to see its box plot.",
                "Eine Substanz anklicken, um ihren Boxplot zu sehen.",
            )
            .into(),
        });
        if let Some(c) = biomarker_table(ui, t, &shown, self.selected, &mut self.sort) {
            self.selected = Some(c);
        }
    }

    fn box_tab(&mut self, ui: &mut egui::Ui, t: &Table) {
        let Some(row) = self.selected.filter(|r| *r < t.rows.len()) else {
            ui.label(lang::t(
                "Click a substance in the Two groups table.",
                "Eine Substanz in der Tabelle Zwei Gruppen anklicken.",
            ));
            return;
        };
        if self.sides.iter().all(Vec::is_empty) {
            ui.label(lang::t(
                "Choose replicate groups above to draw their boxes.",
                "Oben Replikatgruppen wählen, um ihre Boxen zu zeichnen.",
            ));
            return;
        }
        ui.label(tf!(
            "{} — summed quant ion integrals per run",
            "{} — summierte Integrale der Quant-Ionen pro Lauf",
            t.rows[row].name
        ));
        let groups: Vec<(usize, &String)> = (0..2)
            .flat_map(|s| self.sides[s].iter().map(move |g| (s, g)))
            .collect();
        let zero = self.zero();
        let names: Vec<String> = groups.iter().map(|(_, g)| (*g).clone()).collect();
        let boxes: Vec<BoxElem> = groups
            .iter()
            .enumerate()
            .filter_map(|(i, (side, g))| {
                let v = stats::group_values(t, row, std::slice::from_ref(*g), zero);
                let f = stats::five_numbers(&v)?;
                Some(
                    BoxElem::new(i as f64, BoxSpread::new(f.min, f.q1, f.median, f.q3, f.max))
                        .name(*g)
                        .fill(color(*side * 3 + 1).gamma_multiply(0.5))
                        .stroke(egui::Stroke::new(1.5, color(*side * 3 + 1)))
                        .box_width(0.5)
                        .whisker_width(0.3),
                )
            })
            .collect();
        plot_export::with_button(ui, "box-plot", |ui| {
            layout::plot("biomarker box plot")
                .x_axis_label(lang::t("Replicate group", "Replikatgruppe"))
                .y_axis_label(lang::t("Intensity", "Intensität"))
                .x_axis_formatter(move |m, _| {
                    axis_index(m.value)
                        .and_then(|i| names.get(i).cloned())
                        .unwrap_or_default()
                })
                .show(ui, |p| p.box_plot(BoxPlot::new("boxes", boxes)));
        });
    }

    fn pca_tab(&mut self, ui: &mut egui::Ui, generation: u64, t: &Table) {
        if self
            .pca
            .as_ref()
            .is_none_or(|p| p.0 != generation || p.1 != self.zero())
        {
            let r = stats::pca(t, POOL_GROUP, self.zero());
            self.pca = Some((generation, self.zero(), r));
        }
        let Some((_, _, result)) = &self.pca else {
            return;
        };
        let p = match result {
            Ok(p) => p,
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, errors::text(e));
                return;
            }
        };
        let (runs, substances) = (p.samples.len(), p.rows.len());
        ui.label(tf!(
            "{runs} runs (without {POOL_GROUP}), {substances} substances, z-scored per substance",
            "{runs} Läufe (ohne {POOL_GROUP}), {substances} Substanzen, z-transformiert pro Substanz"
        ));
        let k = p.proportion.len();
        self.pc.iter_mut().for_each(|c| *c = (*c).min(k - 1));
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.pca_view,
                PcaView::Scores,
                lang::t("Scores", "Scores"),
            );
            ui.selectable_value(
                &mut self.pca_view,
                PcaView::Loadings,
                lang::t("Loadings", "Ladungen"),
            );
            ui.selectable_value(
                &mut self.pca_view,
                PcaView::Variance,
                lang::t("Explained variance", "Erklärte Varianz"),
            );
            if self.pca_view != PcaView::Variance {
                for (axis, c) in ["x", "y"].into_iter().zip(&mut self.pc) {
                    egui::ComboBox::from_label(axis)
                        .selected_text(format!("PC{}", *c + 1))
                        .show_ui(ui, |ui| {
                            for (i, proportion) in p.proportion.iter().enumerate() {
                                ui.selectable_value(
                                    c,
                                    i,
                                    format!("PC{} ({:.1} %)", i + 1, 100.0 * proportion),
                                );
                            }
                        });
                }
            }
        });
        let name = match self.pca_view {
            PcaView::Scores => "pca-scores",
            PcaView::Loadings => "pca-loadings",
            PcaView::Variance => "pca-variance",
        };
        plot_export::with_button(ui, name, |ui| match self.pca_view {
            PcaView::Scores => scores_plot(ui, t, p, self.pc),
            PcaView::Loadings => loadings_plot(ui, t, p, self.pc),
            PcaView::Variance => variance_plot(ui, p),
        });
    }
}

/// Samples in the plane of two components, one colour per replicate group.
fn scores_plot(ui: &mut egui::Ui, t: &Table, p: &Pca, pc: [usize; 2]) {
    let label = |c: usize| format!("PC{} ({:.1} %)", c + 1, 100.0 * p.proportion[c]);
    let mut groups: Vec<&str> = Vec::new();
    for c in &p.samples {
        if !groups.contains(&t.groups[*c].as_str()) {
            groups.push(&t.groups[*c]);
        }
    }
    // The hues of the groups are too light to read as text on white; the points have them.
    let text_color = ui.visuals().text_color();
    layout::plot("pca scores")
        .legend(Legend::default())
        .data_aspect(1.0)
        .x_axis_label(label(pc[0]))
        .y_axis_label(label(pc[1]))
        .show(ui, |plot| {
            for (gi, g) in groups.iter().enumerate() {
                let at = |i: usize| [p.scores[pc[0]][i], p.scores[pc[1]][i]];
                let mine: Vec<usize> = (0..p.samples.len())
                    .filter(|i| t.groups[p.samples[*i]] == *g)
                    .collect();
                plot.points(
                    Points::new(*g, mine.iter().map(|i| at(*i)).collect::<Vec<_>>())
                        .radius(4.0)
                        .color(color(gi)),
                );
                for i in mine {
                    let text = egui::RichText::new(&t.runs[p.samples[i]]).color(text_color);
                    plot.text(Text::new("", at(i).into(), text).anchor(egui::Align2::LEFT_BOTTOM));
                }
            }
        });
}

/// The substances with the largest weight in the two components ("impact of metabolites").
fn loadings_plot(ui: &mut egui::Ui, t: &Table, p: &Pca, pc: [usize; 2]) {
    const SHOWN: usize = 25;
    let weight = |j: usize| p.loadings[pc[0]][j].hypot(p.loadings[pc[1]][j]);
    let mut order: Vec<usize> = (0..p.rows.len()).collect();
    order.sort_by(|a, b| weight(*b).total_cmp(&weight(*a)));
    order.truncate(SHOWN);
    let names: Vec<String> = order
        .iter()
        .map(|j| t.rows[p.rows[*j]].name.clone())
        .collect();
    // Horizontal bars, largest on top: long substance names read on the y axis.
    let bars = |c: usize, shift: f64| -> Vec<Bar> {
        order
            .iter()
            .enumerate()
            .map(|(i, j)| Bar::new(-(i as f64) + shift, p.loadings[c][*j]).width(0.35))
            .collect()
    };
    layout::plot("pca loadings")
        .legend(Legend::default())
        .x_axis_label(lang::t("Loading", "Ladung"))
        .y_axis_formatter(move |m, _| {
            axis_index(-m.value)
                .and_then(|i| names.get(i).cloned())
                .unwrap_or_default()
        })
        .show(ui, |plot| {
            plot.bar_chart(
                BarChart::new(format!("PC{}", pc[0] + 1), bars(pc[0], 0.2))
                    .horizontal()
                    .color(color(0)),
            );
            plot.bar_chart(
                BarChart::new(format!("PC{}", pc[1] + 1), bars(pc[1], -0.2))
                    .horizontal()
                    .color(color(1)),
            );
        });
}

/// Share of the variance per component and the running total.
fn variance_plot(ui: &mut egui::Ui, p: &Pca) {
    let mut sum = 0.0;
    let cumulative: PlotPoints = p
        .proportion
        .iter()
        .enumerate()
        .map(|(i, v)| {
            sum += v;
            [(i + 1) as f64, 100.0 * sum]
        })
        .collect();
    let bars: Vec<Bar> = p
        .proportion
        .iter()
        .enumerate()
        .map(|(i, v)| Bar::new((i + 1) as f64, 100.0 * v).width(0.6))
        .collect();
    layout::plot("pca variance")
        .legend(Legend::default())
        .x_axis_label(lang::t("Component", "Komponente"))
        .y_axis_label(lang::t("Explained variance (%)", "Erklärte Varianz (%)"))
        .show(ui, |plot| {
            // Fixed ids: a curve hidden in the legend stays hidden after a language switch (#341).
            let single = BarChart::new(lang::t("single", "einzeln"), bars);
            plot.bar_chart(single.id("single").color(color(0)));
            let sum = Line::new(lang::t("cumulative", "kumuliert"), cumulative);
            plot.line(sum.id("cumulative").color(color(1)));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use md_core::batch::Row;

    #[test]
    fn header_and_numbers_share_an_edge() {
        let t = Table {
            runs: vec!["a".into(), "b".into()],
            sources: vec![0, 1],
            groups: vec!["g1".into(), "g2".into()],
            rows: vec![Row {
                compound: 0,
                name: "X".into(),
                rt_s: 60.0,
                ions: vec![],
                values: vec![],
                rts_s: vec![],
            }],
        };
        let b = Biomarker {
            row: 0,
            hits: [111, 222],
            mean: [1.0, 2.0],
            sd: [1.0, 2.0],
            ratio: 0.5,
            p: Some(0.5),
        };
        let mut sort = None;
        let mut h = Harness::builder()
            .with_context_setup(crate::style::apply)
            .build_ui(|ui| {
                biomarker_table(ui, &t, &[&b], None, &mut sort);
            });
        h.run();
        for (title, cell) in [("Hits 1", "111"), ("Hits 2", "222")] {
            let head = h.get_by_label(title).rect().right();
            let num = h.get_by_label(cell).rect().right();
            assert!((head - num).abs() < 1.0, "{title}: {head} vs {num}");
        }
        // A click sorts, and so does Enter on the heading with the focus.
        h.get_by_label("Hits 2").click();
        h.run();
        h.get_by_label("Hits 2").focus();
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        drop(h);
        assert_eq!(sort, Some((3, true)));
    }

    /// A plot or table that takes all the free height must leave room for what follows it, or the
    /// window grows by that much in every frame.
    #[test]
    fn the_window_keeps_its_height_in_every_tab() {
        let rows = (0..60).map(|j| Row {
            compound: j,
            name: format!("Substance {j}"),
            rt_s: 60.0,
            ions: vec![],
            values: (0..4)
                .map(|i| Some(((i * 7 + j * 3) % 11) as f64))
                .collect(),
            rts_s: vec![],
        });
        let t = Table {
            runs: ["a", "b", "c", "d"].map(String::from).into(),
            sources: vec![0, 1, 2, 3],
            groups: ["g1", "g1", "g2", "g2"].map(String::from).into(),
            rows: rows.collect(),
        };
        for (tab, pca_view) in [
            (Tab::Table, PcaView::Scores),
            (Tab::Box, PcaView::Scores),
            (Tab::Pca, PcaView::Scores),
            (Tab::Pca, PcaView::Loadings),
            (Tab::Pca, PcaView::Variance),
        ] {
            let mut s = Statistics {
                open: true,
                seen: 1,
                tab,
                pca_view,
                selected: Some(0),
                note: msg!("Saved {}", "Gespeichert: {}", "biomarkers.csv"),
                ..Default::default()
            };
            s.compare("g1", "g2");
            let ctx = egui::Context::default();
            crate::style::apply(&ctx);
            let heights: Vec<f32> = (0..12)
                .map(|_| {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1500.0, 1000.0),
                        )),
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(input, |ui| s.window(ui.ctx(), Some((1, &t)), false));
                    out.textures_delta.clear();
                    let id = egui::Id::unique("Biomarker statistics");
                    ctx.memory(|m| m.area_rect(id)).unwrap().height()
                })
                .collect();
            let (settled, last) = (heights[4], heights[11]);
            assert!(
                last <= settled + 0.5,
                "tab {}, view {}: {heights:?}",
                tab as u8,
                pca_view as u8
            );
        }
    }
}
