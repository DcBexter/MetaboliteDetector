---
name: MetaboliteDetector
description: Native GC-MS metabolomics workbench — chromatograms, spectra, identification and quantification.
colors:
  panel-dark: "#1b1b1b"
  plot-well-dark: "#0a0a0a"
  stroke-dark: "#3c3c3c"
  panel-light: "#f8f8f8"
  plot-well-light: "#ffffff"
  selection-dark: "#005c80"
  selection-light: "#90d1ff"
  warn-dark: "#ff8f00"
  warn-light: "#aa5000"
  error-dark: "#ff6060"
  error-light: "#c80000"
  link-dark: "#5aaaff"
  link-light: "#0062b9"
  text-dark: "#b4b4b4"
  text-light: "#505050"
  weak-text-dark: "#9b9b9b"
  weak-text-light: "#646464"
  control-dark: "#696969"
  control-light: "#8c8c8c"
  score-high-dark: "#32b432"
  score-mid-dark: "#dc8c00"
  score-low-dark: "#ff6969"
  score-high-light: "#007300"
  score-mid-light: "#985200"
  score-low-light: "#be1e1e"
typography:
  body:
    fontFamily: "Ubuntu Light, Hack (fallback for symbols)"
    fontSize: "13px"
    fontWeight: 300
  button:
    fontFamily: "Ubuntu Light"
    fontSize: "13px"
    fontWeight: 300
  heading:
    fontFamily: "Ubuntu Light"
    fontSize: "18px"
    fontWeight: 300
  small:
    fontFamily: "Ubuntu Light"
    fontSize: "13px"
    fontWeight: 300
  mono:
    fontFamily: "Hack"
    fontSize: "13px"
    fontWeight: 400
rounded:
  static: "4px"
  control: "6px"
  window: "6px"
spacing:
  item-x: "8px"
  item-y: "3px"
  window-margin: "10px"
  button-x: "8px"
  button-y: "2px"
  group-gap: "8px"
components:
  button:
    textColor: "#d7d7d7"
    rounded: "{rounded.control}"
    padding: "2px 8px"
  toggle-selected:
    backgroundColor: "{colors.selection-dark}"
    rounded: "{rounded.control}"
  window:
    backgroundColor: "{colors.panel-dark}"
    rounded: "{rounded.window}"
    padding: "6px"
---

# Design System: MetaboliteDetector

## Overview

**Creative North Star: "The Instrument Panel"**

The app sits next to a GC-MS instrument and should feel like the best software that ships with one:
dense, calm and exact. The data — chromatograms, spectra, score tables — owns the space; the chrome
around it is quiet grey, small and consistent, and never competes with a peak. Colour is reserved for
data (one hue per run, score colours from 3.3) and for state (selection, warning, error).

The visual base is stock egui (0.38) on purpose: native-feeling, fast, and themed by the OS (dark and
light are both first-class, every change is checked in both). The app adds only what egui lacks:
a symbol font fallback, readable text and control colours (`crates/md-app/src/style.rs`) and shared layout rules. New screens extend this
system; they do not introduce their own colours, fonts or corner radii.

**Key Characteristics:**
- Plots fill the centre; side panels (runs left, hits right) and a one-line status bar frame them.
- Tools open as floating, resizable windows over the plots (settings, calibration, batch, editor).
  The first time, each opens right of the run list and a step below and right of the one before,
  with its starting size capped to the room there (`layout::ToolWindow`). This holds down to 800 px
  width; in a narrower window, content wider than the room still covers the list. egui keeps where
  the user moves it.
- Every control carries a short hover explanation; settings show plain names with the 3.3 key.
- Light and dark themes follow the OS.

## Colors

Neutral greys from egui's visuals for all chrome; saturated colour only where it carries meaning.

### Primary
- **Selection Blue** (dark `{colors.selection-dark}`, light `{colors.selection-light}`): the selected
  toggle (TIC/SIC, normalisation), the active run, the selected list row. egui's own selection colour.

### Data
- **Run hues**: run *i* gets `Hsva(i × 0.618034, 0.85, 0.5)` — the golden-ratio hue walk egui_plot uses —
  identical in the run list swatch, the TIC, the SIC and any export (`color()` in `main.rs`).
  On the white plot well some light hues stay below 3:1; darkening them would bring neighbouring runs
  closer together, so the hues win.
