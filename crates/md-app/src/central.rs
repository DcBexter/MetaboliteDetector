//! Central panel: trace selection, TIC/SIC plots, scan cursor and the spectrum below them.

use eframe::egui;
use egui_plot::{Bar, BarChart, Line, PlotPoint, Points, Text, VLine};

use crate::lang::{t, tf};
use crate::plot_export::Area;
use md_core::decimate;
use md_core::view::{highest_in_view, visible_labels};
use std::cell::OnceCell;
use std::sync::Arc;

use crate::view::{self, Nav, View};
use crate::{App, Run, Trace, color, detail, export, identify, layout};

fn chromatogram_help() -> [&'static str; 7] {
    [
        t(
            "Click: show the scan at that time; near a dot or triangle, that component.",
            "Klick: den Scan zu dieser Zeit zeigen; nahe einem Punkt oder Dreieck diese Komponente.",
        ),
        t(
            "← / →: previous or next scan.",
            "← / →: vorheriger oder nächster Scan.",
        ),
        t(
            "Drag, or mouse wheel: move the view.",
            "Ziehen oder Mausrad: die Ansicht verschieben.",
        ),
        t(
            "Ctrl + mouse wheel or pinch: zoom; drag on an axis: stretch it.",
            "Strg + Mausrad oder Zwei-Finger-Geste: zoomen; auf einer Achse ziehen: sie dehnen.",
        ),
        t(
            "Right mouse button, drag a box: zoom into the box.",
            "Rechte Maustaste, Rahmen ziehen: in den Rahmen zoomen.",
        ),
        t(
            "Double-click, or All: show all data.",
            "Doppelklick oder Alles: alle Daten zeigen.",
        ),
        t(
            "The dots and triangles mark the detected components; the triangles are easier to hit.",
            "Die Punkte und Dreiecke markieren die erkannten Komponenten; die Dreiecke sind leichter zu treffen.",
        ),
    ]
}

fn spectrum_help() -> [&'static str; 5] {
    [
        t(
            "Click a bar: the SIC shows that m/z.",
            "Klick auf einen Balken: das SIC zeigt dieses m/z.",
        ),
        t(
            "Drag, or mouse wheel: move the view.",
            "Ziehen oder Mausrad: die Ansicht verschieben.",
        ),
        t(
            "Ctrl + mouse wheel or pinch: zoom; drag on an axis: stretch it.",
            "Strg + Mausrad oder Zwei-Finger-Geste: zoomen; auf einer Achse ziehen: sie dehnen.",
        ),
        t(
            "Right mouse button, drag a box: zoom into the box.",
            "Rechte Maustaste, Rahmen ziehen: in den Rahmen zoomen.",
        ),
        t(
            "Double-click, or All: show all masses.",
            "Doppelklick oder Alles: alle Massen zeigen.",
        ),
    ]
}

/// Visible x range in minutes (unbounded when auto-fitted); after a unit change it also moves the
/// zoomed window into the new unit.
fn visible_minutes(p: &mut egui_plot::PlotUi, view: &View) -> (f64, f64) {
    if p.auto_bounds().x {
        return (f64::NEG_INFINITY, f64::INFINITY);
    }
    let b = p.plot_bounds();
    let old = view.bounds_in.unwrap_or(view.unit);
    let to_min = |x: f64| old.to_seconds(x) / 60.0;
    if old != view.unit {
        let conv = |x: f64| view.time(to_min(x));
        p.set_plot_bounds(egui_plot::PlotBounds::from_min_max(
            [conv(b.min()[0]), b.min()[1]],
            [conv(b.max()[0]), b.max()[1]],
        ));
    }
    (to_min(b.min()[0]), to_min(b.max()[0]))
}

/// How far a drawn line may leave the data, vertically, in points; too little to see.
const THIN_PX: f64 = 0.1;

/// A run's trace and the cell holding its derivative.
type Series<'a> = (&'a [f64], &'a OnceCell<Vec<f64>>);

