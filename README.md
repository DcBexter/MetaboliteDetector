# MetaboliteDetector

[![Version](https://img.shields.io/github/v/release/DcBexter/MetaboliteDetector?include_prereleases&label=Version)](../../releases)
[![Build](https://img.shields.io/github/actions/workflow/status/DcBexter/MetaboliteDetector/ci.yml?branch=main&label=Build)](../../actions/workflows/ci.yml)
[![Security](https://sonarcloud.io/api/project_badges/measure?project=DcBexter_MetaboliteDetector&metric=security_rating)](https://sonarcloud.io/summary/overall?id=DcBexter_MetaboliteDetector)
[![Downloads](https://img.shields.io/github/downloads/DcBexter/MetaboliteDetector/total?label=Downloads)](../../releases)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/DcBexter)

**Find, identify and quantify substances in GC/MS measurements**

A fast rewrite of MetaboliteDetector 3.3 for Windows and Linux. It opens your old files and needs neither R nor Qt. English and German.

![Main window: three runs overlaid, a deconvoluted component and its library hits](docs/images/main-window.png)

## Download

Get the latest version from the [Releases page](../../releases):

- **Windows:** download the `.msi` file and open it. No admin rights needed. The app is then on the desktop and in the Start menu.
- **Windows without installing:** download the `.exe` file and start it.
- **Linux:** extract the `.tar.gz` file and start `metabolite-detector`. Needs Ubuntu 24.04 or another system with glibc 2.39 or newer.

**Updates:** The app looks for new versions once a day and installs one only after you click. You can switch this off under **Help**.

## How to use it

1. **Open your runs:** **File → Open chromatograms…**. Several files are shown on top of each other.
2. **Open a library:** **File → Open library…**. The app finds the substances and lists them on the left.
3. **Look at a substance:** click it in the list or in the chromatogram. Its spectrum and library hits appear.
4. **Compare many runs:** **Analysis → Batch quantification…** creates a table of all substances and runs.
5. **Save:** every table has **Export CSV…**, which you can open in Excel.

At the first start, choose **Guided** if you are new. **Analysis → Step by step** then leads you through the common tasks.

Everything else, with pictures: **[Manual](docs/manual.md)**

## Supported files

- **Runs:** NetCDF (`.cdf`, `.nc`), old MetaboliteDetector files (`.bin` with `.idx`), FastFlight (`MsData.FFT`)
- **Libraries:** `.mdlib`, `.lbr`, AMDIS `.msl`, NIST `.msp` and `.sdf`

No data of your own yet? The manual shows how to get [15 example runs](docs/manual.md#example-data).

---

[MIT License](LICENSE) · [Report a problem](../../issues) · [For developers](CONTRIBUTING.md) · [Architecture](docs/architecture.md)
