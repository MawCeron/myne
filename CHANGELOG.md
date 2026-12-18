# Changelog

All notable changes to this project are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-18

### Added

- Main window with an editor, a PDF preview and a collapsible compilation log.
- Tabs for several documents, with find, go to line and optional line wrapping
  (`Alt+Z` turns it on and off).
- Open, save and save as, asking before unsaved changes are lost.
- Compilation with `pdfmom` on save and with `F5`. A new save cancels the run
  in progress, and a run that leaves no PDF keeps the previous one.
- PDF preview drawn with pdfium that renders only the pages near the viewport,
  fits to the width by default, zooms with `Ctrl` and the wheel, and keeps the
  page and position across reloads. A page and zoom bar floats over it and
  fades in when the pointer moves.
- groff's messages in the log as they arrive, with severity, program, file and
  line. A message about the document jumps to its line, and the log can be
  copied.
- Fonts: a `fonts` folder with `devpdf/` next to the document or above it is
  given to groff, and Preferences takes more folders.
- Light and dark themes that follow the system, and
  a choice in Preferences.
- Preferences for the language, the theme, line wrapping, the log, compiling on
  save, the command, and the tbl, eqn, pic and refer preprocessors.
- A clear message when `pdfmom` or the pdfium library is missing.
- The interface in English and Spanish.
- An About screen with the version, which can be copied, and links to the mom
  documentation, the website and the issue tracker.
- Continuous integration that builds and tests on Linux.
- Packages for x86-64 Linux with pdfium inside: a `.tar.gz`, a `.deb` and an `.rpm`,
  built by a workflow when a version tag is pushed.

### Changed

- The interface moved from GTK 4 and libadwaita to iced, drawn by software.
  The PDF is drawn with pdfium in place of Poppler. Myne is for Linux only.