/// Points of one run in the view's unit: at most ~2 per pixel, optionally as the derivative.
fn run_points(
    run: &Run,
    (ys, d): Series<'_>,
    view: &View,
    (lo, hi): (f64, f64),
    width: usize,
) -> Vec<[f64; 2]> {
    // The derivative is computed once per trace (`Run::d_tic`, `Run::d_sic`), not per frame.
    let ys = if view.derivative {
        d.get_or_init(|| md_core::first_derivative(ys))
    } else {
        ys
    };
    // Decimate in minutes, then convert: the scan arrays stay untouched.
    let mut points = decimate(&run.minutes, ys, lo, hi, width);
    for pt in &mut points {
        pt[0] = view.time(pt[0]);
    }
    points
}

/// Rough width of one label character, the gap between labels and the height of a text, in points.
const LABEL_CHAR_PX: f32 = 7.5;
const LABEL_GAP_PX: f32 = 6.0;
const LABEL_PX: f64 = 18.0;
/// A click this close to a component apex (along the time axis) selects the component.
const SNAP_PX: f64 = 10.0;

/// The index of a run and the points of its line.
type RunLine = (usize, Vec<[f64; 2]>);

/// The lines of the visible runs, and the lowest and highest value on them.
fn run_lines(
    runs: &[Run],
    trace: fn(&Run) -> Series<'_>,
    view: &View,
    range: (f64, f64),
    width: usize,
) -> (Vec<RunLine>, Option<(f64, f64)>) {
    let mut y_span: Option<(f64, f64)> = None;
    let mut lines = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        let tr = trace(run);
        // A SIC is empty until its first job finishes.
        if run.visible && tr.0.len() == run.minutes.len() {
            let points = run_points(run, tr, view, range, width);
            for q in &points {
                let (l, h) = y_span.unwrap_or((q[1], q[1]));
                y_span = Some((l.min(q[1]), h.max(q[1])));
            }
            lines.push((i, points));
        }
    }
    (lines, y_span)
}

/// The y range of this frame, so the triangles do not lag behind an auto-fitted axis. Auto Y fits the
/// axis to `y_span`, the lowest and highest value drawn, with a margin on both sides and, when `named`,
/// room for a name on the highest peak.
fn fit_y(
    p: &mut egui_plot::PlotUi,
    view: &View,
    y_span: Option<(f64, f64)>,
    named: bool,
) -> (f64, f64) {
    let Some((l, h)) = y_span.filter(|_| view.auto_y) else {
        let b = p.plot_bounds();
        return (b.min()[1], b.max()[1]);
    };
    let pad = ((h - l) * 0.05).max(f64::EPSILON);
    // A name on the highest peak needs its own height above it.
    let px = f64::from(p.response().rect.height()).max(2.0 * LABEL_PX);
    let head = match named {
        true => pad.max((h - l + pad) * LABEL_PX / (px - LABEL_PX)),
        false => pad,
    };
    let (y_lo, y_hi) = (l - pad, h + head);
    p.set_plot_bounds_y(y_lo..=y_hi);
    (y_lo, y_hi)
}

/// A dot on the TIC at each of the component `apexes` (scans).
fn draw_dots(p: &mut egui_plot::PlotUi, run: &Run, view: &View, apexes: &[usize]) {
    if apexes.is_empty() {
        return;
    }
    let at = |s: &usize| [view.time(run.minutes[*s]), run.tic[*s]];
    let dots = apexes.iter().map(at).collect::<Vec<_>>();
    p.points(Points::new(t("components", "Komponenten"), dots).radius(3.0));
}

/// A triangle at height `y` below each of the component `apexes` (scans): a bigger click target than
/// the dot.
fn draw_triangles(
    p: &mut egui_plot::PlotUi,
    run: &Run,
    view: &View,
    apexes: &[usize],
    y: f64,
    color: egui::Color32,
) {
    if apexes.is_empty() {
        return;
    }
    let at = |s: &usize| [view.time(run.minutes[*s]), y];
    let triangles = apexes.iter().map(at).collect::<Vec<_>>();
    p.points(
        Points::new(t("components", "Komponenten"), triangles)
            .shape(egui_plot::MarkerShape::Up)
            .radius(5.0)
            .color(color),
    );
}

