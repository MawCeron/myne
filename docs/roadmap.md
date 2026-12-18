# Roadmap

What each release holds. Nothing has been released yet; 0.1.0 is what the
`iced` branch builds today. The version on `main`, tagged `v0.1.0-rc1`, still
uses GTK.

## 0.1.0: editor, preview and log

Done on Linux. The code builds and passes its tests on Windows in CI, and
macOS is being checked. Packaging for both is not done.

- A window with an editor, a PDF preview and a collapsible compilation log,
  built with iced and drawn by software
- Tabs, open, save and save as, with a prompt before unsaved changes are lost
- Find, go to line and line wrapping, which can be turned off
- Compilation with `pdfmom` on save and with `F5`, one at a time, cancelling
  the previous run when a new save arrives
- The previous PDF stays when a compilation leaves none
- PDF preview with pdfium: fit to width, zoom, floating page and zoom controls,
  and the page and position kept across reloads
- groff's messages in the log as they arrive, by severity, with a jump to the
  line they name
- A check for `pdfmom` at startup, with an explanation when it is missing
- Fonts of the project found automatically, and more folders in Preferences
- Light and dark themes that follow the system, or a choice in Preferences
- An interface in English and Spanish, with a language picker in Preferences
- Preferences: compile on save, the command, the tbl, eqn, pic and refer
  preprocessors, the theme, line wrapping and the log

Still to do before 0.1.0 is released: libpdfium and groff on Windows and macOS,
and a package for each system.

## 0.2.0: writing comfort

- Syntax highlighting for mom: macro lines starting with `.`, the escapes
  `\*[...]` and `\[...]`, and the comments `\"` and `.\"`. `src/syntax.rs` has
  the place for it and no tokenizer yet.
- Completion of mom macros
- Recent files, and the size of the window and its panes remembered between
  sessions

## 0.3.0: working from the PDF

- Selecting and copying text in the PDF
- Clicking in the PDF to jump to the source. The first version searches the
  source for the text under the click. An exact mapping, with `\X'...'` markers
  in groff's intermediate output, is research and not promised.
- Recompiling when the file changes on disk outside Myne
