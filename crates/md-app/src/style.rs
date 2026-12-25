//! App-wide look that egui's defaults do not give us.

use eframe::egui;
use egui::theme::{DefaultStyle, StyleProvider};
use egui::widget_style::{CheckboxStyle, StyleArgs, TextEditStyle};
use egui::{Color32, Stroke, Visuals};

/// Score colours for dark or light surfaces: above 0.9, above 0.7, the rest (old 3.3 bands).
/// Each reads at 4.5:1 or better on panels, plots and buttons of its theme (`colours_are_readable`).
pub fn score_color(score: f64, dark: bool) -> Color32 {
    let [high, mid, low] = match dark {
        true => [(50, 180, 50), (220, 140, 0), (255, 105, 105)],
        false => [(0, 115, 0), (152, 82, 0), (190, 30, 30)],
    };
    let (r, g, b) = match score {
        s if s > 0.9 => high,
        s if s > 0.7 => mid,
        _ => low,
    };
    Color32::from_rgb(r, g, b)
}

/// egui's greys and signal colours where they fall short of 4.5:1 for text or 3:1 for controls.
fn readable(v: &mut Visuals) {
    let gray = Color32::from_gray;
    if v.dark_mode {
        // Body text goes up with the weak text, so hints still read as the quieter of the two.
        v.widgets.noninteractive.fg_stroke.color = gray(180);
        v.weak_text_color = Some(gray(155));
        v.error_fg_color = Color32::from_rgb(255, 96, 96);
        v.table.hovered_row_fill = Some(gray(40));
    } else {
        v.weak_text_color = Some(gray(100));
        v.warn_fg_color = Color32::from_rgb(170, 80, 0);
        v.error_fg_color = Color32::from_rgb(200, 0, 0);
        v.hyperlink_color = Color32::from_rgb(0, 98, 185);
        v.table.hovered_row_fill = Some(gray(235));
    }
    // Slider rails, scroll bar handles and the outline of check boxes, radio buttons and text fields.
    v.widgets.inactive.bg_fill = gray(if v.dark_mode { 105 } else { 140 });
}

/// egui draws a check box as a faint grey square and a text field without an outline. Here both are a
/// field with an outline, so they are seen and an empty box does not look filled.
struct OutlinedBox;

impl StyleProvider<CheckboxStyle> for OutlinedBox {
    fn style(&mut self, args: &StyleArgs<'_>) -> CheckboxStyle {
        let mut s: CheckboxStyle = DefaultStyle.style(args);
        let v = &args.style.visuals;
        s.checkbox_frame.fill = v.extreme_bg_color;
        if s.checkbox_frame.stroke.is_empty() {
            s.checkbox_frame.stroke = box_outline(v);
        }
        s
    }
}

impl StyleProvider<TextEditStyle> for OutlinedBox {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        let mut s: TextEditStyle = DefaultStyle.style(args);
        let frame = &mut s.atom_layout.frame;
        // Focus and the mouse bring their own outline; a read-only text has neither fill nor outline.
        if frame.stroke.is_empty() && frame.fill != Color32::TRANSPARENT {
            let outline = box_outline(&args.style.visuals);
            *frame = frame.apply_stroke_and_expansion_without_layout_shift(outline, 0.0);
        }
        s
    }
}

fn box_outline(v: &Visuals) -> Stroke {
    Stroke::new(1.0, v.widgets.inactive.bg_fill)
}

/// `Ui::radio_value` with the look of the check boxes.
pub fn radio_value<T: PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    value: T,
    label: &str,
) -> egui::Response {
    let before = ui.visuals().widgets.inactive;
    let v = ui.visuals_mut();
    v.widgets.inactive.bg_stroke = box_outline(v);
    v.widgets.inactive.bg_fill = v.extreme_bg_color;
    let response = ui.radio_value(current, value, label);
    ui.visuals_mut().widgets.inactive = before;
    response
}

/// egui's Ubuntu font has no arrows or squares (`→`, `←`, `■`); the bundled Hack font has them, so it
/// backs up the proportional text instead of drawing boxes. Scroll bars take their own room instead
/// of floating over the controls, and window content starts past the corner resize grips.
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.window_margin =
            egui::Margin::same(s.interaction.resize_grab_radius_corner.ceil() as i8);
        // Plot names and peak labels take the small style; egui's 9 px are too small to read.
        if let Some(small) = s.text_styles.get_mut(&egui::TextStyle::Small) {
            small.size = 13.0;
        }
        readable(&mut s.visuals);
    });
    ctx.replace_widget_theme::<CheckboxStyle>(OutlinedBox);
    ctx.replace_widget_theme::<TextEditStyle>(OutlinedBox);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast of `fg` on `bg`.
    fn contrast(fg: Color32, bg: Color32) -> f32 {
        let lum = |c: Color32| {
            let [r, g, b, _] = egui::Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (lum(fg), lum(bg));
        a.max(b) / a.min(b)
    }

    /// Text reads at 4.5:1 and controls stand out at 3:1 in both themes (WCAG AA).
    #[test]
    fn colours_are_readable() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut bad = Vec::new();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(theme);
            let v = &style.visuals;
            let dark = v.dark_mode;
            let mut check = |what: &str, fg: Color32, bgs: &[(&str, Color32)], least: f32| {
                for (on, bg) in bgs {
                    let c = contrast(fg, *bg);
                    if c < least {
                        bad.push(format!("{theme:?}: {what} on {on}: {c:.2} < {least}"));
                    }
                }
            };
            let stripe = v.panel_fill.blend(v.faint_bg_color);
            let button = ("button", v.widgets.inactive.weak_bg_fill);
            let surfaces = [
                ("panel", v.panel_fill),
                ("window", v.window_fill),
                ("plot or field", v.extreme_bg_color),
                ("striped row", stripe),
                ("hovered row", v.table_hovered_row_fill()),
            ];
            check("text", v.text_color(), &surfaces, 4.5);
            check("weak text", v.weak_text_color(), &surfaces, 4.5);
            check("weak text", v.weak_text_color(), &[button], 4.5);
            check("strong text", v.strong_text_color(), &surfaces, 4.5);
            check("warning", v.warn_fg_color, &surfaces, 4.5);
            check("error", v.error_fg_color, &surfaces, 4.5);
            check("link", v.hyperlink_color, &surfaces, 4.5);
            let selected = [("selection", v.selection.bg_fill)];
            check("selected text", v.selection.stroke.color, &selected, 4.5);
            check(
                "button text",
                v.widgets.inactive.text_color(),
                &[button],
                4.5,
            );
            for score in [0.5, 0.8, 0.95] {
                let (what, color) = (format!("score {score}"), score_color(score, dark));
                check(&what, color, &surfaces, 4.5);
                check(&what, color, &[button], 4.5);
            }
            check(
                "check box or text field",
                box_outline(v).color,
                &surfaces[..2],
                3.0,
            );
            let mark = v.widgets.inactive.fg_stroke.color;
            check(
                "check mark",
                mark,
                &[("check box", v.extreme_bg_color)],
                3.0,
            );
            // Keyboard focus outlines a control in this colour.
            let focus = v.widgets.active.bg_stroke.color;
            check("focus outline", focus, &surfaces[..2], 3.0);
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