/// Writes the names at their peaks. Hides overlapping ones, best score first (3.3 does the same).
fn draw_names(p: &mut egui_plot::PlotUi, view: &View, labels: &[identify::Label], px_per_t: f64) {
    let left = p.plot_bounds().min()[0];
    let starts: Vec<f32> = labels
        .iter()
        .map(|l| ((view.time(l.0[0]) - left) * px_per_t) as f32)
        .collect();
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| l.1.chars().count() as f32 * LABEL_CHAR_PX + LABEL_GAP_PX)
        .collect();
    let scores: Vec<f64> = labels.iter().map(|l| l.3).collect();
    let keep = visible_labels(&starts, &widths, &scores);
    for ((at, name, color, _), _) in labels.iter().zip(&keep).filter(|(_, k)| **k) {
        let text = egui::RichText::new(name).color(*color);
        let at = [view.time(at[0]), at[1]];
        p.text(Text::new(t("hits", "Treffer"), at.into(), text).anchor(egui::Align2::LEFT_BOTTOM));
    }
}

/// One chromatogram plot with a line per run and the components of run `active` as triangles, on the
/// TIC also as dots with their names; unzoomed when `reset`, moved by `nav` (only in one of two linked
/// plots: the link hands the change to the other); returns the clicked retention time and the snap
/// radius `SNAP_PX`, both in minutes.
fn trace_plot(
    ui: &mut egui::Ui,
    (id, reset, nav): (&str, bool, Option<Nav>),
    label: &str,
    height: f32,
    (runs, active): (&[Run], usize),
    view: &View,
    trace: fn(&Run) -> Series<'_>,
) -> Option<(f64, f64)> {
    let run = &runs[active];
    // Dots and names sit on the intensity, which the derivative and the SIC do not show.
    let named = id == "tic" && !view.derivative;
    let dark = ui.visuals().dark_mode;
    // Neither a run colour nor the dots' red, so the triangles stand out from the lines.
    let marker = ui.visuals().strong_text_color();
    let link = egui::Id::unique("chromatograms");
    let mut plot = layout::plot(id);
    if reset {
        plot = plot.reset();
    }
    let plot = plot
        .height(height)
        // Same width in both plots, so their linked x axes line up.
        .y_axis_min_width(90.0)
        .link_axis(link, [true, false])
        .link_cursor(link, [true, false])
        .show_crosshair(view.crosshair)
        .x_axis_label(tf!(
            "Retention time ({})",
            "Retentionszeit ({})",
            view.unit.label()
        ))
        .y_axis_label(label);
    let plot = layout::beside_title(ui, |ui| {
        plot.show(ui, |p| {
            // Draw at most ~2 points per pixel of the visible range, whatever the file size.
            let (lo, hi) = visible_minutes(p, view);
            let width = p.response().rect.width().max(100.0) as usize;
            let (lines, y_span) = run_lines(runs, trace, view, (lo, hi), width);
            // Whether the plot fits its y axis to all its items.
            let fits_items = !view.auto_y && p.auto_bounds().y;
            // Marks far out of sight cost time and change nothing, except where they count for that fit.
            // A view width on both sides keeps names that reach into the view.
            let (from, to) = match fits_items {
                true => (f64::NEG_INFINITY, f64::INFINITY),
                false => (lo - (hi - lo), hi + (hi - lo)),
            };
            let apexes: Vec<usize> = (run.components.iter())
                .map(|k| k.apex_scan as usize)
                .filter(|s| (from..=to).contains(&run.minutes[*s]))
                .collect();
            let labels = match named {
                true => identify::labels(run, (from, to), |s| view.shows(s), dark),
                false => Vec::new(),
            };
            if let Some(nav) = nav {
                nav.apply(p);
            }
            let (y_lo, y_hi) = fit_y(p, view, y_span, !labels.is_empty());
            let height = f64::from(p.response().rect.height());
            let per_px = (y_hi - y_lo) / height.max(1.0);
            for (i, points) in lines {
                let points = md_core::thin(points, per_px * THIN_PX);
                p.line(Line::new(runs[i].name.as_str(), points).color(color(i)));
            }
            if named {
                draw_dots(p, run, view, &apexes);
            }
            // The triangles stand on the x axis. With Auto Y off and the plot fitting its items itself,
            // a triangle below the data would lower the range every frame, so it sits on the lowest
            // data point.
            let y = match y_span {
                Some((low, _)) if fits_items => low,
                _ => y_lo + 8.0 * (y_hi - y_lo) / height.max(1.0),
            };
            draw_triangles(p, run, view, &apexes, y, marker);
            let b = p.plot_bounds();
            let px_per_t = p.response().rect.width() as f64 / (b.max()[0] - b.min()[0]).max(1e-9);
            draw_names(p, view, &labels, px_per_t);
            p.vline(VLine::new("", view.time(run.minutes[run.scan])));
            (p.pointer_coordinate(), view.minutes(SNAP_PX / px_per_t))
        })
    });
    let (at, radius) = plot.inner;
    plot.response
        .clicked()
        .then_some((view.minutes(at?.x), radius))
}

