//! Shared layout, so no window or panel puts one control on top of another; the spacing itself is
//! in `style::apply`.

use eframe::egui;
use egui_plot::{AxisHints, Plot};
use md_core::results::next_sort;

use crate::lang::t;

/// A resizable list on the left and its details beside it, each with the panel margin, so the
/// details never start on the list's edge.
pub fn list_and_details<T>(
    ui: &mut egui::Ui,
    id: &str,
    state: &mut T,
    list: impl FnOnce(&mut T, &mut egui::Ui),
    details: impl FnOnce(&mut T, &mut egui::Ui),
) {
    egui::Panel::left(id)
        .resizable(true)
        .default_size(260.0)
        .min_size(160.0)
        .show(ui, |ui| list(state, ui));
    egui::CentralPanel::default().show(ui, |ui| details(state, ui));
}

/// The heading of a sortable column: a click sorts, an arrow shows the direction. A screen reader
/// hears the direction as well.
pub fn sort_header<C: PartialEq>(
    ui: &mut egui::Ui,
    sort: &mut Option<(C, bool)>,
    col: C,
    title: &str,
) {
    let desc = sort.as_ref().filter(|s| s.0 == col).map(|s| s.1);
    let arrow = desc.map_or("", |d| [" ▲", " ▼"][d as usize]);
    let text = egui::RichText::new(format!("{title}{arrow}")).strong();
    let resp = ui
        .add(egui::Label::new(text).sense(egui::Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(t(
            "Click to sort: ascending, descending, off",
            "Klicken zum Sortieren: aufsteigend, absteigend, aus",
        ));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColumnHeader, true, title));
    if let Some(desc) = desc {
        use egui::accesskit::SortDirection::{Ascending, Descending};
        ui.ctx().accesskit_node_builder(resp.id, |node| {
            node.set_sort_direction(if desc { Descending } else { Ascending });
        });
    }
    if resp.clicked() {
        *sort = next_sort(sort.take(), col);
    }
}

/// The areas of the main window; the View menu shows or hides each, egui keeps their sizes.
/// `persist` saves this; eframe saves the sizes with egui's memory (S4, #253).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panels {
    pub runs: bool,
    pub components: bool,
    pub chromatogram: bool,
    pub spectrum: bool,
    pub detected_peaks: bool,
    pub info: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            runs: true,
            components: true,
            chromatogram: true,
            spectrum: true,
            detected_peaks: true,
            info: true,
        }
    }
}

