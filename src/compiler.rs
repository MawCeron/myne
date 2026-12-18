// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs `pdfmom` and parses the diagnostics groff writes to stderr.
//!
//! Plain `std`: no GUI toolkit, so the parser can be unit tested without a
//! display and the module works on Linux, macOS and Windows.

use crate::i18n::{self, Key};
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use regex::Regex;

/// How serious a line of `pdfmom` output is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// One line of compiler output, parsed as far as possible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Program that reported it (`troff`, `tbl`, `gropdf`, `mom`, …).
    pub program: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub message: String,
}

impl Diagnostic {
    fn info(text: &str) -> Self {
        Self {
            severity: Severity::Info,
            program: None,
            file: None,
            line: None,
            message: text.to_owned(),
        }
    }
}

/// `troff:file.mom:12: warning: message` (the program prefix is optional,
/// and older groff versions put a space after it).
fn located_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^(?:(?P<prog>[^\s:]+):\s*)?(?P<file>[^\s:][^:]*):(?P<line>\d+):(?:\d+:)?\s*(?:(?P<sev>fatal error|error|warning|note|debug)(?:\s*\[[^\]]*\])?:\s*)?(?P<msg>.*)$",
        )
        .expect("located diagnostic regex is valid")
    })
}

/// `/usr/bin/gropdf: warning: message` or `/usr/bin/gropdf:doc.mom: warning:
/// message` (no line number).
fn program_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^(?P<prog>[^\s:]+)(?::(?P<file>[^\s:][^:]*))?:\s*(?P<sev>fatal error|error|warning|note|debug)(?:\s*\[[^\]]*\])?:\s*(?P<msg>.*)$",
        )
        .expect("program diagnostic regex is valid")
    })
}

/// Messages from the mom macros: `[mom]: Font style "ZZ" at line 5 …`.
fn mom_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\[mom\]:?\s*(?P<msg>.*)$").expect("mom regex is valid"))
}

fn mom_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\bline (\d+)").expect("mom line regex is valid"))
}

fn mom_file_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:^|\bof |\bAborting )'([^']+)'").expect("mom file regex is valid")
    })
}

fn severity_from(keyword: Option<&str>) -> Severity {
    match keyword {
        Some("warning") => Severity::Warning,
        Some("note") | Some("debug") => Severity::Info,
        // `error`, `fatal error`, or a located message without a keyword.
        _ => Severity::Error,
    }
}

/// `/usr/bin/gropdf` → `gropdf`.
fn program_name(raw: &str) -> String {
    raw.rsplit('/').next().unwrap_or(raw).to_owned()
}

/// Parses one line of `pdfmom` stderr. Blank lines yield `None`; lines that
/// are not recognised come back as [`Severity::Info`] with the raw text.
pub fn parse_line(line: &str) -> Option<Diagnostic> {
    let line = line.trim_end();
    if line.trim().is_empty() {
        return None;
    }
    // Continuation lines (eqn context, wrapped mom messages) are indented.
    if line.starts_with(char::is_whitespace) {
        return Some(Diagnostic::info(line.trim()));
    }

    if let Some(caps) = mom_re().captures(line) {
        let message = caps["msg"].to_owned();
        let severity = if message.contains("deprecated") {
            Severity::Warning
        } else {
            Severity::Error
        };
        return Some(Diagnostic {
            severity,
            program: Some("mom".into()),
            file: mom_file_re().captures(&message).map(|c| c[1].to_owned()),
            line: mom_line_re()
                .captures(&message)
                .and_then(|c| c[1].parse().ok()),
            message,
        });
    }

    if let Some(caps) = located_re().captures(line) {
        return Some(Diagnostic {
            severity: severity_from(caps.name("sev").map(|m| m.as_str())),
            program: caps.name("prog").map(|m| program_name(m.as_str())),
            file: Some(caps["file"].to_owned()),
            line: caps["line"].parse().ok(),
            message: caps["msg"].to_owned(),
        });
    }

    if let Some(caps) = program_re().captures(line) {
        return Some(Diagnostic {
            severity: severity_from(caps.name("sev").map(|m| m.as_str())),
            program: Some(program_name(&caps["prog"])),
            file: caps.name("file").map(|m| m.as_str().to_owned()),
            line: None,
            message: caps["msg"].to_owned(),
        });
    }

    Some(Diagnostic::info(line))
}