impl App {
    pub fn central_panel(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if self.runs.is_empty() {
                return self.start_screen(ui);
            }
            if self.trace != Trace::Tic {
                self.update_sics(ui.ctx());
            }
            if self.runs.get(self.active).is_none() {
                return;
            }
            self.step_scan(ui);
            // The chromatogram on top, the spectrum and Detected Peaks side by side below; each
            // split can be dragged, and the top leaves the spectrum at least 160 px.
            let p = self.panels;
            // A hidden plot has nothing on screen to save as a picture.
            if !p.chromatogram {
                self.export.chromatograms = Area::default();
            }
            if !p.spectrum {
                self.export.spectrum = Area::default();
            }
            let below = p.spectrum || p.detected_peaks;
            let none = egui::Frame::NONE;
            if p.chromatogram && below {
                let h = ui.available_height();
                egui::Panel::top("chromatograms")
                    .resizable(true)
                    .frame(none.inner_margin(egui::Margin {
                        bottom: 6,
                        ..Default::default()
                    }))
                    .default_size(h * 0.55)
                    .size_range((h * 0.25)..=(h - 160.0).max(h * 0.5))
                    .show(ui, |ui| self.chromatogram_area(ui));
                // The splitter's grab zone reaches 3 px into the area below.
                ui.add_space(6.0);
            } else if p.chromatogram {
                self.chromatogram_area(ui);
            }
            if p.detected_peaks && p.spectrum {
                let w = ui.available_width();
                egui::Panel::right("detected peaks")
                    .resizable(true)
                    .frame(none.inner_margin(egui::Margin {
                        left: 6,
                        ..Default::default()
                    }))
                    .default_size(w * 0.36)
                    .size_range((w * 0.2)..=(w * 0.8))
                    .show(ui, |ui| self.detected_peaks(ui));
            } else if p.detected_peaks {
                self.detected_peaks(ui);
            }
            if p.spectrum {
                let right = if p.detected_peaks { 6 } else { 0 };
                (none.inner_margin(egui::Margin {
                    right,
                    ..Default::default()
                }))
                .show(ui, |ui| self.spectrum_plot(ui));
            }
        });
    }

    /// Drops the cached derivatives once the view no longer shows them.
    fn free_derivatives(&mut self) {
        if !self.view.derivative {
            for run in &mut self.runs {
                run.d_tic.take();
                run.d_sic.take();
            }
        }
    }

    fn chromatogram_area(&mut self, ui: &mut egui::Ui) {
        self.trace_controls(ui);
        ui.horizontal_wrapped(|ui| {
            self.view.nav = view::nav_buttons(ui, &chromatogram_help());
            self.view.controls(ui);
            self.free_derivatives();
            if ui.button(t("Run info", "Laufinfo")).clicked() {
                self.view.info_open = true;
            }
        });
        let clicked = self.chromatogram_plots(ui);
        self.select_clicked(clicked);
    }

    /// Nothing open yet: the two ways in, instead of empty plots and controls. While the first runs
    /// load, a spinner; the status bar counts the files and holds the only Cancel.
    fn start_screen(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            if !self.loading.is_empty() {
                ui.spinner();
                return;
            }
            ui.label(t(
                "Open GC-MS runs (NetCDF or old .bin) to see their chromatograms and spectra.",
                "GC-MS-Läufe öffnen (NetCDF oder altes .bin), um ihre Chromatogramme und Spektren zu sehen.",
            ));
            ui.add_space(8.0);
            self.open_chromatograms_button(ui);
            self.open_library_button(ui);
        });
    }

    fn trace_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.trace, Trace::Tic, "TIC")
                .on_hover_text(t(
                    "Total ion chromatogram: the sum of all masses per scan",
                    "Totalionenchromatogramm: die Summe aller Massen pro Scan",
                ));
            ui.selectable_value(&mut self.trace, Trace::Sic, "SIC")
                .on_hover_text(t(
                    "Selected ion chromatogram: only the chosen m/z",
                    "Ionenchromatogramm: nur das gewählte m/z",
                ));
            ui.selectable_value(&mut self.trace, Trace::Both, "TIC + SIC")
                .on_hover_text(t(
                    "Both, one above the other with a shared time axis",
                    "Beide, übereinander mit gemeinsamer Zeitachse",
                ));
            // Each control on its own, not in a nested scope, so the row can wrap between them.
            let sic = self.trace != Trace::Tic;
            let label = ui.add_enabled(sic, egui::Label::new("m/z"));
            ui.add_enabled(
                sic,
                egui::DragValue::new(&mut self.mz)
                    .range(1.0..=2000.0)
                    .max_decimals(2),
            )
            .labelled_by(label.id)
            .on_hover_text(t(
                "Ion whose intensity the SIC trace shows",
                "Ion, dessen Intensität die SIC-Spur zeigt",
            ))
            .on_disabled_hover_text(t(
                "Used by the SIC trace; pick SIC or TIC + SIC",
                "Für die SIC-Spur; SIC oder TIC + SIC wählen",
            ));
            let label = ui.add_enabled(sic, egui::Label::new("±"));
            ui.add_enabled(
                sic,
                egui::DragValue::new(&mut self.tolerance)
                    .range(0.0..=10.0)
                    .speed(0.05)
                    .max_decimals(2),
            )
            .labelled_by(label.id)
            .on_hover_text(t(
                "Window around the m/z that the SIC trace adds up",
                "Fenster um das m/z, das die SIC-Spur aufsummiert",
            ))
            .on_disabled_hover_text(t(
                "Used by the SIC trace; pick SIC or TIC + SIC",
                "Für die SIC-Spur; SIC oder TIC + SIC wählen",
            ));
        });
    }

    pub fn derivative_label(&self, label: String) -> String {
        if self.view.derivative {
            format!("d/dscan {label}")
        } else {
            label
        }
    }

    /// Arrow keys move the scan cursor of the active run, unless a focused control takes them.
    fn step_scan(&mut self, ui: &egui::Ui) {
        if layout::arrows_taken(ui.ctx()) {
            return;
        }
        let run = &mut self.runs[self.active];
        let last = run.data.scan_count() - 1;
        ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) {
                (run.scan, run.component) = ((run.scan + 1).min(last), None);
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                (run.scan, run.component) = (run.scan.saturating_sub(1), None);
            }
        });
    }

    /// The TIC and/or SIC plots, filling the room left; returns the clicked retention time and the
    /// snap radius (min).
    fn chromatogram_plots(&mut self, ui: &mut egui::Ui) -> Option<(f64, f64)> {
        let run = &self.runs[self.active];
        // A zoom belongs to the run it was made on.
        let reset = !(self.plotted.as_ref()).is_some_and(|p| p.ptr_eq(&Arc::downgrade(&run.data)))
            || self.view.nav == Some(Nav::All);
        if reset {
            self.plotted = Some(Arc::downgrade(&run.data));
        }
        let plots = if self.trace == Trace::Both { 2.0 } else { 1.0 };
        let gap = ui.spacing().item_spacing.y * (plots - 1.0);
        let height = ((ui.available_height() - gap) / plots).max(64.0);
        let mut clicked = None;
        let top = ui.cursor().min;
        // The old "Axes labels" switch hides the y titles of the chromatograms.
        let axes = self.settings.appearance.axes_labels;
        let y_title = |ui: &egui::Ui, label: String, short: &str| match axes {
            true => layout::fitting_title(ui, height - layout::X_AXIS_PX, &[label, short.into()]),
            false => String::new(),
        };
        let runs = (&self.runs[..], self.active);
        if self.trace != Trace::Sic {
            clicked = trace_plot(
                ui,
                ("tic", reset, self.view.nav),
                &y_title(ui, self.derivative_label("TIC".into()), "TIC"),
                height,
                runs,
                &self.view,
                |r| (&r.tic, &r.d_tic),
            );
        }
        if self.trace != Trace::Tic {
            let label = format!("SIC m/z {} ± {}", self.mz, self.tolerance);
            let label = y_title(ui, self.derivative_label(label), "SIC");
            let sic = trace_plot(
                ui,
                (
                    "sic",
                    reset,
                    self.view.nav.filter(|_| self.trace == Trace::Sic),
                ),
                &label,
                height,
                runs,
                &self.view,
                |r| (&r.sic, &r.d_sic),
            );
            clicked = clicked.or(sic);
        }
        self.export.chromatograms = Area::since(ui, top);
        self.view.bounds_in = None;
        clicked
    }

    /// A click selects the scan at that time, snapping to the nearest component apex within
    /// `radius` (min).
    fn select_clicked(&mut self, clicked: Option<(f64, f64)>) {
        let run = &mut self.runs[self.active];
        let Some((x, radius)) = clicked else {
            return;
        };
        if let Some(s) = run.data.scan_at(x * 60.0) {
            let off = |k: &usize| (run.minutes[run.components[*k].apex_scan as usize] - x).abs();
            run.component = (0..run.components.len())
                .min_by(|a, b| off(a).total_cmp(&off(b)))
                .filter(|k| off(k) <= radius);
            run.scan = run
                .component
                .map_or(s, |k| run.components[k].apex_scan as usize);
        }
    }

    /// The scan and its retention time, typed in or dragged; the nearest scan to a time is taken.
    fn scan_entry(&mut self, ui: &mut egui::Ui) {
        let run = &mut self.runs[self.active];
        let mut scan = None;
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(t("Scan", "Scan"));
            let mut n = run.scan + 1;
            if ui
                .add(egui::DragValue::new(&mut n).range(1..=run.data.scan_count()))
                .labelled_by(label.id)
                .on_hover_text(t(
                    "Scan whose spectrum is shown; ←/→ step through the scans",
                    "Scan, dessen Spektrum gezeigt wird; ←/→ blättern durch die Scans",
                ))
                .changed()
            {
                scan = Some(n - 1);
            }
            let label = ui.label(format!("RT ({})", self.view.unit.label()));
            let mut rt = self.view.time(run.minutes[run.scan]);
            if ui
                .add(egui::DragValue::new(&mut rt).max_decimals(3))
                .labelled_by(label.id)
                .on_hover_text(t(
                    "Retention time of the shown scan; the nearest scan is taken",
                    "Retentionszeit des gezeigten Scans; der nächste Scan wird genommen",
                ))
                .changed()
            {
                scan = run.data.scan_at(self.view.minutes(rt) * 60.0);
            }
            self.view.spectrum_nav = view::nav_buttons(ui, &spectrum_help());
        });
        if let Some(s) = scan {
            (run.scan, run.component) = (s, None);
        }
    }

    fn spectrum_plot(&mut self, ui: &mut egui::Ui) {
        // The controls scroll where the window is too low for them, so the plot stays in view: they get
        // what 150 px of plot leave, at least 40 %, and only whole rows, so none looks cut off.
        let row = layout::button_height(ui) + ui.spacing().item_spacing.y;
        let room = (ui.available_height() - 150.0).max(ui.available_height() * 0.4);
        let room = (room / row).floor().max(1.0) * row;
        egui::ScrollArea::both()
            .id_salt("spectrum controls")
            .max_height(room)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                self.scan_entry(ui);
                export::norm_picker(ui, &mut self.export.norm);
                let run = &self.runs[self.active];
                let (title, ..) = export::shown_spectrum(run, self.export.norm);
                let cmp = detail::comparison(run, self.export.norm);
                if let Some(e) =
                    detail::controls(ui, &mut self.spectrum_mode, &title, cmp.as_ref(), &run.name)
                {
                    self.error = Some(e);
                }
            });
        let run = &self.runs[self.active];
        let (title, mz, y) = export::shown_spectrum(run, self.export.norm);
        let cmp = detail::comparison(run, self.export.norm);
        // Without a library hit only the found spectrum can be drawn.
        let mode = cmp
            .as_ref()
            .map_or(detail::Mode::Normal, |_| self.spectrum_mode);
        let top = ui.cursor().min;
        let label = match self.export.norm {
            md_core::spectrum::Normalization::None => t("Intensity", "Intensität"),
            _ => t("Normalised intensity", "Normierte Intensität"),
        };
        let (ions, charts) = match (&cmp, mode) {
            (Some((c, lib)), detail::Mode::Split | detail::Mode::Difference) => {
                (c.mz.clone(), detail::charts(mode, c, &lib.name))
            }
            _ => {
                let bars = mz.iter().zip(&y).map(|(m, i)| Bar::new(*m, *i).width(0.3));
                let chart = BarChart::new(title.clone(), bars.collect());
                (mz.clone(), vec![chart])
            }
        };
        let look = self.settings.appearance;
        // The bars reach the frame's margin; the m/z above the highest one needs room for its text.
        let px = f64::from((ui.available_height() - layout::X_AXIS_PX).max(60.0));
        let mut plot = layout::plot("spectrum")
            .set_margin_fraction(egui::vec2(0.05, (LABEL_PX / px).max(0.05) as f32));
        if look.axes_labels {
            // The run stands in the title for the saved picture; a low plot has no room for it.
            let titles = [format!("{label} — {}", run.name), label.to_owned()];
            plot = plot
                .x_axis_label("m/z")
                .y_axis_label(layout::fitting_title(ui, px as f32, &titles));
        }
        // The old caption marks the found spectrum only, also when the library one is drawn below it.
        let labelled: Vec<(f64, f64)> = match (&cmp, mode) {
            (_, detail::Mode::Difference) => Vec::new(),
            (Some((c, _)), detail::Mode::Split) => {
                c.mz.iter().copied().zip(c.found.clone()).collect()
            }
            _ => mz.iter().copied().zip(y.iter().copied()).collect(),
        };
        if mode != detail::Mode::Normal {
            plot = plot.legend(egui_plot::Legend::default());
        }
        let nav = self.view.spectrum_nav;
        if nav == Some(Nav::All) {
            plot = plot.reset();
        }
        let draw = |p: &mut egui_plot::PlotUi| {
            if let Some(nav) = nav {
                nav.apply(p);
            }
            for chart in charts {
                p.bar_chart(chart);
            }
            if look.peak_labels {
                let b = p.plot_bounds();
                let mut texts: Vec<egui::Rect> = Vec::new();
                for (m, v) in highest_in_view(&labelled, b.min()[0], b.max()[0]) {
                    // The f32 masses print without widening noise.
                    let (at, text) = (PlotPoint::new(m, v), format!("{}", m as f32));
                    let size = egui::vec2(text.len() as f32 * LABEL_CHAR_PX, LABEL_PX as f32);
                    let anchor = egui::Align2::CENTER_BOTTOM;
                    let rect = anchor.anchor_size(p.screen_from_plot(at), size);
                    // The higher peak keeps its label where two would run into each other.
                    if texts.iter().any(|r| r.intersects(rect)) {
                        continue;
                    }
                    texts.push(rect);
                    // No name: a named item would get a legend row.
                    p.text(Text::new("", at, text).anchor(anchor));
                }
            }
            p.pointer_coordinate()
        };
        let shown = layout::beside_title(ui, |ui| plot.show(ui, draw));
        // A click on the plot sets the SIC to the nearest ion.
        if shown.response.clicked()
            && !shown.response.double_clicked()
            && let Some(at) = shown.inner
            && let Some(ion) = ions
                .iter()
                .copied()
                .min_by(|a, b| (a - at.x).abs().total_cmp(&(b - at.x).abs()))
        {
            detail::pick_ion(&mut self.mz, &mut self.trace, ion);
        }
        // Not the plot response: that is only the inner area, the PNG needs axes and titles too.
        self.export.spectrum = Area::since(ui, top);
    }
}

