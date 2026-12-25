//! Left panel: the open runs with visibility, colour, selection and close buttons, and the component
//! list of the active run below them.

use eframe::egui;

use crate::lang::t;
use crate::{App, color, layout};

impl App {
    pub fn left_panel(&mut self, ui: &mut egui::Ui) {
        let p = self.panels;
        if self.runs.is_empty() || !(p.runs || p.components) {
            return;
        }
        layout::dock(egui::Panel::left("left"), ui, 300.0).show(ui, |ui| {
            if p.runs && p.components {
                let h = ui.available_height();
                // Few runs take the room they need, more get a share of the height that can be dragged.
                // Not one panel for both: it would stay as small as it was for the first run.
                let s = ui.spacing();
                let title = ui.text_style_height(&egui::TextStyle::Body) + s.item_spacing.y;
                let bar = s.scroll.allocated_width();
                let all = title
                    + self.runs.len() as f32 * (layout::button_height(ui) + s.item_spacing.y)
                    + bar;
                let panel = match all + 6.0 <= h * 0.3 {
                    true => egui::Panel::top("few runs").exact_size(all + 6.0),
                    false => egui::Panel::top("runs")
                        .resizable(true)
                        .default_size(h * 0.3)
                        .size_range(60.0_f32.min(h * 0.3)..=h * 0.7),
                };
                let frame = egui::Frame::NONE.inner_margin(egui::Margin {
                    bottom: 6,
                    ..Default::default()
                });
                panel.frame(frame).show(ui, |ui| self.run_list(ui));
                // The splitter's grab zone reaches 3 px into the list below.
                ui.add_space(6.0);
            } else if p.runs {
                self.run_list(ui);
            }
            if p.components {
                let cal = (self.runs.get(self.active)).and_then(|r| self.ri.for_run(r).cloned());
                let cutoff = self.settings.applied().ls_cutoff;
                (self.results).panel(ui, self.runs.get_mut(self.active), cal.as_ref(), cutoff);
            }
        });
    }

    fn run_list(&mut self, ui: &mut egui::Ui) {
        ui.strong(t("Runs", "Läufe"));
        let area = (egui::ScrollArea::both().id_salt("run list")).auto_shrink([false, false]);
        layout::rows(
            area,
            ui,
            layout::button_height(ui),
            self.runs.len(),
            |ui, rows| {
                self.run_rows(ui, rows);
            },
        );
    }