#[derive(Debug, thiserror::Error)]
pub enum CompileError {
    #[error("{}", i18n::t(Key::EmptyCommand))]
    EmptyCommand,
    #[error("{}", i18n::fill(Key::InvalidCommand, &[("error", .0.as_str())]))]
    InvalidCommand(String),
    #[error("{}", i18n::fill(Key::InvalidSource, &[("path", .0.as_str())]))]
    InvalidSource(String),
    #[error("{}", i18n::fill(Key::SpawnFailed, &[("error", &.0.to_string())]))]
    Spawn(std::io::Error),
    #[error("{}", i18n::fill(Key::WaitFailed, &[("error", &.0.to_string())]))]
    Wait(std::io::Error),
    #[error("{}", i18n::fill(Key::PutPdf, &[("error", &.0.to_string())]))]
    Io(#[from] std::io::Error),
}

/// Compiler settings, independent from where they are stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileOptions {
    /// Command line, parsed with shell rules (e.g. `pdfmom` or `pdfmom -k`).
    pub command: String,
    /// Extra font folders for groff, separated as `PATH` is; may be empty.
    pub font_path: String,
    pub tbl: bool,
    pub eqn: bool,
    pub pic: bool,
    pub refer: bool,
}

/// Builds the argument vector: the configured command, `-k` so the source
/// is read as UTF-8, the preprocessor flags and finally the file name.
pub fn build_argv(
    options: &CompileOptions,
    file_name: &OsStr,
) -> Result<Vec<OsString>, CompileError> {
    if options.command.trim().is_empty() {
        return Err(CompileError::EmptyCommand);
    }
    let mut argv: Vec<OsString> = shlex::split(&options.command)
        .ok_or_else(|| CompileError::InvalidCommand("unbalanced quotes".into()))?
        .into_iter()
        .map(OsString::from)
        .collect();
    if argv.is_empty() {
        return Err(CompileError::EmptyCommand);
    }
    let mut push_flag = |flag: &str| {
        if !argv.iter().any(|a| a == flag) {
            argv.push(flag.into());
        }
    };
    push_flag("-k");
    for (enabled, flag) in [
        (options.tbl, "-t"),
        (options.eqn, "-e"),
        (options.pic, "-p"),
        (options.refer, "-R"),
    ] {
        if enabled {
            push_flag(flag);
        }
    }
    argv.push(file_name.to_owned());
    Ok(argv)
}

/// The `fonts` folder (the one that holds `devpdf/`) of the project a document belongs to: the first of its
/// folder and the ones above it that has one. groff reads fonts only from its own description files, so a
/// document that uses a family of its own needs that folder in `GROFF_FONT_PATH`.
pub fn project_fonts(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().map(|d| d.join("fonts")).find(|f| f.join("devpdf").is_dir())
}

/// Returns the program of the command line, if it can be found in `PATH`
/// (or, for a path, if it exists).
#[allow(dead_code)] // the missing-compiler notice comes with the preferences
pub fn find_program(command: &str) -> Option<PathBuf> {
    let argv = shlex::split(command)?;
    which::which(argv.first()?).ok()
}

/// Handle used to cancel a running compilation. Shared between threads.
#[derive(Debug, Default)]
pub struct Job {
    cancelled: AtomicBool,
    /// Process id of `pdfmom`, 0 until it is spawned.
    pid: AtomicU32,
}

impl Job {
    pub fn new() -> Self {
        Self::default()
    }

