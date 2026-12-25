# Manual

Back to the [overview and download](../README.md).

## Example data

15 public GC-MS runs (~90 MB, not in git):

```powershell
.\example-data\fetch.ps1
```

On Linux/macOS: `example-data/fetch.sh`. The runs land in `example-data/TargetSearchData/inst/gc-ms-data/`.
Their library is `library.txt` in the same folder (TargetSearch format, RI on its FAME scale in ms): open it with **File → Open library…** or pass it to `md-cli --library`.
These runs record 20 scans/s. The **Deconvolution width** in **Settings** is on **Auto** and follows the scan
rate (10 scans here; the old 3.3 always used 1, which cuts most substances into pieces), so 9 of the 12
substances are found in at least one run; **Minimum ions per component** 5 finds them in more runs. A saved
width 1 (from 3.3 or an earlier version) is switched to **Auto** once at the first start; a settings file loaded
with **Load…** keeps its width. Search without RI calibration: an alkane calibration
does not fit the library's FAME scale (a loaded `.calib` on that scale also needs **RI tolerance (sigma)** 2000).
For `md-cli`, save these settings with **Save…** while a run is shown and pass the file with `--settings`.

## Language, mode and what the app remembers

The app starts in your system language, English or German; **Help** switches it, and the choice is saved. CSV
headers and file formats stay English, so existing scripts keep working. At the first start the app asks for
**Guided** or **Expert** mode (switch later in **Help** or **Settings**). Guided mode keeps expert options under a
closed **Advanced** section and offers **Analysis → Step by step**: four flows (RI calibration, component detection,
batch quantification, mass isotopomer distributions) that end in the matching window with the values set. Every
function stays reachable in both modes.

Settings, window layout, recent files (**File → Open recent**) and the library paths are saved between starts. At
the very first start the app imports your old 3.3 settings if it finds them. Shortcuts are shown in the menus:
Ctrl+O open, Ctrl+S save components, Ctrl+E export CSV, Ctrl+L add component to library, Ctrl+Q quit, F1 manual.
**Help** also has **What's new?** (the changes of every version), **Open log folder** and **About**
(version, authors, how to cite, licences, and the switch for the update search).

## Updates

When the app starts, it looks for a newer version on GitHub, at most every 6 hours. If there is one, the menu bar
shows **Version … is here**. Click it to see what changed since your version. Nothing is installed without your click:
**Install now** downloads the new version, checks that the file is complete and unchanged, and restarts the app.
Save your results first, unsaved ones are lost.

**Help → Check for updates…** searches right away. If a new version causes trouble, open **Help → Install another
version…** and go back to an earlier one. An installed app can go back to 0.2.4 at the earliest, the portable one to
any version. If a new version does not start, the portable app and the Linux app bring back the previous one by
themselves.

