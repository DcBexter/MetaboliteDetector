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
        let height = layout::button_height(ui);
        let mut close = None;
        layout::rows(area, ui, height, self.runs.len(), |ui, i| {
            let run = &mut self.runs[i];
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
        });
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
    use crate::layout::tests::Keys;

    /// Every run is within reach of Tab and a screen reader, also those out of view and with a name
    /// longer than the panel is wide; the names scroll sideways.
    #[test]
    fn every_run_is_in_reach() {
        for zoom in [1.0, 1.5] {
            let mut app = App::default();
            for i in 0..40 {
                let mut run = crate::results::tests::run();
                run.name = format!("run_{i:02}_{}", "long name ".repeat(i % 3 * 20));
                app.runs.push(run);
            }
            let names: Vec<String> = app.runs.iter().map(|r| r.name.clone()).collect();
            let mut keys = Keys::new([260.0, 600.0], zoom, |ui| app.left_panel(ui));
            assert!(names.iter().all(|n| keys.read.contains(n)));
            // Three controls a run.
            let mut there = keys.tab(120, egui::Modifiers::NONE);
            there.retain(|n| n.starts_with("run_"));
            there.dedup();
            assert_eq!(there, names);
        }
    }
}