    /// Kills `pdfmom` and everything it started (groff, troff, gropdf…).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        let pid = self.pid.load(Ordering::SeqCst);
        if pid != 0 {
            kill_tree(pid);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

#[cfg(unix)]
fn kill_tree(pid: u32) {
    // SAFETY: plain syscall; the child was started as leader of its own
    // process group (`process_group(0)`), so `-pid` is that group.
    unsafe {
        libc::kill(-(pid as i32), libc::SIGTERM);
    }
}

// ponytail: taskkill ends the tree by walking parent ids; a Job Object would
// also catch orphans. Switch if a stray groff process ever survives a cancel.
#[cfg(windows)]
fn kill_tree(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[derive(Debug, Clone)]
pub struct CompileRequest {
    pub source: PathBuf,
    pub options: CompileOptions,
}

#[derive(Debug, Clone)]
pub struct Report {
    /// The PDF was produced and moved into place.
    pub success: bool,
    pub pdf: PathBuf,
    pub errors: usize,
    pub warnings: usize,
    /// Exit status, or `None` if the process was killed by a signal.
    pub exit_status: Option<i32>,
    pub elapsed: Duration,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Finished(Report),
    Cancelled,
}

/// Where the PDF for `source` is written: same directory, `.pdf` extension.
pub fn pdf_path(source: &Path) -> PathBuf {
    source.with_extension("pdf")
}

fn temp_path(dir: &Path, stem: &OsStr) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = OsString::from(".");
    name.push(stem);
    name.push(format!(".myne-{}-{n}.pdf.part", std::process::id()));
    dir.join(name)
}

/// Compiles `request.source` with `pdfmom`, calling `on_diagnostic` for each
/// line of stderr as it arrives. Blocks until the process ends: run it on a
/// worker thread.
///
/// The PDF is written to a temporary file next to the source and renamed over
/// `<name>.pdf` only if the compilation succeeds, so a failed run keeps the
/// previous PDF. Errors are counted and reported, but a PDF that came out with
/// status 0 is the result: groff complains about things (a font without a
/// `spacewidth`, say) that do not stop the document.
pub fn run(
    request: &CompileRequest,
    job: &Job,
    mut on_diagnostic: impl FnMut(&Diagnostic),
) -> Result<Outcome, CompileError> {
    let start = Instant::now();
    let source = &request.source;
    let invalid = || CompileError::InvalidSource(source.display().to_string());
    let dir = source
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .ok_or_else(invalid)?;
    let file_name = source.file_name().ok_or_else(invalid)?;
    let stem = source.file_stem().ok_or_else(invalid)?;
    let pdf = pdf_path(source);
    if pdf == *source {
        return Err(invalid());
    }

    let argv = build_argv(&request.options, file_name)?;
    let tmp = temp_path(dir, stem);

    let mut command = Command::new(&argv[0]);
    // the project's fonts first, then the ones from the preferences, then whatever the environment had
    let mut paths: Vec<PathBuf> = project_fonts(dir).into_iter().collect();
    paths.extend(std::env::split_paths(&request.options.font_path).filter(|p| !p.as_os_str().is_empty()));
    if !paths.is_empty() {
        paths.extend(std::env::var_os("GROFF_FONT_PATH").iter().flat_map(std::env::split_paths));
        if let Ok(joined) = std::env::join_paths(paths) {
            command.env("GROFF_FONT_PATH", joined);
        }
    }
    command
        .args(&argv[1..])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(std::fs::File::create(&tmp)?))
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        // Own process group, so `Job::cancel` can kill pdfmom and its children.
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(err) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(CompileError::Spawn(err));
        }
    };
    job.pid.store(child.id(), Ordering::SeqCst);
    if job.is_cancelled() {
        job.cancel();
    }

    let mut errors = 0;
    let mut warnings = 0;
    if let Some(stderr) = child.stderr.take() {
        // Bytes, not `lines()`: a stray non-UTF-8 byte must not stop the
        // reading, or the child could block on a full pipe.
        for raw in BufReader::new(stderr).split(b'\n') {
            let Ok(raw) = raw else { break };
            let line = String::from_utf8_lossy(&raw);
            if let Some(diag) = parse_line(&line) {
                match diag.severity {
                    Severity::Error => errors += 1,
                    Severity::Warning => warnings += 1,
                    Severity::Info => {}
                }
                on_diagnostic(&diag);
            }
        }
    }

    let waited = child.wait();
    if job.is_cancelled() {
        let _ = std::fs::remove_file(&tmp);
        return Ok(Outcome::Cancelled);
    }
    let status = match waited {
        Ok(status) => status,
        Err(err) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(CompileError::Wait(err));
        }
    };

    let exit_status = status.code();
    let produced = std::fs::metadata(&tmp)
        .map(|m| m.len() > 0)
        .unwrap_or(false);
    // a PDF came out: that is the result, whatever groff complained about on the way
    let success = exit_status == Some(0) && produced;
    if success {
        if let Err(err) = std::fs::rename(&tmp, &pdf) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.into());
        }
    } else {
        let _ = std::fs::remove_file(&tmp);
    }

    Ok(Outcome::Finished(Report {
        success,
        pdf,
        errors,
        warnings,
        exit_status,
        elapsed: start.elapsed(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(
        sev: Severity,
        prog: Option<&str>,
        file: Option<&str>,
        line: Option<u32>,
        msg: &str,
    ) -> Diagnostic {
        Diagnostic {
            severity: sev,
            program: prog.map(Into::into),
            file: file.map(Into::into),
            line,
            message: msg.into(),
        }
    }

    // All samples below are real output of groff 1.23.0 (`pdfmom`).

    #[test]
    fn troff_warning() {
        assert_eq!(
            parse_line("troff:bad.mom:6: warning: cannot select font 'ZZ'"),
            Some(d(
                Severity::Warning,
                Some("troff"),
                Some("bad.mom"),
                Some(6),
                "cannot select font 'ZZ'"
            ))
        );
    }

    #[test]
    fn troff_error() {
        assert_eq!(
            parse_line(
                "troff:bad.mom:9: error: can't open 'noexiste.mom': No such file or directory"
            ),
            Some(d(
                Severity::Error,
                Some("troff"),
                Some("bad.mom"),
                Some(9),
                "can't open 'noexiste.mom': No such file or directory"
            ))
        );
    }

    #[test]
    fn troff_warning_in_macro_package() {
        let diag = parse_line(
            "troff:/usr/share/groff/1.23.0/tmac/om.tmac:20289: warning: macro 'PDFBOOKMARK.NAME' not defined",
        )
        .expect("parsed");
        assert_eq!(
            diag.file.as_deref(),
            Some("/usr/share/groff/1.23.0/tmac/om.tmac")
        );
        assert_eq!(diag.line, Some(20289));
        assert_eq!(diag.severity, Severity::Warning);
    }

    #[test]
    fn tbl_and_eqn_errors() {
        assert_eq!(
            parse_line("tbl:s.mom:7: error: invalid column classifier 'f'"),
            Some(d(
                Severity::Error,
                Some("tbl"),
                Some("s.mom"),
                Some(7),
                "invalid column classifier 'f'"
            ))
        );
        assert_eq!(
            parse_line("eqn:s.mom:3: error: syntax error"),
            Some(d(
                Severity::Error,
                Some("eqn"),
                Some("s.mom"),
                Some(3),
                "syntax error"
            ))
        );
    }

    #[test]
    fn program_without_location() {
        assert_eq!(
            parse_line("/usr/bin/gropdf: warning: failed to open PDF 'noexiste.pdf'"),
            Some(d(
                Severity::Warning,
                Some("gropdf"),
                None,
                None,
                "failed to open PDF 'noexiste.pdf'"
            ))
        );
        assert_eq!(
            parse_line("tbl: fatal error: can't open 'noexiste.mom': No such file or directory"),
            Some(d(
                Severity::Error,
                Some("tbl"),
                None,
                None,
                "can't open 'noexiste.mom': No such file or directory"
            ))
        );
    }

    #[test]
    fn program_with_file_but_no_line() {
        // Seen with `pdfmom -k`.
        assert_eq!(
            parse_line("/usr/bin/gropdf:bad.mom: warning: failed to open PDF 'noexiste.pdf'"),
            Some(d(
                Severity::Warning,
                Some("gropdf"),
                Some("bad.mom"),
                None,
                "failed to open PDF 'noexiste.pdf'"
            ))
        );
        // `.so` of a missing file on the last line: troff gives no location.
        assert_eq!(
            parse_line("troff: error: can't open 'noexiste.mom': No such file or directory"),
            Some(d(
                Severity::Error,
                Some("troff"),
                None,
                None,
                "can't open 'noexiste.mom': No such file or directory"
            ))
        );
    }

    #[test]
    fn mom_messages() {
        assert_eq!(
            parse_line("[mom]: Font style \"ZZ\" at line 5 has not been registered."),
            Some(d(
                Severity::Error,
                Some("mom"),
                None,
                Some(5),
                "Font style \"ZZ\" at line 5 has not been registered."
            ))
        );
        assert_eq!(
            parse_line("[mom]: Aborting 'r.mom' at FONT, line 5."),
            Some(d(
                Severity::Error,
                Some("mom"),
                Some("r.mom"),
                Some(5),
                "Aborting 'r.mom' at FONT, line 5."
            ))
        );
        assert_eq!(
            parse_line("[mom]: PRINTSTYLE missing.  Aborting 'm.mom'."),
            Some(d(
                Severity::Error,
                Some("mom"),
                Some("m.mom"),
                None,
                "PRINTSTYLE missing.  Aborting 'm.mom'."
            ))
        );
        let diag = parse_line("[mom]: 's.mom' contains tbl(1) data but '-t' flag is missing from")
            .expect("parsed");
        assert_eq!(diag.file.as_deref(), Some("s.mom"));
    }

    #[test]
    fn continuation_and_unknown_lines() {
        assert_eq!(
            parse_line(" context is"),
            Some(d(Severity::Info, None, None, None, "context is"))
        );
        assert_eq!(
            parse_line("\tx over >>> end of input <<<"),
            Some(d(
                Severity::Info,
                None,
                None,
                None,
                "x over >>> end of input <<<"
            ))
        );
        assert_eq!(
            parse_line("Aborting."),
            Some(d(Severity::Info, None, None, None, "Aborting."))
        );
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("   "), None);
    }

    #[test]
    fn older_groff_format_with_space() {
        let diag =
            parse_line("troff: doc.mom:3: warning: numeric expression expected").expect("parsed");
        assert_eq!(diag.program.as_deref(), Some("troff"));
        assert_eq!(diag.file.as_deref(), Some("doc.mom"));
        assert_eq!(diag.line, Some(3));
    }

    fn options(command: &str) -> CompileOptions {
        CompileOptions {
            command: command.into(),
            font_path: String::new(),
            tbl: false,
            eqn: false,
            pic: false,
            refer: false,
        }
    }

    #[test]
    fn argv_defaults_and_flags() {
        let argv = build_argv(&options("pdfmom"), OsStr::new("a b.mom")).expect("argv");
        assert_eq!(argv, ["pdfmom", "-k", "a b.mom"].map(OsString::from));

        let mut opts = options("pdfmom -k -wall");
        opts.tbl = true;
        opts.refer = true;
        let argv = build_argv(&opts, OsStr::new("x.mom")).expect("argv");
        assert_eq!(
            argv,
            ["pdfmom", "-k", "-wall", "-t", "-R", "x.mom"].map(OsString::from)
        );
    }

    #[test]
    fn argv_rejects_empty_command() {
        assert!(matches!(
            build_argv(&options("  "), OsStr::new("x.mom")),
            Err(CompileError::EmptyCommand)
        ));
    }

    #[test]
    fn pdf_next_to_source() {
        assert_eq!(
            pdf_path(Path::new("/tmp/doc.mom")),
            PathBuf::from("/tmp/doc.pdf")
        );
    }

    #[test]
    fn the_fonts_of_a_project_are_found_from_a_document_below_them() {
        let root = std::env::temp_dir().join(format!("myne-fonts-{}", std::process::id()));
        let below = root.join("cv").join("es");
        std::fs::create_dir_all(root.join("fonts").join("devpdf")).unwrap();
        std::fs::create_dir_all(&below).unwrap();
        assert_eq!(project_fonts(&below), Some(root.join("fonts")));
        std::fs::remove_dir_all(root.join("fonts").join("devpdf")).unwrap();
        assert_eq!(project_fonts(&below), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_pdf_that_came_out_is_a_success_even_with_errors_on_stderr() {
        let dir = std::env::temp_dir().join(format!("myne-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("a.mom");
        std::fs::write(&source, "").unwrap();
        let request = CompileRequest {
            source: source.clone(),
            options: options("sh -c 'echo \"troff:a.mom:1: error: boom\" >&2; echo pdf'"),
        };
        let Ok(Outcome::Finished(report)) = run(&request, &Job::new(), |_| {}) else { panic!("did not finish") };
        assert!(report.success && report.errors == 1);
        assert!(pdf_path(&source).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
