//! App-wide look that egui's defaults do not give us.

use eframe::egui;

/// egui's Ubuntu font has no arrows or squares (`→`, `←`, `■`); the bundled Hack font has them, so it
/// backs up the proportional text instead of drawing boxes. Scroll bars take their own room instead
/// of floating over the controls, and window content starts past the corner resize grips.
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.window_margin =
            egui::Margin::same(s.interaction.resize_grab_radius_corner.ceil() as i8);
    });
    let mut fonts = egui::FontDefinitions::default();
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.push("Hack".into());
    }
    ctx.set_fonts(fonts);
}

/// Cell padding of the app's `TableBuilder`s. egui_extras 0.38 pads cells by `TableStyle::cell_margin`
/// (4 by 2) and puts the outer margins inside the table; before that cells were spaced by
/// `item_spacing` (8 by 3) with the first and last cell flush. These values keep that layout, together
/// with `edge_margin(false)`.
pub const TABLE_CELL_MARGIN: egui::Margin = egui::Margin {
    left: 4,
    right: 4,
    top: 1,
    bottom: 2,
};

/// Single-line text field with the text at the top, as before egui 0.38 (which centres it).
pub fn line_edit(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).align(egui::Align2::LEFT_TOP)
}