- **Score High / Mid / Low** (dark `{colors.score-high-dark}`, `{colors.score-mid-dark}`,
  `{colors.score-low-dark}`; light `{colors.score-high-light}`, `{colors.score-mid-light}`,
  `{colors.score-low-light}`): library hit scores above 0.9, above 0.7, the rest: green, orange and red as
  in 3.3, in a shade per theme that reads as text (`style::score_color`). Always printed next to the number.

### Neutral
- **Panel** (dark `{colors.panel-dark}`, light `{colors.panel-light}`): panels and windows.
- **Plot Well** (dark `{colors.plot-well-dark}`, light `{colors.plot-well-light}`): plot backgrounds and
  text fields (egui `extreme_bg_color`), one step darker/lighter than the panel.
- **Stroke** (`{colors.stroke-dark}`): separators, window borders.
- **Text** (dark `{colors.text-dark}`, light `{colors.text-light}`) and **weak text**
  (dark `{colors.weak-text-dark}`, light `{colors.weak-text-light}`) for hints and placeholders.
- **Control** (dark `{colors.control-dark}`, light `{colors.control-light}`): the outline of text
  fields, check boxes and radio buttons, slider rails, scroll bar handles.

### Named Rules
**The Data Owns Colour Rule.** Chrome is grey. A hue on screen is a run, a score or a state — never
decoration.

**The Readable Rule.** Text has 4.5:1 or more on every surface it stands on, a control 3:1, in both themes.
The colours that egui's defaults miss this with are set once in `style::apply`; `colours_are_readable` in
`style.rs` calculates all of them.

**The Two Signals Rule.** Warnings use `warn_fg_color`, errors `error_fg_color` from the active visuals,
inline next to the thing that caused them. No other alert colours.

## Typography

**Body Font:** Ubuntu Light (egui default), with Hack as a fallback for symbols (`→ ← ■`).
**Mono Font:** Hack, for numbers in code-like places only.

**Character:** One light humanist sans at one size. Hierarchy comes from `strong` (brighter text) and
from grouping, not from size jumps.

### Hierarchy
- **Heading** (18px): window titles only (egui draws them).
- **Body / Button** (13px): everything else, including table cells and plot axes.
- **Strong**: section titles inside windows ("Peak detection and deconvolution"), table headers,
  the assigned hit.
