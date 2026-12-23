//! Shows release notes, the simple Markdown of `CHANGELOG.md`, in a small scrolling box.

use eframe::egui::{self, text::LayoutJob};

/// Draws `notes` as text: headings and **bold** stand out, bullets get a dot, links show their text.
pub fn show(ui: &mut egui::Ui, notes: &str) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let (normal, strong) = (ui.visuals().text_color(), ui.visuals().strong_text_color());
    for line in lines(notes) {
        let mut job = LayoutJob::default();
        for (bold, text) in line {
            let color = if bold { strong } else { normal };
            job.append(&text, 0.0, egui::TextFormat::simple(font.clone(), color));
        }
        ui.label(job);
    }
}

/// The lines with their (bold, text) parts.
fn lines(notes: &str) -> Vec<Vec<(bool, String)>> {
    (notes.lines().map(str::trim))
        .filter(|l| !l.is_empty() && !l.starts_with("<!--"))
        .map(|line| {
            let heading = line.starts_with('#');
            let line = line.trim_start_matches('#').trim_start();
            let bullet = line.strip_prefix("- ").or(line.strip_prefix("* "));
            let mut parts = Vec::new();
            if bullet.is_some() {
                parts.push((false, "• ".to_owned()));
            }
            let text = without_links(bullet.unwrap_or(line)).replace('`', "");
            for (i, part) in text.split("**").enumerate() {
                if !part.is_empty() {
                    parts.push((heading || i % 2 == 1, part.to_owned()));
                }
            }
            parts
        })
        .collect()
}

/// `[text](url)` becomes `text`.
fn without_links(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some((before, link)) = rest.split_once('[') {
        let parts = (link.split_once(']'))
            .filter(|(text, _)| !text.contains('['))
            .and_then(|(text, tail)| Some((text, tail.strip_prefix('(')?.split_once(')')?.1)));
        out.push_str(before);
        let Some((text, after)) = parts else {
            out.push('[');
            rest = link;
            continue;
        };
        out.push_str(text);
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_becomes_plain_lines() {
        let notes = "<!-- generated -->\r\n## New\r\n\r\n- **Fast:** see [the manual](https://x/a) [1] `now`\r\n* plain";
        let text = |bold, s: &str| (bold, s.to_owned());
        assert_eq!(
            lines(notes),
            [
                vec![text(true, "New")],
                vec![
                    text(false, "• "),
                    text(true, "Fast:"),
                    text(false, " see the manual [1] now")
                ],
                vec![text(false, "• "), text(false, "plain")],
            ]
        );
        assert_eq!(without_links("a [b](c"), "a [b](c");
        assert_eq!(without_links("[1] a [ b [c](d)"), "[1] a [ b c");
    }
}
