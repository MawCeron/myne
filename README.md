<div align="center">

<img src="data/icons/hicolor/scalable/apps/dev.calmecac.Myne.svg" alt="" height="96">

<img src="https://capsule-render.vercel.app/api?type=blur&color=0:1A2438,100:5F8DD3&height=200&text=Myne&fontSize=55&fontAlign=50&desc=Write%20groff%20documents%20with%20mom.%20See%20the%20PDF%20as%20you%20save.&descAlignY=70&stroke=E0E0E0&strokeWidth=2&fontColor=FFFFFF" width="100%" />

<!-- readme-gen:start:badges -->
[![CI](https://img.shields.io/github/actions/workflow/status/MawCeron/myne/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white)](https://github.com/MawCeron/myne/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/MawCeron/myne?style=for-the-badge)](https://github.com/MawCeron/myne/releases/latest)
[![License](https://img.shields.io/github/license/MawCeron/myne?style=for-the-badge)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.92+-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![iced](https://img.shields.io/badge/iced-0.14-4A86CF?style=for-the-badge)](https://iced.rs)
<!-- readme-gen:end:badges -->

<!-- readme-gen:start:tech-stack -->
<p align="center">
  <img src="https://skillicons.dev/icons?i=rust,linux&theme=dark" alt="Rust and Linux" />
</p>
<!-- readme-gen:end:tech-stack -->

![Stars](https://img.shields.io/github/stars/MawCeron/myne?style=flat&logo=github)
![Issues](https://img.shields.io/github/issues/MawCeron/myne?style=flat)
![Last commit](https://img.shields.io/github/last-commit/MawCeron/myne?style=flat)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="data/screenshots/main-window-light.png">
  <img src="data/screenshots/main-window.png" alt="Myne with a mom document in the editor on the left and its compiled PDF on the right" width="100%">
</picture>

</div>

> [!NOTE]
> Myne is made for Linux, under Wayland or X11. Windows and macOS are not supported.

Writing with mom usually takes an editor in one window, a terminal running `pdfmom` in another and a PDF viewer in a third, which you reload by hand. **Myne** puts the three in one window, the way TeXmaker does for LaTeX: an editor, a PDF preview that updates when you save, and a log of what groff said.

groff comes from your system. Myne does not bundle it, and it starts without it, telling you what is missing.

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## Highlights

<table>
<tr>
<td width="50%" valign="top">

### Compiles on save
`Ctrl+S` or `F5` runs `pdfmom` without blocking the window. A new save cancels the run in progress and starts again with the latest text.

</td>
<td width="50%" valign="top">

### Live preview
Draws only the pages near the viewport, at the zoom and screen scale in use, so long documents stay quick and sharp on HiDPI screens. The page and zoom stay put when the PDF reloads.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### A log that takes you to the line
groff's messages arrive one row each, with the program, file and line that reported them. A row about your document jumps to that line. The log opens by itself when something fails.

</td>
<td width="50%" valign="top">

### Your fonts
Looks for a `fonts` folder next to the document, or in a folder above it, and gives it to groff. Preferences takes more font folders.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### Several documents
Tabs, search and go to line over the text, and optional line wrapping with `Alt+Z`. It asks before discarding unsaved changes.

</td>
<td width="50%" valign="top">

### Follows the system
Light or dark as the desktop says, or the one you choose. The interface is in English and Spanish, and more languages are welcome (see [docs/translating.md](docs/translating.md)).

</td>
</tr>
</table>

A compilation that produces no PDF keeps the previous one on screen and says so in a banner.

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## Installation

Each release on the [releases page](https://github.com/MawCeron/myne/releases) has three files for x86-64 Linux, plus `SHA256SUMS`. All of them carry pdfium, so the preview works at once. The `.deb` and the `.rpm` ask your package manager for groff and install it if it is missing; the archive does not, so install groff yourself.

<details open>
<summary><strong>Debian, Ubuntu</strong></summary>

```bash
sudo apt install ./myne_0.1.0-1_amd64.deb
```

</details>

<details>
<summary><strong>Fedora</strong></summary>

```bash
sudo dnf install ./myne-0.1.0-1.x86_64.rpm
```

The package asks for `groff-perl`, the name Fedora gives to the part of groff that has `pdfmom`. On a system that names it differently, use the archive.

</details>

<details>
<summary><strong>Any other distribution</strong></summary>

```bash
tar xzf myne-0.1.0-linux-x86_64.tar.gz
./myne-0.1.0-linux-x86_64/myne
```

The pdfium library sits beside the program. Install groff with your package manager.

</details>

<details>
<summary><strong>From source</strong></summary>

You need Rust 1.92 or later and groff to compile documents. groff is not needed to build Myne.

```bash
git clone https://github.com/MawCeron/myne.git
cd myne
cargo build --release
```

The preview needs the pdfium library. Put `libpdfium.so` in the folder of the executable, or install it on the system. [docs/development.md](docs/development.md) says where to get a build of it. Without the library Myne still starts and shows the error in the preview.

The build does not install anything. To get the menu entry, copy the desktop file and the icon in `data/` to `~/.local/share/applications` and `~/.local/share/icons/hicolor/scalable/apps`.

</details>

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## The name and the icon

Myne is named after the protagonist of *Ascendance of a Bookworm*, Miya
Kazuki's light novel series: a girl reborn in a world where books are a luxury
few can afford, who sets out to make them herself, from the paper up. An
editor for typesetting documents seemed a fitting place for her name.

The icon is a [shumil](https://ascendance-of-a-bookworm.fandom.com/wiki/Shumil),
a small, rabbit-like feybeast from the forests of Ehrenfest in the same novels.
Shumils are most often dark blue with golden eyes, and that is why Sylvester
compares Myne to one: she has the same colors, and he makes her chirp "pooey",
a shumil's cry. In the icon, a blue shumil sits on a sheet of ruled paper.

The icon is an original drawing, not art from the series. *Ascendance of a
Bookworm* and its characters belong to their authors.

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## Usage

```bash
myne                  # an empty, untitled document
myne report.mom       # open a document
```

Opening a document also shows its PDF, if one was compiled before.

`Ctrl+S` saves and compiles. The PDF is written next to the source with the same
name and a `.pdf` extension. Compilation runs from the source's directory, so
`.so`, images and other relative paths resolve as they would from a terminal.

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## Keyboard shortcuts

`F1` lists them in the app.

| Shortcut | Action |
|---|---|
| `Ctrl+N` or `Ctrl+T` | New tab |
| `Ctrl+O` | Open a document |
| `Ctrl+S` | Save, and compile |
| `Ctrl+Shift+S` | Save as |
| `Ctrl+W` | Close the tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Ctrl+F` | Find |
| `F3` / `Shift+F3` | Next / previous match |
| `Ctrl+G` | Go to line |
| `F5` | Compile |
| `Ctrl+Shift+L` | Show or hide the log |
| `Ctrl++` / `Ctrl+-` | Zoom in / out |
| `Ctrl+0` | Fit the page to the width |
| `Ctrl` and wheel | Zoom |
| `Alt+Z` | Turn line wrapping on or off |
| `Ctrl+,` | Preferences |
| `F1` | Keyboard shortcuts |
| `Ctrl+Q` | Quit, asking first about unsaved changes |

## Preferences

Preferences opens with `Ctrl+,`. Every change applies at once and is saved to
`config.toml` in the `myne` folder of your configuration directory
(`~/.config/myne/` on Linux).

| Setting | What it does |
|---|---|
| Language | The interface language, or the system's |
| Appearance | The system's theme, light or dark |
| Wrap long lines | Wraps text at the edge of the editor |
| Show the log on errors | Opens the log when a compilation fails |
| Command | The program that compiles, `pdfmom` by default |
| Extra font folders | Folders added to `GROFF_FONT_PATH` |
| Compile on save | Compiles each time you save |
| Tables, equations, diagrams, bibliography | Turns on tbl, eqn, pic and refer |

## Details worth knowing

Sources are read as UTF-8. Myne passes `-k` to `pdfmom` so groff does not read
the file as Latin-1, which would garble every accented letter. A file that is not
valid UTF-8 is refused when opening, with the reason.

A compilation succeeds when groff exits with status 0 and leaves a PDF. groff
often prints errors on stderr and still writes a usable file, so those messages
go to the log and the PDF is used. `pdfmom` writes to a hidden temporary file
beside the source, and that file replaces the PDF only on success, so the
preview never sees a half-written one and a failed run keeps the old PDF.

Cancelling stops every process of the run. `pdfmom` starts groff, troff, preconv
and gropdf, so each compilation gets its own process group, and cancelling stops
the whole group.

Fonts of your own need groff to find their description files. Myne looks for a
`fonts` folder holding `devpdf/` next to the document and in the folders above
it, and sets `GROFF_FONT_PATH` for the run. The folders in Preferences come after
it, and so does a `GROFF_FONT_PATH` you had already set.

## Troubleshooting

**The banner says it cannot find `pdfmom`.** Install groff, or check the command
in Preferences. Myne looks for the program in `PATH` when it starts and whenever
the command changes.

**The preview shows an error about pdfium.** The library was not found. Put it
next to the executable, or in `/usr/lib/myne`, where the packages put it.

**A message in the log has no file or line.** groff did not give one. troff
leaves out the location when, for instance, a `.so` on the last line of a file
fails.

**The system theme is ignored on Linux.** Myne asks the desktop through the
settings portal. If your desktop does not publish its color scheme, set
Appearance to light or dark in Preferences.

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## How it works

Myne is one Rust program. The window is built with
[iced](https://iced.rs) and drawn by software, with no GPU needed. The text
widget in `src/code_view/` is the editor's own, and Fira Code, with its
ligatures, is bundled.

Compilation runs `pdfmom` as a child process and reads its stderr line by line.
The PDF is drawn with pdfium, one page at a time on a worker thread, and only for
the pages near the viewport. Nothing slow runs on the thread that draws the
window.

<!-- readme-gen:start:architecture -->
```mermaid
graph LR
    Editor["Editor<br/>src/code_view"] -->|save or F5| Compiler["Compiler<br/>pdfmom as a child process"]
    Compiler -->|PDF| Pdf["pdf.rs<br/>pdfium on worker threads"]
    Pdf --> Preview["Preview<br/>pages near the viewport"]
    Compiler -->|stderr, line by line| Log["Log<br/>by severity"]
    Log -->|jump to the line| Editor
    Config["Preferences<br/>config.toml"] --> Compiler
```
<!-- readme-gen:end:architecture -->

## Project structure

<!-- readme-gen:start:tree -->
```
myne/
├── assets/            Fira Code and the window icon
├── data/
│   ├── icons/         The application icon and the interface icons
│   ├── screenshots/   The screenshot in this README
│   └── dev.calmecac.Myne.desktop
├── docs/              Development notes, translating and the roadmap
├── src/
│   ├── app.rs         The window's state and what each message does
│   ├── code_view/     The text editor widget
│   ├── compiler.rs    Running pdfmom and parsing groff's messages
│   ├── config.rs      Preferences in TOML
│   ├── doc.rs         One open document
│   ├── i18n.rs        The interface texts
│   ├── log.rs         The compilation log
│   ├── pdf.rs         Drawing PDF pages with pdfium
│   ├── preferences.rs The Preferences screen
│   ├── preview.rs     The PDF viewer
│   ├── theme.rs       Colors and the look of the widgets
│   └── main.rs
├── CHANGELOG.md
├── Cargo.toml
└── LICENSE
```
<!-- readme-gen:end:tree -->

`compiler.rs` does not depend on the interface, so its parser is tested without a window.

<img src="https://capsule-render.vercel.app/api?type=rect&color=0:1A2438,100:5F8DD3&height=1" width="100%" />

## Project health

<!-- readme-gen:start:health -->
| Category | Status | Score |
|:---------|:------:|------:|
| Tests | ████████████████████ | 100% |
| CI/CD | ████████████████████ | 100% |
| Type safety | ████████████████████ | 100% |
| Documentation | ████████████████░░░░ | 80% |

> **Overall: 95%.** 245 unit tests run in CI on every push, and a workflow builds the Linux packages when a version tag is pushed. There is no coverage report yet.
<!-- readme-gen:end:health -->

## Roadmap

| Release | Focus |
|---------|-------|
| 0.1.0 | Editor, PDF preview and log, with compilation on save |
| 0.2.0 | Writing comfort: mom syntax highlighting, macro completion, recent files, remembering the window size |
| 0.3.0 | Working from the PDF: selecting text, jumping from the PDF to the source, reloading on external changes |

[`docs/roadmap.md`](docs/roadmap.md) has the detail of each release.

## Documentation

| Resource | What it covers |
|----------|----------------|
| [CHANGELOG.md](CHANGELOG.md) | What changed in each release |
| [docs/roadmap.md](docs/roadmap.md) | What is done and what comes next |
| [docs/development.md](docs/development.md) | Building, testing, and the rules the code follows |
| [docs/translating.md](docs/translating.md) | Adding a language or a text |

## Contributing

Issues and pull requests are welcome. For anything larger than a fix, open an
issue before writing code.

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

Distributed under the GPL-3.0-or-later license. See [LICENSE](LICENSE) for more
information. Fira Code is under the SIL Open Font License; its text is in
`assets/fonts/OFL.txt`.

<!-- readme-gen:start:footer -->
<div align="center">

<img src="https://capsule-render.vercel.app/api?type=blur&color=0:1A2438,100:5F8DD3&height=100&section=footer&reversal=true&stroke=E0E0E0&strokeWidth=2&textBg=false" width="100%" />

Built by [Mauricio Cerón Medina](https://github.com/MawCeron)

</div>
<!-- readme-gen:end:footer -->