#[cfg(test)]
mod tests {
    use crate::App;
    use eframe::egui;

    fn run_of(n: usize) -> crate::Run {
        let mut run = crate::results::tests::run();
        run.minutes = (0..n).map(|i| i as f64 * 1e-3).collect();
        run.tic = (0..n).map(|i| (i as f64 * 0.01).sin() * 1e6).collect();
        run
    }

    #[test]
    fn the_cached_derivative_gives_the_same_points_and_follows_new_data() {
        let view = crate::view::View {
            derivative: true,
            ..Default::default()
        };
        let mut run = run_of(10_000);
        let range = (f64::NEG_INFINITY, f64::INFINITY);
        let direct = {
            let d = md_core::first_derivative(&run.tic);
            md_core::decimate(&run.minutes, &d, range.0, range.1, 800)
                .into_iter()
                .map(|p| [view.time(p[0]), p[1]])
                .collect::<Vec<_>>()
        };
        let pts =
            |run: &crate::Run| super::run_points(run, (&run.tic, &run.d_tic), &view, range, 800);
        assert_eq!(pts(&run), direct);
        assert_eq!(pts(&run), direct, "second frame reads the cache");
        // A new SIC clears its cell (loading.rs); the cell then follows the new data.
        run.tic = vec![1.0; 10_000];
        run.d_tic.take();
        assert_ne!(pts(&run), direct);
    }