- **Small** (13px, egui's 9 px are too small for lab monitors): names and peak labels in plots.

### Named Rules
**The No Tofu Rule.** Every non-ASCII symbol in a UI string must have a glyph in the bundled fonts;
`every_ui_symbol_has_a_glyph` in `ui_tests.rs` enforces it.

**The Translatable Label Rule.** Labels are whole, short phrases written as an English/German pair
(`lang::t`, `lang::tf!`); no sentence is assembled from fragments. `every_ui_text_is_translated` and
`no_control_covers_another_in_german` enforce it. A window whose title is translated keeps an English id.

## Layout

- Top: menu bar (`File`, `Analysis`, `View`, `Help`). Bottom: one status line. When runs are open:
  left the runs and below them the component list; centre the trace toggles and TIC and/or SIC plot(s),
  below them the spectrum (scan/RT entry, normalisation toggles) beside Detected Peaks; right the
  component info, its peaks and library hits. Every split can be dragged and every area hidden from
  `View` (`layout::Panels`); a 6 px gap on both sides of a split keeps its grab zone off the controls.
- Chromatogram plots share the x axis (linked) and a fixed 90 px y-axis width so axes line up.
- Spacing is egui's: 8 px between items in a row, 3 px between rows, 8 px (`add_space(8.0)`) between
  groups inside a window. Window margin 10 px, the corner resize grip, so no control sits under it;
  scroll bars are solid and take their own room (`style::apply`).
- Forms are two-column `egui::Grid`s: label left, control right. Tables are striped grids.
- Default window size 1200 × 800; nothing may overlap, be cut off at the side or reach past the
  screen where nothing scrolls it back, down to 800 × 600 and at 520 px width (overlap test, #89). Rows of controls use `horizontal_wrapped`;
  the left and right areas start at most 30 % of the width wide (`layout::dock`, tool windows open
  right of that) and scroll; wide tables scroll sideways. The spectrum's controls get what a 150 px plot
  leaves, at least 40 % of the height, and scroll by whole rows below that, so the plot stays in view at
  800 × 600.
- A scroll area in a window is as wide as the window (`auto_shrink([false, true])`), so its bar is at the
  window's edge.

## Elevation & Depth

Flat. Panels sit edge to edge; floating windows get egui's soft shadow and 1 px stroke. No other
shadows or layering.

## Shapes

Small, quiet corners: 4 px on static widgets, 6 px on controls, windows and menus. Plot markers are filled circles
(component apexes, radius 3) with a filled triangle on the time axis (radius 5, a larger click target). The run swatch is a filled square.

## Components

### Buttons
- **Shape:** 6 px corners, 8 × 2 px padding, egui's grey fill.
- **States:** hover brightens; disabled is dimmed and should say why on hover
  (`on_disabled_hover_text`).
- **Labels:** verbs or nouns of the action; `…` when a dialog follows.

### Toggles (selectable values)
- TIC / SIC / TIC + SIC and None / Base peak / Unit / Relative: text-only, selected one filled with
  Selection Blue. The score triangles (▲ ≤ 0.7, > 0.7, > 0.9) are the exception: on shows the colour of the
  names they switch, off greys the text, because Selection Blue behind orange or green text reads badly.

### Keyboard
- Tab goes through the window from the menu down; the focused control has an outline (white or black).
- ←/→ step through scans and ↑/↓ through components while no control has the focus. With a focus they
  move it (egui), and Escape gives it up (`layout::arrows_taken`).

### Inputs
- DragValues for numbers (with sensible ranges), single-line text edits with hint text showing an
  example (`e.g. 174 248`).

### Lists and tables
- Run list rows: visibility checkbox, colour swatch, selectable name, close button; full path on hover.
- A scrolling list draws only the rows in view and those around the one with the keyboard focus, and
  scrolls to that one, so Tab walks through all of them from where the list stands. A screen reader gets
  every row of a list up to 1000 long (`layout::rows`).
- Rows have one height: a name that does not fit is cut (full name on hover) or scrolls sideways. A field
  in a row stands before the name, so a long file name does not push it out of the window.
- Component list: a virtualised `TableBuilder` with sortable headers; a click or ↑/↓ selects a row,
  and the selection scrolls into view.
- Tables with columns sort by a click on the heading (`layout::sort_header`): ascending, descending, off. Missing
  values of the statistics and batch tables stand last either way; quant ion lines stay under their substance and
  the total stays on top.
- Tables: striped `Grid`, `strong` header row, numbers with fixed decimals.

### Plots (signature component)
- egui_plot with axis titles in sentence case ("Retention time (min)", "m/z").
- Every plot starts from `layout::plot`: axis numbers stand in the full text colour or are left out, never
  faded, and the y axis has them at steps of 1, 2 or 5, so a low plot shows at least two.
- Lines decimated to ~2 points per pixel, flat stretches to their ends (`md_core::thin`, 0.2 px at most);
  one colour per run; a vertical line marks the scan cursor.
- Hit labels on the TIC in score colours. A label that would cover a better one (names) or a higher one
  (m/z in the spectrum) is left out.
- The title of the y axis fits its plot: a low plot drops the run name or shortens it
  (`fitting_title`), and `layout::beside_title` keeps it off the panel edge.

## Do's and Don'ts

### Do:
- **Do** give every button, toggle and setting a hover explanation of what it does.
- **Do** show settings by plain name, with the old 3.3 key on hover.
- **Do** take colours from `ui.visuals()` (selection, warn, error) or the run/score palettes above.
- **Do** check every change in dark and light (`cargo test --release -p metabolite-detector screenshots -- --ignored`).
- **Do** show background work in the status bar with a spinner, and errors inline where they happen.

### Don't:
- **Don't** add custom colours, fonts, corner radii or shadows outside this file.
- **Don't** use a symbol without a glyph in the bundled fonts (boxes in the UI).
- **Don't** shrink text below 13 px or use colour as the only carrier of a score or state.
- **Don't** let a control cover another one at any window size.