impl Panels {
    /// Each area under its saved key; unlike the menu names these never change.
    pub fn saved(&mut self) -> [(&'static str, &mut bool); 6] {
        [
            ("runs", &mut self.runs),
            ("components", &mut self.components),
            ("chromatogram", &mut self.chromatogram),
            ("spectrum", &mut self.spectrum),
            ("detected_peaks", &mut self.detected_peaks),
            ("info", &mut self.info),
        ]
    }

    /// Each area with its View menu name and hover text, in menu order.
    pub fn toggles(&mut self) -> [(&mut bool, &'static str, &'static str); 6] {
        [
            (
                &mut self.runs,
                t("Runs", "Läufe"),
                t("The open runs, left", "Die offenen Läufe, links"),
            ),
            (
                &mut self.components,
                t("Component list", "Komponentenliste"),
                t(
                    "Every component of the active run with its library hit, left",
                    "Jede Komponente des aktiven Laufs mit ihrem Bibliothekstreffer, links",
                ),
            ),
            (
                &mut self.chromatogram,
                t("Chromatogram", "Chromatogramm"),
                t(
                    "TIC and SIC of the open runs, centre",
                    "TIC und SIC der offenen Läufe, Mitte",
                ),
            ),
            (
                &mut self.spectrum,
                t("Spectrum", "Spektrum"),
                t(
                    "Spectrum of the scan or component, below the chromatogram",
                    "Spektrum des Scans oder der Komponente, unter dem Chromatogramm",
                ),
            ),
            (
                &mut self.detected_peaks,
                t("Detected peaks", "Erkannte Peaks"),
                t(
                    "Ion traces of the selected component, beside the spectrum",
                    "Ionenspuren der gewählten Komponente, neben dem Spektrum",
                ),
            ),
            (
                &mut self.info,
                t("Component info", "Komponenteninfo"),
                t(
                    "Values, peaks and library hits of the selected component, right",
                    "Werte, Peaks und Bibliothekstreffer der gewählten Komponente, rechts",
                ),
            ),
        ]
    }
}

/// A resizable area at the side of the main window. It starts at `default` px but at most 30 % of
/// the width, where tool windows open (`ToolWindow`), and can be dragged to 40 %, so both sides
/// together leave the plots a fifth.
pub fn dock(panel: egui::Panel, ui: &egui::Ui, default: f32) -> egui::Panel {
    // Of the window, not of the room left: the second side panel starts as wide as the first.
    let w = ui.ctx().content_rect().width();
    panel
        .resizable(true)
        .default_size(default.min(w * 0.3))
        .min_size(120.0_f32.min(w * 0.3))
        .max_size(w * 0.4)
}

/// egui_plot draws the title of the y axis 4 px left of the plot, where the edge of a panel cuts it.
pub fn beside_title<R>(ui: &mut egui::Ui, plot: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let margin = egui::Margin {
        left: 4,
        ..Default::default()
    };
    (egui::Frame::NONE.inner_margin(margin))
        .show(ui, plot)
        .inner
}

/// Every plot of the app starts here, for its axis numbers. egui_plot fades numbers that stand close
/// together; these are either in full colour or left out. Its own y axis has a number at every power of
/// ten only, a single one in a low plot; this one also at 2 and 5 (`y_steps`).
pub fn plot<'a>(id: impl egui::AsIdSalt) -> Plot<'a> {
    // Room for a number: 40 px sideways (egui_plot's 60 leave a narrow plot without any; one that is wider
    // is left out there), and the height of its text.
    let (x, y) = (AxisHints::new_x(), AxisHints::new_y());
    let y = y.formatter(|m, _| crate::view::compact(m.value, m.step_size));
    Plot::new(id)
        .custom_x_axes(vec![x.label_spacing(40.0..=40.1)])
        .custom_y_axes(vec![y.label_spacing(15.0..=15.1)])
        .y_grid_spacer(egui_plot::uniform_grid_spacer(y_steps))
}

/// The smallest step of 1, 2 or 5 times a power of ten with 16 px or more, and the powers above it.
fn y_steps(grid: egui_plot::GridInput) -> [f64; 3] {
    // 8 px, the least distance of two grid lines.
    let least = 2.0 * grid.base_step_size.abs();
    let ten = 10_f64.powf(least.log10().ceil());
    let step = [0.2, 0.5]
        .map(|s| s * ten)
        .into_iter()
        .find(|s| *s >= least);
    [step.unwrap_or(ten), ten, 10.0 * ten]
}

/// Room the x axis takes below a plot: its numbers and its title.
pub const X_AXIS_PX: f32 = 38.0;

/// The first of `titles` that fits along a y axis `room` long; if none does, the last one cut short.
/// egui_plot draws a longer title over the controls above the plot.
pub fn fitting_title(ui: &egui::Ui, room: f32, titles: &[String]) -> String {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let fits = |s: &str| {
        let galley = (ui.painter()).layout_no_wrap(s.to_owned(), font.clone(), egui::Color32::GRAY);
        galley.size().x <= room
    };
    if let Some(t) = titles.iter().find(|t| fits(t)) {
        return t.clone();
    }
    let mut cut = titles.last().cloned().unwrap_or_default();
    while cut.pop().is_some() {
        let shown = format!("{}…", cut.trim_end());
        if fits(&shown) {
            return shown;
        }
    }
    cut
}

/// Height of a row whose tallest control is a button, a selectable name or a text field.
pub fn button_height(ui: &egui::Ui) -> f32 {
    let s = ui.spacing();
    let button = ui.text_style_height(&egui::TextStyle::Button) + 2.0 * s.button_padding.y;
    button.max(s.interact_size.y)
}

/// The longest list a screen reader gets in full. Every row in its tree costs time in every frame: these
/// take 4 ms as substances and some 12 ms as runs, which leaves 60 frames a second. Of a longer list it
/// gets the rows that are drawn.
const READER_ROWS: usize = 1000;

/// A scrolling list of `count` rows of `height` (without the spacing) that draws only those in view, the
/// one with the keyboard focus, which would lose it otherwise, and the two beside that one: there Tab
/// and Shift+Tab go next. The control that gets the focus scrolls into view, so the focus walks through
/// the whole list. Tables (`egui_extras`) do not do this: every cell of theirs takes the focus.
pub fn rows(
    area: egui::ScrollArea,
    ui: &mut egui::Ui,
    height: f32,
    count: usize,
    mut add: impl FnMut(&mut egui::Ui, usize),
) {
    let pitch = height + ui.spacing().item_spacing.y;
    let reader = count <= READER_ROWS && ui.ctx().has_accesskit_node(egui::accesskit_root_id());
    // The focused control if it is drawn already in this pass.
    let focus = |ui: &egui::Ui| {
        let id = ui.memory(|m| m.focused())?;
        let rect = (ui.ctx()).viewport(|v| v.this_pass.widgets.get(id).map(|w| w.rect));
        rect.map(|r| (id, r))
    };
    area.show_viewport(ui, |ui, view| {
        ui.set_height((pitch * count as f32 - ui.spacing().item_spacing.y).max(0.0));
        let list = ui.max_rect();
        let id = ui.scope_id().with("rows");
        let shown = match reader {
            true => 0..count,
            false => (view.min.y / pitch) as usize..count.min((view.max.y / pitch).ceil() as usize),
        };
        // The control in the list that had the focus, and its row.
        let had: Option<(egui::Id, usize)> = ui.data(|d| d.get_temp(id)).flatten();
        let near = had.map_or(0..0, |(_, row)| row.saturating_sub(1)..count.min(row + 2));
        let elsewhere = focus(ui).is_some();
        // From top to bottom, the order of Tab.
        for row in (near.clone().filter(|r| *r < shown.start))
            .chain(shown.clone())
            .chain(near.filter(|r| *r >= shown.end))
        {
            let top = list.top() + row as f32 * pitch;
            let rect = egui::Rect::from_x_y_ranges(list.x_range(), top..=top + height);
            // The same ids whichever rows are drawn.
            let row_ui = egui::UiBuilder::new().max_rect(rect).scope_id(id.with(row));
            let drawn = ui.scope_builder(row_ui, |ui| add(ui, row)).response.rect;
            debug_assert!(
                drawn.height() < height + 0.5,
                "{drawn:?}, not {height} high"
            );
        }
        let has = focus(ui).filter(|_| !elsewhere).map(|(id, rect)| {
            if had.is_none_or(|h| h.0 != id) {
                ui.scroll_to_rect(rect, None);
            }
            (id, ((rect.center().y - list.top()) / pitch) as usize)
        });
        ui.data_mut(|d| d.insert_temp(id, has));
    });
}

/// Whether a focused control takes the arrow keys: a text field moves its cursor with them, and from
/// every other one egui moves the focus to the neighbour. Only without focus (Escape gives it up) do
/// they step through scans and components.
pub fn arrows_taken(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused().is_some())
}