    #[test]
    fn a_new_sic_clears_its_cached_derivative() {
        let mut app = App::default();
        app.runs.push(crate::results::tests::run());
        let ctx = egui::Context::default();
        let settle = |app: &mut App| {
            let t = std::time::Instant::now();
            loop {
                app.update_sics(&ctx);
                if app.runs[0].sic_job.is_none() {
                    break;
                }
                assert!(t.elapsed().as_secs() < 10, "SIC job never finished");
                std::thread::yield_now();
            }
        };
        settle(&mut app);
        let view = crate::view::View {
            derivative: true,
            ..Default::default()
        };
        let range = (f64::NEG_INFINITY, f64::INFINITY);
        let run = &app.runs[0];
        super::run_points(run, (&run.sic, &run.d_sic), &view, range, 800);
        assert!(run.d_sic.get().is_some(), "the first frame fills the cache");
        app.mz += 1.0;
        settle(&mut app);
        assert!(app.runs[0].d_sic.get().is_none());
    }

    #[test]
    fn leaving_the_derivative_view_frees_the_cache() {
        let mut app = App::default();
        app.runs.push(crate::results::tests::run());
        app.view.derivative = true;
        let run = &app.runs[0];
        super::run_points(run, (&run.tic, &run.d_tic), &app.view, (0.0, 1e9), 800);
        run.d_sic.set(vec![0.0]).unwrap(); // the fixture's SIC is empty
        assert!(run.d_tic.get().is_some() && run.d_sic.get().is_some());
        app.free_derivatives();
        assert!(app.runs[0].d_tic.get().is_some(), "still shown");
        app.view.derivative = false;
        app.free_derivatives();
        assert!(app.runs[0].d_tic.get().is_none() && app.runs[0].d_sic.get().is_none());
    }