An app installed for all users (under `Program Files`) cannot replace itself. Download `MetaboliteDetector-Setup.exe`
of the version you want from the [releases page](https://github.com/DcBexter/MetaboliteDetector/releases) and start it. It
asks whether to continue as an administrator. Without windows, for example to install on many computers:
`MetaboliteDetector-Setup.exe /ALLUSERS /VERYSILENT`, as an administrator.

## Privacy

Your measurements stay on your computer: the app never uploads runs, libraries, results or usage data. `md-cli` never
goes online.

- **What goes online:** only the update functions, that is the search at start, the update entries in **Help**,
  **What's new?** and an installation you clicked. They fetch the versions of this app from GitHub. As with every
  website, GitHub sees your internet address, and the request names the app and its version. Links in the app open in your browser.
- **Switching it off:** clear **Check for updates at start** in **Help → About MetaboliteDetector…**. Then the app only
  goes online when you use one of these entries.
- **What the app saves:** settings, window layout, the paths of your recent files and libraries, and the last update
  search. They are in `%APPDATA%\MetaboliteDetector` (Windows) or `~/.config/metabolite-detector` (Linux);
  **Help → Open log folder** shows that folder.
- **Deleting it:** close the app and delete the folder. Removing the app alone leaves it there. The next start
  begins fresh and, as at the very first start, imports the settings of version 3.3 if there are any.

## Load runs

**File → Open chromatograms…** (or the button on the start screen), or pass files on the command line.
Supported: ANDI-MS NetCDF (`.cdf`, `.nc`), old MetaboliteDetector caches (`.bin` + `.idx`) and FastFlight
raw data (`MsData.FFT`). Pick several files to overlay them; each is analysed in the background.

- **Runs** (left, top): tick a run to show it, click its name to make it the active run, × closes it.
- **Component list** (left, below the runs): every component of the active run, see
  [Results of one run](#results-of-one-run).
- **Chromatogram** (centre): **TIC**, **SIC** (m/z ± tolerance) or **TIC + SIC**. Red dots are the detected
  components, with a triangle for each on the time axis as a larger click target; click near one to select
  it, ←/→ steps through scans (after Tab put a control in focus, Escape gives the arrow keys back). The buttons above the plot zoom (**+**, **−**, **All**), move (◀ ▶) and
  toggle the crosshair; the coloured triangles filter the names by score; **?** explains the controls.
  Scroll and drag move the view, Ctrl + scroll zooms, double-click resets; another active run starts unzoomed.
- **Spectrum** (below): the selected component, deconvoluted, or the scan typed in under **Scan** or
  **RT**. **Normalise spectrum** switches between raw, base peak, unit and relative scale; with a library
  hit, **Split** and **Difference** compare both spectra and **Both as CSV** copies or saves them. Click an ion to show its SIC.
- **Detected peaks** (beside the spectrum): each ion of the selected component over its scans; **Model**
  adds the modelled peak profiles. Click a curve to show that ion's SIC.
- **Component info** (right): the component next to its library entry (RT, RI, ions, S/N, sharpness,
  scores), its ion peaks (click an ion to show its SIC) and the library hits.

Drag the borders between the areas to resize them; **View** shows or hides each one.

![TIC and SIC of m/z 147 for 15 runs](images/tic-sic.png)

Old `.cmp` (saved components) and `.calib` files next to a run are picked up automatically.

## Load a library

**File → Open library…** loads `.mdlib`, old `.lbr`, AMDIS `.msl` and NIST `.msp`/`.sdf`. Every component
is then searched against it; hits show in the component panel and as names in the chromatogram
(**Names with score** filters them). **File → Open NIST library…** loads a second, large NIST library
for a "NIST search" of the selected component only; the normal library stays.

**File → Library editor…** creates or changes a library: **New library** or **Edit open library**, then
**Add component…** takes the selected component from the run. Per substance: name, RT, RI, quant ions,
MID fragments and a comment. **Save** and **Save as…** write the text format `.mdlib`; **Export MSL** (next to Save as…) writes AMDIS MSL.

![Library editor with a selected substance](images/library-editor.png)

## Settings and RI calibration

**Analysis → Settings…** holds peak detection, deconvolution and library search parameters. Change values,
then **Apply**. **Load…** / **Save…** read and write the old 3.3 settings file; **Old defaults** fills in
the 3.3 defaults. **Axis titles** and
**Label highest peaks** change how the plots look, at once. Hover over a setting for what it does and its old key (e.g. `AN_PEAK_THRESHOLD_BEGIN`).

![Settings window](images/settings.png)

**Analysis → RI calibration…** gives components a retention index, so the library search scores RI as well
as the spectrum: **Find alkanes in** the active run (marker ion, carbon range), use a calibration mix from
the library, or **Load .calib…**. **Save .calib…** stores it next to the run.

![RI calibration window](images/ri-calibration.png)

## Results of one run

The **component list** on the left lists every component of the active run with RT, RI, peak area, S/N and
number of ions, also without a library ("No match: 3"); with a library it adds the name, scores and quant
ions. Click a header to sort, a row (or ↑/↓) to select the component; type in **Find substance** to
filter. **Export CSV…** saves the list, **Save components…** writes an old-style `.cmp`.
**Analysis → Run info…** shows file, instrument and scan details.

![Component list of a run without a library](images/results.png)

## Quantify many runs

**Analysis → Batch quantification…** finds the library's substances in many runs:

1. Open a library (and an RI calibration, if you use RI).
2. **Add runs…**, set quant ions and filters. **Replicate groups** is a regex on the file name, e.g.
   `^(.+)_\d+\.cdf$`, so runs of one group are compared. If the file names do not tell the group, load a
   sample table (CSV/TSV, e.g. `samples.txt` with `CDF_FILE` and `TIME_POINT`) with **Table…** and pick its
   file and group columns; the table wins for the runs it names.
3. **Start**. The result is a substance × run table; **Export CSV…** writes it (UTF-8, opens in Excel;
   R: `scripts/r/load_results.R`).

![Batch quantification window](images/batch.png)

**Analysis → Biomarker statistics…** works on the batch table: group comparison, box plots and PCA.

**Analysis → Mass isotopomer distributions (MID)…** is for labelling experiments: **Add…** runs, and it computes
the isotopomer distributions of the library's MID fragments (set in the library editor) across them.

Further tools under **Analysis**: **Natural isotopes…** (M+0, M+1, … of a sum formula) and **TOF
calibration…** (m/z calibration of FastFlight raw data, saved as `.mzcalib`).

## Export

- **File → Export chromatogram / Export spectrum**: the plotted values as CSV or copied, the plot as PNG,
  SVG or PDF.
- **File → Export as NetCDF**: the active run as profile, centroided or nominal-mass ANDI-MS file.
- Every table window has its own **Export CSV…**.

## Big studies without a window: `md-cli`

`md-cli` (in the Linux package and, on Windows, in the folder of the installed app; from source:
`cargo run --release -p md-cli --`) runs the batch quantification
headless and writes the substance × run table as CSV:

```sh
md-cli --library library.msl --settings algorithms.settings --calibration run.calib \
    --replicates '^(.+)_\d+\.cdf$' -j 8 -o table.csv study/*.cdf
```

An existing `table.csv` is replaced only once the scan is done, and md-cli refuses to write over one of its input
files. Exit code 0: complete; 2: the table is written, but a run could not be read or a file next to the table
could not be written; 1: an error, no table is written.

`md-cli --help` lists all options; details in [docs/architecture.md](architecture.md#command-line-md-cli).