/// Where a tool window opens the first time; egui keeps where the user moves it later.
pub trait ToolWindow {
    /// Opens window `n` over the plots, right of the run list (a side panel, so at most 30 % of the
    /// width), each a step down and right so none opens on another. The starting `size` is capped to
    /// the room right of and below that spot (above the status bar), so egui does not push the window
    /// back over the list or the menu bar to keep it on screen.
    /// shortcut: a window whose content needs more than that room still grows over the list, as most
    /// do at 520 px; narrower content would fix it if small windows matter.
    /// A window without its own size passes egui's default `[340.0, 420.0]`: unset, egui guesses 600
    /// px wide.
    fn tool_window(self, ctx: &egui::Context, n: u8, size: [f32; 2]) -> Self;
}

impl ToolWindow for egui::Window<'_> {
    fn tool_window(self, ctx: &egui::Context, n: u8, [w, h]: [f32; 2]) -> Self {
        let (screen, step) = (ctx.content_rect(), 20.0 * f32::from(n));
        let x = screen.min.x + screen.width() * 0.3 + 16.0 + step;
        let y = screen.min.y + 40.0 + step;
        self.default_pos([x, y]).default_size([
            w.min(screen.max.x - x - 40.0),
            h.min(screen.max.y - y - 28.0),
        ])
    }
}

#[cfg(test)]
pub mod tests {
    use crate::*;
    use egui::accesskit::NodeId;
    use std::collections::{HashMap, HashSet};

    /// Containers hold other widgets on purpose; only the controls inside them must not overlap.
    const CONTAINERS: [&str; 6] = [
        "GenericContainer",
        "Pane",
        "Window",
        "Dialog",
        "Unknown",
        "Menu",
    ];

    /// The app with every window, dialog and panel open, each with something in it.
    fn app_with_every_window() -> App {
        let mut app = App::default();
        (
            app.ri.open,
            app.settings.open,
            app.batch.open,
            app.isotopes.open,
        ) = (true, true, true, true);
        (app.editor.open, app.view.info_open, app.about_open) = (true, true, true);
        app.updater = update::Updater::demo(true);
        app.tof = crate::tof_calibration::TofWindow::demo();
        (app.statistics.open, app.mid.open) = (true, true);
        app.export_all.open = true;
        let mut c = md_core::library::LibraryCompound::new("Phenylalanine 2TMS");
        (c.spectrum.masses, c.spectrum.values) = (vec![73.0, 218.0], vec![1000, 800]);
        app.editor.compounds = vec![c];
        app.editor.select(Some(0));
        // A run with an identified component selected, so the hit list shows.
        let mut run = results::tests::run();
        (run.name, run.component) = ("a_long_run_name_from_the_lab_01".into(), Some(0));
        run.analysis = settings::Analysis::new(app.settings.key());
        let settings = md_core::search::SearchSettings::default();
        app.runs.push(run);
        // Enough runs that the run list scrolls.
        for i in 0..80 {
            let mut more = results::tests::run();
            more.name = format!("run_{i:02}");
            // Analysed with the settings in use, so no background re-analysis runs (#200).
            more.analysis = settings::Analysis::new(app.settings.key());
            app.runs.push(more);
        }
        // Enough substances that the statistics table scrolls too.
        let compounds: Vec<_> = (0..40)
            .map(|i| md_core::library::LibraryCompound::new(&format!("Substance {i}")))
            .collect();
        let lib = Arc::new(identify::Library {
            path: "lib.mdlib".into(),
            name: "lib.mdlib".into(),
            prepared: md_core::search::PreparedLibrary::new(&compounds, &settings),
            compounds,
            settings,
        });
        let found = |rt_s| md_core::batch::RunResult {
            input: 0,
            path: format!("a_long_run_name_from_the_lab_{rt_s}.cdf").into(),
            found: (0..40)
                .map(|compound| md_core::batch::Found {
                    compound,
                    score: 0.9,
                    rt_s,
                    ions: [(73, 900.0 + compound as f64), (147, 400.0)]
                        .map(|(mass, integral)| md_core::batch::IonPeak {
                            mass,
                            integral,
                            quality: 0.1,
                            signal_to_noise: 10.0,
                        })
                        .into(),
                    rescanned: false,
                    rescued: Vec::new(),
                    alternatives: Vec::new(),
                })
                .collect(),
            ..Default::default()
        };
        // Two replicate groups, by the last digit of the file name, for the statistics table.
        app.batch.settings.replicates = r"_\d(\d)\.cdf$".into();
        app.batch.sample_table(
            "samples.txt",
            "CDF_FILE\tMEASUREMENT_DAY\tTIME_POINT\n7235eg08.cdf\t7235\t1\n",
        );
        app.statistics.compare("0", "1");
        app.batch
            .finished(lib, [60.0, 61.0, 70.0, 71.0].map(found).into());
        app
    }

