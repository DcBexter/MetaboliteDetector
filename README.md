<h1 align="center"><img src="https://raw.githubusercontent.com/DcBexter/MetaboliteDetector/main/assets/logo.png" alt="MetaboliteDetector" width="800"></h1>

<p align="center">
<a href="https://github.com/DcBexter/MetaboliteDetector/releases"><img src="https://img.shields.io/github/v/release/DcBexter/MetaboliteDetector?include_prereleases&amp;label=Version" alt="Version"></a>
<a href="https://github.com/DcBexter/MetaboliteDetector/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/DcBexter/MetaboliteDetector/ci.yml?branch=main&amp;label=Build" alt="Build"></a>
<a href="https://sonarcloud.io/summary/overall?id=DcBexter_MetaboliteDetector"><img src="https://sonarcloud.io/api/project_badges/measure?project=DcBexter_MetaboliteDetector&amp;metric=security_rating" alt="Security"></a>
<a href="https://github.com/DcBexter/MetaboliteDetector/releases"><img src="https://img.shields.io/github/downloads/DcBexter/MetaboliteDetector/total?label=Downloads" alt="Downloads"></a>
<a href="https://ko-fi.com/DcBexter"><img src="https://img.shields.io/badge/Ko--fi-support-FF5E5B?logo=kofi&amp;logoColor=white" alt="Ko-fi"></a>
</p>

<p align="center"><b>Find, identify and quantify substances in GC/MS measurements</b><br>
For Windows and Linux, in English and German</p>

A fast rewrite of MetaboliteDetector 3.3. It opens your old files and needs neither R nor Qt.

## Download

Get the latest version from the [Releases page](https://github.com/DcBexter/MetaboliteDetector/releases):

- **Windows:** download the `.msi` file and open it. No admin rights needed. The app is then on the desktop and in the Start menu.
- **Windows without installing:** download the `.exe` file and start it.
- **Linux:** extract the `.tar.gz` file and start `metabolite-detector`. Needs Ubuntu 24.04 or another system with glibc 2.39 or newer.

**Updates:** When it starts, the app looks for new versions, at most every 6 hours. If there is one, a button appears at the top; the app installs it only after you click. **Help → Install another version…** brings back an earlier one. You can switch the search off under **Help → About MetaboliteDetector…**.

## How to use it

1. **Open your runs:** **File → Open chromatograms…**. Several files are shown on top of each other.
2. **Open a library:** **File → Open library…**. The app finds the substances and lists them on the left.
3. **Look at a substance:** click it in the list or in the chromatogram. Its spectrum and library hits appear.
4. **Compare many runs:** **Analysis → Batch quantification…** creates a table of all substances and runs.
5. **Save:** every table has **Export CSV…**, which you can open in Excel.

At the first start, choose **Guided** if you are new. **Analysis → Step by step** then leads you through the common tasks.

Everything else, with pictures: **[Manual](https://github.com/DcBexter/MetaboliteDetector/blob/main/docs/manual.md)**

## Supported files

- **Runs:** NetCDF (`.cdf`, `.nc`), old MetaboliteDetector files (`.bin` with `.idx`), FastFlight (`MsData.FFT`)
- **Libraries:** `.mdlib`, `.lbr`, AMDIS `.msl`, NIST `.msp` and `.sdf`

No data of your own yet? The manual shows how to get [15 example runs](https://github.com/DcBexter/MetaboliteDetector/blob/main/docs/manual.md#example-data).

## A closer look

<table>
<tr>
<td width="50%" align="center"><img src="https://raw.githubusercontent.com/DcBexter/MetaboliteDetector/main/docs/images/main-window.png" alt="Main window: five runs overlaid, the peaks named Valine, Glycerol and Leucine, and the details of Leucine beside them"><br><b>Names on the peaks</b><br>Overlay your runs and see at once which substances are in them.</td>
<td width="50%" align="center"><img src="https://raw.githubusercontent.com/DcBexter/MetaboliteDetector/main/docs/images/spectrum-match.png" alt="Measured spectrum of Glycine above, the library spectrum mirrored below"><br><b>Check every match</b><br>Your spectrum against the library: you see for yourself whether a hit is right.</td>
</tr>
<tr>
<td width="50%" align="center"><img src="https://raw.githubusercontent.com/DcBexter/MetaboliteDetector/main/docs/images/batch-results.png" alt="Batch quantification: a table of 9 substances in 15 runs"><br><b>All runs in one table</b><br>Quantify a whole series in one go and take the table to Excel.</td>
<td width="50%" align="center"><img src="https://raw.githubusercontent.com/DcBexter/MetaboliteDetector/main/docs/images/statistics-pca.png" alt="PCA plot of 15 runs, coloured by time point; early and late runs lie apart"><br><b>Statistics included</b><br>PCA, box plots and p-values show which groups differ, without another program.</td>
</tr>
</table>

---

[MIT License](https://github.com/DcBexter/MetaboliteDetector/blob/main/LICENSE) · [Report a problem](https://github.com/DcBexter/MetaboliteDetector/issues) · [For developers](https://github.com/DcBexter/MetaboliteDetector/blob/main/CONTRIBUTING.md) · [Architecture](https://github.com/DcBexter/MetaboliteDetector/blob/main/docs/architecture.md) · [More software](https://dcbexter.github.io/en/)