    /// `cargo test --release -p metabolite-detector frame_time -- --ignored --nocapture`
    #[test]
    #[ignore = "timing only"]
    fn frame_time_of_15_runs_in_derivative_view() {
        use std::time::Instant;
        let view = crate::view::View {
            derivative: true,
            ..Default::default()
        };
        let mut runs: Vec<_> = (0..15).map(|_| run_of(500_000)).collect();
        let range = (f64::NEG_INFINITY, f64::INFINITY);
        let mut time = |fresh: bool| {
            let t = Instant::now();
            for r in &mut runs {
                if fresh {
                    r.d_tic.take();
                }
                super::run_points(r, (&r.tic, &r.d_tic), &view, range, 1500);
            }
            t.elapsed()
        };
        let before = time(true); // every frame recomputes, as before the cache
        time(false);
        let after = time(false);
        println!("15 runs x 500k scans: per frame before {before:?}, after {after:?}");
    }

    #[test]
    fn a_click_snaps_to_the_nearest_component_within_the_radius() {
        let mut app = App::default();
        // Components at 1 and 2 min.
        app.runs.push(crate::results::tests::run());
        app.select_clicked(Some((1.7, 0.2)));
        assert_eq!((app.runs[0].component, app.runs[0].scan), (None, 2));
        app.select_clicked(Some((1.85, 0.2)));
        assert_eq!((app.runs[0].component, app.runs[0].scan), (Some(1), 2));
        app.select_clicked(Some((0.2, 0.25)));
        assert_eq!((app.runs[0].component, app.runs[0].scan), (None, 0));
    }
}