    /// What AccessKit says about the drawn widgets.
    #[derive(Default)]
    struct Nodes {
        /// Role and label or value of each node.
        names: HashMap<NodeId, (String, String)>,
        /// (combo box, its label): egui draws a labelled combo box inside its label widget.
        combo_labels: HashSet<(NodeId, NodeId)>,
    }

    /// Draws `app` at `size` until windows and side panel widths settle (a side panel takes a few
    /// passes to grow to its content), and collects the AccessKit nodes.
    fn draw(app: &mut App, size: [f32; 2]) -> (egui::Context, Nodes) {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        app.open_editor_dialogs(&ctx);
        // A stale run starts a background analysis; one finishing between frames changes the
        // status line and other text late, so the frames would depend on timing (#200).
        let key = Some(app.settings.key());
        assert!(
            app.runs.iter().all(|r| r.analysis.key == key),
            "a run would be re-analysed in the background"
        );
        let mut nodes = Nodes::default();
        for _ in 0..8 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            out.textures_delta.clear();
            for (id, node) in
                (out.platform_output.accesskit_update.into_iter()).flat_map(|u| u.nodes)
            {
                let text = node.label().or(node.value()).unwrap_or_default().to_owned();
                nodes.names.insert(id, (format!("{:?}", node.role()), text));
                if node.role() == egui::accesskit::Role::ComboBox {
                    (nodes.combo_labels).extend(node.labelled_by().iter().map(|l| (id, *l)));
                }
            }
        }
        (ctx, nodes)
    }

    /// Controls of one layer cut off at the side; clipped by a scroll area vertically is fine (also
    /// out of view entirely), and so is cut off at the side above a horizontal scroll bar.
    fn cut_off(widgets: &[egui::WidgetRect], nodes: &Nodes) -> Vec<String> {
        let name = |w: &egui::WidgetRect| nodes.names.get(&w.id.accesskit_id());
        let bars: Vec<egui::Rect> = (widgets.iter())
            .filter(|w| name(w).is_some_and(|n| n.0 == "ScrollBar"))
            .map(|w| w.interact_rect)
            .filter(|r| r.width() > r.height())
            .collect();
        let mut found = Vec::new();
        for w in widgets {
            let r = (w.rect, w.interact_rect);
            let (left, right) = (r.1.min.x > r.0.min.x + 0.5, r.1.max.x < r.0.max.x - 0.5);
            // The clip edge is the edge of the scroll area, so it must meet the bar's end; on the
            // right a vertical bar may sit between them.
            let bar = egui::style::ScrollStyle::solid().allocated_width() + 1.0;
            let scrolls = |b: &egui::Rect| {
                b.min.y >= r.0.min.y
                    && (!left || (b.min.x - r.1.min.x).abs() <= 1.0)
                    && (!right || (b.max.x - r.1.max.x).abs() <= bar)
            };
            if let Some(n) = name(w)
                && !CONTAINERS.contains(&n.0.as_str())
                && w.rect.width() > 0.0
                // Scrolled out of view vertically: hidden, so not cut off.
                // shortcut: assumes a scroll area did the hiding, so a row unique to the hidden
                // part, or content hidden by a clip that does not scroll, goes unchecked; check
                // the clip owner if such content appears.
                && r.1.height() > 0.0
                && (left || right)
                && !bars.iter().any(scrolls)
            {
                found.push(format!("{n:?} {:?} is cut off at {:?}", r.0, r.1));
            }
        }
        found
    }

    /// Controls that reach past the screen edge where nothing scrolls them back: there the screen
    /// clips them, not a scroll area inside it (a window wider or taller than the screen).
    /// shortcut: a frameless scroll area right on the screen edge would count as the screen, and a
    /// window with its own `constrain_to` rect escapes the check; neither exists in the app yet.
    fn off_screen(widgets: &[egui::WidgetRect], nodes: &Nodes, screen: egui::Rect) -> Vec<String> {
        let mut found = Vec::new();
        for w in widgets {
            let (r, i) = (w.rect, w.interact_rect);
            let at_edge = |past: bool, clip: f32, edge: f32| past && (clip - edge).abs() <= 0.5;
            let off = at_edge(r.min.x < screen.min.x - 0.5, i.min.x, screen.min.x)
                || at_edge(r.max.x > screen.max.x + 0.5, i.max.x, screen.max.x)
                || at_edge(r.min.y < screen.min.y - 0.5, i.min.y, screen.min.y)
                || at_edge(r.max.y > screen.max.y + 0.5, i.max.y, screen.max.y);
            if let Some(n) = nodes.names.get(&w.id.accesskit_id())
                && !CONTAINERS.contains(&n.0.as_str())
                && off
            {
                found.push(format!("{n:?} {r:?} reaches past the screen"));
            }
        }
        found
    }

    /// Pairs of controls of one layer that cover each other, except a combo box and its own label.
    fn covered(widgets: &[egui::WidgetRect], nodes: &Nodes) -> Vec<String> {
        let controls: Vec<_> = (widgets.iter())
            .filter_map(|w| {
                let id = w.id.accesskit_id();
                Some((id, nodes.names.get(&id)?, w.interact_rect, w.rect))
            })
            .filter(|(_, (role, _), r, _)| !CONTAINERS.contains(&role.as_str()) && r.is_positive())
            .collect();
        let mut found = Vec::new();
        for (i, (ia, a, ra, fa)) in controls.iter().enumerate() {
            for (ib, b, rb, fb) in &controls[i + 1..] {
                let own_label = nodes.combo_labels.contains(&(*ia, *ib))
                    || nodes.combo_labels.contains(&(*ib, *ia));
                // A bar floats over the edge of the scroll area, so it lies over a row that the
                // area clips at that edge; that row is half hidden by design, not covered by mistake.
                let slack = egui::style::ScrollStyle::solid().allocated_width() + 1.0;
                let clipped = |bar: &(String, String),
                               r: &egui::Rect,
                               other: &egui::Rect,
                               full: &egui::Rect| {
                    bar.0 == "ScrollBar"
                        && ((r.width() > r.height()
                            && other.max.y < full.max.y - 0.5
                            && (other.max.y - r.min.y).abs() <= slack)
                            || (r.width() < r.height()
                                && other.max.x < full.max.x - 0.5
                                && (other.max.x - r.min.x).abs() <= slack))
                };
                let under_bar = clipped(a, ra, rb, fb) || clipped(b, rb, ra, fa);
                if !own_label && !under_bar && ra.shrink(0.5).intersects(rb.shrink(0.5)) {
                    found.push(format!("{a:?} {ra:?} overlaps {b:?} {rb:?}"));
                }
            }
        }
        found
    }

    /// Draws the app with every window open and returns each control that another one in the same
    /// layer covers, that is cut off at the side or that reaches past the screen.
    fn overlaps(size: [f32; 2]) -> Vec<String> {
        let mut app = app_with_every_window();
        let (ctx, nodes) = draw(&mut app, size);
        let shown = [
            "RI calibration",
            "Settings",
            "Batch quantification",
            "Natural isotopes",
            "Run info",
            "Library editor",
            "Add component to library",
            "Copy retention times",
            "Component list",
            "Detected peaks",
            "Biomarker statistics",
            "Substance 0",
            "Mass isotopomer distributions",
            "Library hits",
            "a_long_run_name_from_the_lab_60.cdf",
            "TIME_POINT",
        ];
        if crate::lang::de() {
            // The titles are German; at least the windows of `windows_open_beside_the_run_list_and_apart`.
            let windows = (nodes.names.values()).filter(|(role, _)| role == "Window");
            assert!(windows.count() >= 12, "German: windows not drawn");
        }
        // Data names are the same in both languages; window titles only in English.
        let data = [
            "Substance 0",
            "a_long_run_name_from_the_lab_60.cdf",
            "TIME_POINT",
        ];
        for title in (shown.into_iter()).filter(|t| !crate::lang::de() || data.contains(t)) {
            let drawn = nodes
                .names
                .values()
                .any(|(_, text)| text.starts_with(title));
            assert!(
                drawn,
                "{title} was not drawn; the test would check nothing there"
            );
        }
        let screen = ctx.content_rect();
        ctx.viewport(|v| {
            (v.prev_pass.widgets.layers())
                .flat_map(|(_, widgets)| {
                    [
                        cut_off(widgets, &nodes),
                        covered(widgets, &nodes),
                        off_screen(widgets, &nodes, screen),
                    ]
                })
                .flatten()
                .collect()
        })
    }

    /// Keyboard, mouse wheel and screen reader on what `draw` draws, in a window of its own.
    pub struct Keys<'a> {
        pub ctx: egui::Context,
        size: egui::Vec2,
        zoom: f32,
        time: f64,
        draw: Box<dyn FnMut(&mut egui::Ui) + 'a>,
        /// The labels a screen reader gets.
        pub read: HashSet<String>,
        names: HashMap<NodeId, String>,
    }

    impl<'a> Keys<'a> {
        /// `size` in pixels. With a screen reader, which also tells the names of the controls.
        pub fn new(size: [f32; 2], zoom: f32, draw: impl FnMut(&mut egui::Ui) + 'a) -> Self {
            let ctx = egui::Context::default();
            style::apply(&ctx);
            ctx.enable_accesskit();
            let mut keys = Self {
                ctx,
                size: egui::Vec2::from(size) / zoom,
                zoom,
                time: 0.0,
                draw: Box::new(draw),
                read: HashSet::new(),
                names: HashMap::new(),
            };
            keys.frames(vec![]);
            keys
        }

        /// A frame with `events` and some more, until the list has scrolled.
        fn frames(&mut self, mut events: Vec<egui::Event>) {
            for _ in 0..6 {
                self.time += 0.1;
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                    time: Some(self.time),
                    events: std::mem::take(&mut events),
                    ..Default::default()
                };
                (input.viewports.entry(egui::ViewportId::ROOT).or_default())
                    .native_pixels_per_point = Some(self.zoom);
                let mut out = self.ctx.run_ui(input, &mut self.draw);
                out.textures_delta.clear();
                let update = out.platform_output.accesskit_update;
                self.names = (update.into_iter().flat_map(|u| u.nodes))
                    .filter_map(|(id, n)| Some((id, n.label().or(n.value())?.to_owned())))
                    .collect();
                self.read = self.names.values().cloned().collect();
            }
        }

        fn focused(&self) -> Option<String> {
            let id = self.ctx.memory(|m| m.focused())?;
            Some((self.names.get(&id.accesskit_id()).cloned()).unwrap_or_default())
        }

        /// The control or text with this name, all of it and what of it is in view.
        pub fn rects(&self, name: &str) -> [egui::Rect; 2] {
            let named = |id: egui::Id| {
                self.names
                    .get(&id.accesskit_id())
                    .is_some_and(|n| n == name)
            };
            let found = self.ctx.viewport(|v| {
                (v.prev_pass.widgets.layers().flat_map(|(_, ws)| ws))
                    .find(|w| named(w.id))
                    .map(|w| [w.rect, w.interact_rect])
            });
            found.unwrap_or_else(|| panic!("{name} is not drawn"))
        }

        /// Moves the mouse to the control and returns how often its name is shown then.
        pub fn hover(&mut self, name: &str) -> usize {
            let at = self.rects(name)[1].center();
            self.frames(vec![egui::Event::PointerMoved(at)]);
            self.frames(vec![]);
            self.names.values().filter(|n| n.contains(name)).count()
        }

        fn wheel(&mut self, y: f32) {
            self.frames(vec![
                egui::Event::PointerMoved(egui::pos2(20.0, self.size.y / 2.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, y),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }

        /// The controls `n` Tabs come to, each of which is in view then.
        pub fn tab(&mut self, n: usize, modifiers: egui::Modifiers) -> Vec<String> {
            let press = |pressed| egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            (0..n)
                .map(|i| {
                    self.frames(vec![press(true), press(false)]);
                    let name = self.focused();
                    let name = name.unwrap_or_else(|| panic!("no focus after {i} tabs"));
                    let id = self.ctx.memory(|m| m.focused()).unwrap();
                    let w = (self.ctx).viewport(|v| v.prev_pass.widgets.get(id).copied());
                    let (all, seen) = w.map(|w| (w.rect, w.interact_rect)).expect("drawn");
                    let hidden = all.height() - seen.height();
                    assert!(hidden < 1.0, "tab {i}, {name}: {seen:?} of {all:?}");
                    name
                })
                .collect()
        }
    }

    const TAB: egui::Modifiers = egui::Modifiers::NONE;
    const BACK: egui::Modifiers = egui::Modifiers::SHIFT;

    /// Runs `test` on a list of `count` rows between two other buttons. A row has two buttons, "3a" and
    /// "3b"; some ten rows fit. The other argument has the rows of the last frame.
    fn with_list(count: usize, test: impl FnOnce(Keys, &std::cell::RefCell<Vec<usize>>)) {
        let drawn = std::cell::RefCell::new(Vec::new());
        let [before, after] = ["before", "after"];
        let keys = Keys::new([300.0, 300.0], 1.0, |ui| {
            drawn.borrow_mut().clear();
            let _ = ui.button(before);
            let area = egui::ScrollArea::vertical().max_height(220.0);
            let height = layout::button_height(ui);
            layout::rows(area, ui, height, count, |ui, row| {
                drawn.borrow_mut().push(row);
                ui.horizontal(|ui| ["a", "b"].map(|x| ui.button(format!("{row}{x}"))));
            });
            let _ = ui.button(after);
        });
        test(keys, &drawn);
    }

    /// The buttons of `rows`, in the order of Tab.
    fn buttons(rows: std::ops::Range<usize>) -> Vec<String> {
        rows.flat_map(|r| [format!("{r}a"), format!("{r}b")])
            .collect()
    }

    /// Longer than a screen reader gets in full, so only the rows that are needed are drawn.
    const LONG: usize = layout::READER_ROWS + 1;

    #[test]
    fn tab_walks_through_a_list() {
        with_list(40, |mut keys, _| {
            let all = [vec!["before".into()], buttons(0..40), vec!["after".into()]].concat();
            assert_eq!(keys.tab(82, TAB), all);
            let mut back = keys.tab(81, BACK);
            back.reverse();
            assert_eq!(back, all[..81]);
        });
    }

    #[test]
    fn a_long_list_draws_few_rows() {
        for count in [LONG, 250_000] {
            with_list(count, |mut keys, drawn| {
                let most = drawn.borrow().len();
                assert!((9..13).contains(&most), "{most} rows");
                assert_eq!(keys.tab(61, TAB)[1..], buttons(0..30));
                assert!(drawn.borrow().len() <= most + 2, "{drawn:?}");
                // To the last row, where the one with the focus is far off.
                keys.wheel(-1e7);
                assert_eq!(drawn.borrow()[..3], [28, 29, 30]);
                assert_eq!(drawn.borrow().last(), Some(&(count - 1)));
                assert!(drawn.borrow().len() <= most + 3, "{drawn:?}");
            });
        }
    }

    /// Tab starts where the user has scrolled to, from above as from below.
    #[test]
    fn tab_enters_a_scrolled_list_where_it_is() {
        with_list(LONG, |mut keys, drawn| {
            keys.wheel(-1000.0);
            let there = drawn.borrow().clone();
            let first = there[0];
            assert!(first > 30, "{there:?}");
            // The focus on a control outside does not move the list.
            assert_eq!(keys.tab(1, TAB), ["before"]);
            assert_eq!(*drawn.borrow(), there);
            assert_eq!(keys.tab(4, TAB), buttons(first..first + 2));
            let mut back = keys.tab(9, BACK);
            back.reverse();
            assert_eq!(back, buttons(first - 3..first + 2)[..9]);
        });
        with_list(LONG, |mut keys, drawn| {
            assert_eq!(keys.tab(1, BACK), ["after"]);
            keys.wheel(-1000.0);
            let last = *drawn.borrow().last().unwrap();
            assert!((40..70).contains(&last), "{drawn:?}");
            let mut back = keys.tab(6, BACK);
            back.reverse();
            assert_eq!(back, buttons(last - 2..last + 1));
            assert_eq!(keys.tab(9, TAB), buttons(last - 2..last + 3)[1..]);
        });
    }

    /// The focus stays with its row while the list scrolls away from it, and goes on from there.
    #[test]
    fn a_row_keeps_the_focus_out_of_view() {
        with_list(LONG, |mut keys, drawn| {
            keys.tab(6, TAB);
            keys.wheel(-1000.0);
            assert_eq!(keys.focused().as_deref(), Some("2a"));
            assert_eq!(drawn.borrow()[..3], [1, 2, 3]);
            assert!(drawn.borrow()[3] > 30, "scrolled back: {drawn:?}");
            assert_eq!(keys.tab(3, TAB), ["2b", "3a", "3b"]);
            keys.wheel(-1000.0);
            assert_eq!(keys.tab(3, BACK), ["3a", "2b", "2a"]);
        });
        with_list(LONG, |mut keys, drawn| {
            keys.wheel(-3e4);
            keys.tab(2, BACK);
            let last = LONG - 1;
            assert_eq!(keys.focused(), Some(format!("{last}b")));
            keys.wheel(3e4);
            assert_eq!(drawn.borrow()[0], 0);
            assert_eq!(drawn.borrow().iter().rev().take(2).min(), Some(&(last - 1)));
            let mut back = keys.tab(3, BACK);
            back.reverse();
            assert_eq!(back, buttons(last - 1..last + 1)[..3]);
        });
    }

    #[test]
    fn a_screen_reader_gets_a_list_of_usual_length_in_full() {
        let read = |count, rows| {
            with_list(count, |keys, drawn| {
                assert_eq!(drawn.borrow().len(), rows, "of {count}");
                let there = buttons(0..count)
                    .into_iter()
                    .filter(|b| keys.read.contains(b));
                assert_eq!(there.count(), 2 * rows, "of {count}");
            });
        };
        read(layout::READER_ROWS, layout::READER_ROWS);
        read(LONG, 10);
    }

    #[test]
    fn an_axis_title_fits_its_plot() {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let titles = ["Intensity — 7235eg04".to_owned(), "Intensity".to_owned()];
        let mut out = ctx.run_ui(Default::default(), |ui| {
            assert_eq!(layout::fitting_title(ui, 400.0, &titles), titles[0]);
            assert_eq!(layout::fitting_title(ui, 80.0, &titles), titles[1]);
            let cut = layout::fitting_title(ui, 40.0, &titles);
            assert!(cut.starts_with("Int") && cut.ends_with('…'), "{cut}");
            assert_eq!(layout::fitting_title(ui, 0.0, &titles), "");
        });
        out.textures_delta.clear();
    }

    /// The numbers a plot of `size` draws beside a line over 3.6 min from 0 to `top`, left of it (the y
    /// axis) and below it, each with its colour.
    fn axis_texts(
        ctx: &egui::Context,
        size: egui::Vec2,
        top: f64,
    ) -> [Vec<(String, egui::Color32)>; 2] {
        let mut area = egui::Rect::NOTHING;
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let line = egui_plot::Line::new("line", vec![[0.0, 0.0], [3.6, top]]);
                let plot = layout::plot("plot").width(size.x).height(size.y);
                area = plot.show(ui, |p| p.line(line)).response.rect;
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let mut found = [Vec::new(), Vec::new()];
        for shape in shapes {
            if let egui::Shape::Text(t) = shape.shape {
                let at = usize::from(t.pos.y >= area.max.y);
                let color = t.galley.job.sections[0].format.color;
                found[at].push((t.galley.text().to_owned(), color));
            }
        }
        found
    }

    /// egui_plot fades the numbers of its axes to under 4.5:1 and leaves a small plot with one or none.
    #[test]
    fn axis_numbers_are_readable_and_a_small_plot_has_two() {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let ctx = egui::Context::default();
            style::apply(&ctx);
            ctx.set_theme(theme);
            let text = ctx.style_of(theme).visuals.text_color();
            for height in (90..500).step_by(7) {
                for top in [1.0, 1.3, 1.9, 2.4, 3.6, 5.1, 7.7, 9.9].map(|t| t * 1e6) {
                    let size = egui::vec2(150.0 + height as f32, height as f32);
                    let [y, x] = axis_texts(&ctx, size, top);
                    let at = format!("{height} px, 0 to {top}: {y:?} {x:?}");
                    assert!(y.len() >= 2 && x.len() >= 2, "{at}");
                    assert!(y.iter().chain(&x).all(|t| t.1 == text), "{at}");
                    let names: HashSet<_> = y.iter().map(|t| &t.0).collect();
                    assert_eq!(names.len(), y.len(), "{at}");
                }
            }
        }
    }

    #[test]
    fn windows_open_beside_the_run_list_and_apart() {
        for size in [[1200.0, 800.0], [1000.0, 700.0], [800.0, 600.0]] {
            let mut app = app_with_every_window();
            let (ctx, nodes) = draw(&mut app, size);
            // The right edge of the left panel: where its run names are clipped.
            let list = ctx.viewport(|v| {
                (v.prev_pass.widgets.layers())
                    .flat_map(|(_, ws)| ws)
                    .filter(|w| {
                        (nodes.names.get(&w.id.accesskit_id())).is_some_and(|n| n.1 == "run_00")
                    })
                    .map(|w| w.interact_rect.max.x)
                    .fold(0.0, f32::max)
            });
            assert!(list > 0.0, "{size:?}: no run list");
            let windows: Vec<egui::Rect> = ctx.memory(|m| {
                (m.layer_ids().filter(|l| l.order == egui::Order::Middle))
                    .filter_map(|l| m.area_rect(l.id))
                    .collect()
            });
            assert!(
                windows.len() >= 12,
                "{size:?}: only {} windows",
                windows.len()
            );
            let over_list: Vec<_> = windows.iter().filter(|w| w.min.x < list).collect();
            assert!(
                over_list.is_empty(),
                "{size:?}: cover the run list (to {list}): {over_list:?}"
            );
            for (i, w) in windows.iter().enumerate() {
                assert!(
                    !windows[..i].iter().any(|o| o.min == w.min),
                    "{size:?}: two windows open at {:?}",
                    w.min
                );
            }
        }
    }

    #[test]
    fn no_control_covers_another() {
        for size in [[1200.0, 800.0], [800.0, 600.0], [520.0, 700.0]] {
            let found = overlaps(size);
            assert!(found.is_empty(), "{size:?}:\n{}", found.join("\n"));
        }
    }

    /// German texts are longer (S8, #257); they must fit as well.
    #[test]
    fn no_control_covers_another_in_german() {
        crate::lang::set(crate::lang::Lang::De);
        for size in [[1200.0, 800.0], [800.0, 600.0], [520.0, 700.0]] {
            let found = overlaps(size);
            assert!(found.is_empty(), "{size:?}:\n{}", found.join("\n"));
        }
    }

    /// The statistics table has more rows than fit and is wider than its window: dragging the
    /// vertical scroll bar at the window's right edge must scroll the rows.
    #[test]
    fn the_statistics_table_scrolls_by_its_bar() {
        let size = [1280.0, 800.0];
        let mut app = app_with_every_window();
        // Its dialog takes every click while it is open.
        app.updater = update::Updater::default();
        let (ctx, nodes) = draw(&mut app, size);
        // Once the table exists, close the other windows: they sit on top of the bar and take
        // the mouse.
        (
            app.ri.open,
            app.settings.open,
            app.batch.open,
            app.isotopes.open,
        ) = (false, false, false, false);
        (app.editor.open, app.view.info_open, app.mid.open) = (false, false, false);
        app.tof.open = false;
        let mut frame = eframe::Frame::_new_kittest();
        let mut step = |app: &mut App, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            out.textures_delta.clear();
        };
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        let named = |w: &egui::WidgetRect, text: &str| {
            (nodes.names.get(&w.id.accesskit_id())).is_some_and(|n| n.1 == text)
        };
        let rows_drawn = |ctx: &egui::Context| {
            ctx.viewport(|v| {
                (v.prev_pass.widgets.layers())
                    .flat_map(|(_, ws)| ws)
                    .any(|w| named(w, "Substance 0") && w.interact_rect.is_positive())
            })
        };
        // The bar is the tall thin scroll bar in the window with the title.
        let bar = ctx
            .viewport(|v| {
                let (_, widgets) = (v.prev_pass.widgets.layers())
                    .find(|(_, ws)| ws.iter().any(|w| named(w, "Biomarker statistics")))
                    .unwrap();
                let bars = widgets.iter().filter(|w| {
                    (nodes.names.get(&w.id.accesskit_id())).is_some_and(|n| n.0 == "ScrollBar")
                });
                bars.map(|w| w.interact_rect)
                    .find(|r| r.width() < r.height() && r.is_positive())
            })
            .expect("no vertical scroll bar in the statistics window");
        assert!(rows_drawn(&ctx), "the first row is not shown to begin with");
        let (from, to) = (
            bar.center_top() + egui::vec2(0.0, 10.0),
            bar.center_bottom(),
        );
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        step(&mut app, vec![egui::Event::PointerMoved(from)]);
        step(&mut app, vec![button(from, true)]);
        // The drag needs several moves before egui counts it as one.
        for k in 1..=8 {
            let y = from.y + (to.y - from.y) * k as f32 / 8.0;
            step(
                &mut app,
                vec![egui::Event::PointerMoved(egui::pos2(from.x, y))],
            );
        }
        step(&mut app, vec![button(to, false)]);
        step(&mut app, vec![]);
        assert!(
            !rows_drawn(&ctx),
            "dragging the bar did not scroll the table"
        );
    }
}