    fn run_rows(&mut self, ui: &mut egui::Ui, rows: std::ops::Range<usize>) {
        let mut close = None;
        for (i, run) in (self.runs.iter_mut().enumerate())
            .skip(rows.start)
            .take(rows.len())
        {
            ui.horizontal(|ui| {
                let visible = ui
                    .checkbox(&mut run.visible, "")
                    .on_hover_text(t("Show in plots", "In den Plots zeigen"));
                ui.colored_label(color(i), "■");
                let name = ui
                    .selectable_label(i == self.active, &run.name)
                    .on_hover_text(run.path.display().to_string());
                if name.clicked() {
                    self.active = i;
                }
                visible.labelled_by(name.id);
                // At the row end, away from the name, so selecting a run never closes one.
                if ui
                    .small_button("×")
                    .on_hover_text(t("Close", "Schließen"))
                    .clicked()
                {
                    close = Some(i);
                }
            });
        }
        if let Some(i) = close {
            self.runs.remove(i);
            if self.active > i || self.active >= self.runs.len() {
                self.active = self.active.saturating_sub(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// The left panel with 40 runs, of which some ten are in view.
    struct Panel {
        ctx: egui::Context,
        app: App,
        time: f64,
        /// Label by control, from AccessKit.
        names: HashMap<egui::accesskit::NodeId, String>,
    }

    impl Panel {
        fn new(accesskit: bool) -> Self {
            let mut app = App::default();
            for i in 0..40 {
                let mut run = crate::results::tests::run();
                run.name = format!("run_{i:02}");
                app.runs.push(run);
            }
            let ctx = egui::Context::default();
            crate::style::apply(&ctx);
            if accesskit {
                ctx.enable_accesskit();
            }
            let mut panel = Self {
                ctx,
                app,
                time: 0.0,
                names: HashMap::new(),
            };
            panel.frames(vec![]);
            panel
        }

        /// A frame with `events` and some more, until the list has scrolled.
        fn frames(&mut self, mut events: Vec<egui::Event>) {
            for _ in 0..6 {
                self.time += 0.1;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    time: Some(self.time),
                    events: std::mem::take(&mut events),
                    ..Default::default()
                };
                let mut out = self.ctx.run_ui(input, |ui| self.app.left_panel(ui));
                out.textures_delta.clear();
                let update = out.platform_output.accesskit_update;
                self.names = (update.into_iter().flat_map(|u| u.nodes))
                    .filter_map(|(id, n)| Some((id, n.label().or(n.value())?.to_owned())))
                    .collect();
            }
        }

        fn key(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
            let press = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            self.frames(vec![press(true), press(false)]);
        }

        /// The controls `n` Tabs come to, each of which is in view then.
        fn tab(&mut self, n: usize, modifiers: egui::Modifiers) -> Vec<egui::Id> {
            (0..n)
                .map(|i| {
                    self.key(egui::Key::Tab, modifiers);
                    let id = self.ctx.memory(|m| m.focused());
                    let id = id.unwrap_or_else(|| panic!("no focus after {i} tabs"));
                    let w = (self.ctx).viewport(|v| v.prev_pass.widgets.get(id).copied());
                    let w = w.expect("the focused control is drawn");
                    let hidden = w.rect.height() - w.interact_rect.height();
                    assert!(
                        hidden < 1.0,
                        "tab {i}: {:?} of {:?}",
                        w.interact_rect,
                        w.rect
                    );
                    id
                })
                .collect()
        }

        fn rows_drawn(&self) -> usize {
            // Three controls a row, all of one of the two scroll areas of the panel.
            self.ctx.viewport(|v| {
                (v.prev_pass.widgets.layers())
                    .flat_map(|(_, w)| w)
                    .filter(|w| w.sense.is_focusable() && w.rect.height() > 0.0)
                    .count()
                    / 3
            })
        }
    }

    /// Every run is within reach of Tab, Shift+Tab and a screen reader, also those out of view.
    #[test]
    fn every_run_takes_the_focus_and_scrolls_into_view() {
        let mut read = Panel::new(true);
        let runs = |p: &Panel| p.names.values().filter(|n| n.starts_with("run_")).count();
        assert_eq!(runs(&read), 40, "in the tree of the screen reader");
        // Three controls a run, then those of the component list.
        let there = read.tab(122, egui::Modifiers::NONE);
        let mut names: Vec<String> = (there.iter())
            .filter_map(|id| read.names.get(&id.accesskit_id()).cloned())
            .filter(|n| n.starts_with("run_"))
            .collect();
        names.dedup();
        let all: Vec<String> = (0..40).map(|i| format!("run_{i:02}")).collect();
        assert_eq!(names, all);

        // The same without a screen reader, when only the rows in view are drawn at first.
        let mut plain = Panel::new(false);
        assert!(plain.rows_drawn() < 30, "{} rows", plain.rows_drawn());
        assert_eq!(plain.tab(122, egui::Modifiers::NONE), there);
        let mut back = plain.tab(121, egui::Modifiers::SHIFT);
        back.reverse();
        assert_eq!(back, there[..121]);

        // The focus stays with its row while the list scrolls away from it, and the keys work.
        assert!(plain.app.runs[0].visible);
        plain.frames(vec![
            egui::Event::PointerMoved(egui::pos2(100.0, 80.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -500.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        assert_eq!(plain.ctx.memory(|m| m.focused()), Some(there[0]));
        plain.key(egui::Key::Space, egui::Modifiers::NONE);
        assert!(!plain.app.runs[0].visible);
        plain.key(egui::Key::Escape, egui::Modifiers::NONE);
        plain.frames(vec![]);
        assert!(plain.rows_drawn() < 30, "{} rows", plain.rows_drawn());
    }
}
