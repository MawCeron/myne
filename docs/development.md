# Development

## Building

You need Rust 1.92 or later.

```bash
cargo build
```

groff is not needed to build, only to compile documents. To build somewhere
other than `target/`, which helps on a slow or removable disk, set
`CARGO_TARGET_DIR`.

```bash
CARGO_TARGET_DIR=$HOME/.cache/myne-target cargo run
```

## Checks

Every change is expected to pass all three:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

GitHub Actions builds and tests on Linux for every push to `main` and `iced`,
and for pull requests (`.github/workflows/ci.yml`).

## Rules the code follows

- The window is a pure function of its state. `App::view` in `src/app.rs`
  builds it, `App::update` changes the state, and messages are `Clone`.
- Nothing slow runs on the thread that draws. Reading and writing files,
  compiling and drawing PDF pages go through `blocking::run`, and their results
  come back as messages tagged with the id of the document they belong to.
- No `unwrap()` or `expect()` on interface paths. Errors go to the log, the
  status bar or a dialog. The `expect()` calls that remain are on constant
  regular expressions, which the tests exercise.
- `compiler.rs` does not depend on the interface, so its parser is tested
  without a window. Its test inputs are real output from groff 1.23, except the
  one for the older `troff: file:line:` format. Add a test with the exact line
  whenever a new message format turns up.
- Every source file starts with an SPDX line:
  `// SPDX-License-Identifier: GPL-3.0-or-later`, or the equivalent comment for
  its format.
- Code, identifiers, commits and documentation are in English. So are the
  interface strings in the code, which `src/i18n.rs` translates; see
  [translating.md](translating.md). Never write a user-visible string without a
  `Key` in `src/i18n.rs`.
- Icons are SVG files in `data/icons/hicolor/scalable/actions/`, drawn on a 16
  pixel grid with a 1.25 pixel stroke, and used through `theme::action!`. Text
  characters such as `×` or `+` are not used as icons.
- Colors come from `Palette` in `src/theme.rs`, never from literals in a view.
  Widgets that float over content use `theme::halo`, because the renderer's
  blurred shadow leaves a dark smear.

## Where things live

| File | What it does |
|------|--------------|
| `src/app.rs` | The state of the window, its messages, shortcuts and layout |
| `src/doc.rs` | One open document: text, preview, log and status |
| `src/code_view/` | The text editor widget: document, history, wrapping, drawing |
| `src/compiler.rs` | The `pdfmom` command line, the child process, cancelling, parsing messages |
| `src/pdf.rs` | Loading pdfium and drawing pages |
| `src/preview.rs` | The viewer: layout, zoom, keeping the position, which pages to draw |
| `src/log.rs` | The rows of the compilation log |
| `src/preferences.rs` | The Preferences screen, bound to `Config` |
| `src/config.rs` | `config.toml` in the `myne` folder of the configuration directory |
| `src/theme.rs` | The palette for light and dark, and the style of every widget |
| `src/i18n.rs` | The interface texts, English and Spanish |

## Testing by hand

There is no automated interface test. These are the checks that matter after
touching compilation or the viewer:

1. Open a `.mom` file, edit it and press `Ctrl+S`: the PDF appears.
2. Add `.so missing.mom` and save: the log opens and the previous PDF stays.
3. Press `Ctrl+S` many times quickly: `ps` shows at most one `pdfmom` process
   group, and none a moment later.
4. Scroll to a later page, fix the error and save: the page and position stay.
5. Open Preferences and come back: the editor and the preview are where you
   left them.
6. Start Myne with a `PATH` that has no `pdfmom`: it starts and explains what
   is missing.

## The system theme on Linux

iced learns the desktop's color scheme through its `linux-theme-detection`
feature, which reads the settings portal with the `mundy` crate. Without it,
`iced::system::theme()` always answers "no preference" on Linux, and an app that
reads that answer stays on one theme whatever the desktop says. Myne enables the
feature in `Cargo.toml`.

The feature is off by default, and an app that turns off iced's default
features, as the Michi apps do, loses it too. Turning it on adds `mundy` and the
`zbus` family to `Cargo.lock`, about 46 packages, most of them only built on
Linux. The app also has to ask: call `iced::system::theme()` at start and
subscribe to `iced::system::theme_changes()`.

If a desktop does not publish its scheme, the portal keeps its last value. The
Appearance setting in Preferences covers that case.

## PDF preview (pdfium)

The preview draws pages with [pdfium](https://pdfium.googlesource.com/pdfium/).
Myne looks for `libpdfium.so` in the folder of
the executable first, then in `/usr/lib/myne` (where the packages put it), and in the system after. For development, take a build from
[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries/releases) and copy
the library next to the binary:

```sh
curl -L https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-x64.tgz | tar xz lib/libpdfium.so
cp lib/libpdfium.so target/debug/
```

Without it the preview shows the error and the rest of the program works.

## Releases

Pushing a tag such as `v0.1.0` runs `.github/workflows/release.yml`. It checks that the tag
matches the version in `Cargo.toml`, downloads pdfium, builds a release binary and makes a
`.tar.gz`, a `.deb` (with `cargo-deb`) and an `.rpm` (with `cargo-generate-rpm`), then
publishes them with a `SHA256SUMS` file. A tag with a hyphen, like `v0.1.0-rc1`, is marked as
a pre-release. The file lists of the two packages are in `Cargo.toml`.

The workflow runs on `ubuntu-22.04` and not on `ubuntu-latest`. The binary needs the glibc of the
system that built it, and the `.deb` and `.rpm` record that as a minimum, so a newer runner would
leave out every older distribution. Move to a newer runner only when 22.04 stops being offered.

pdfium comes from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries). The
workflow pins one release and checks its SHA-256, both in the `env` block at the top. To
update, change the two values; GitHub shows the digest of each asset on the release page.
Check that `pdfium-render` still works with the new build before tagging.

To try the packaging by hand, unpack pdfium into `pdfium/` (it is ignored by git), run
`cargo build --release`, then `cargo deb --no-build` and `cargo generate-rpm`.
