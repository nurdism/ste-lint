//! `ste-lint` checks that Markdown documentation obeys ASD-STE100 Simplified
//! Technical English, Issue 9.
//!
//! `README.md` gives the rules that this tool applies, and the rules that a
//! person must check.

mod dict;
mod md;
mod rules;
mod text;

use dict::Dictionary;
use rules::{Checker, Finding, Limits, Severity};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
ste-lint: an ASD-STE100 Simplified Technical English checker

USAGE:
    ste-lint [OPTIONS] <PATH>...

ARGS:
    <PATH>...    Markdown files, or directories to search for them (default: .)

COMMANDS:
    ste-lint extract <SPEC.pdf> [-o FILE]
                        Make the dictionary file from your copy of the
                        ASD-STE100 Issue 9 specification (default FILE:
                        ste-dictionary.tsv)

OPTIONS:
    --dictionary <FILE> The dictionary file. Without it: the file in the
                        STE_LINT_DICTIONARY variable, or ste-dictionary.tsv
    --strict            Report an unknown word as an error, not a warning
    --voice             Report a passive voice construction that has no agent.
                        Rule 3.3 permits a past participle as an adjective, thus
                        most of these reports are correct text. Use this option
                        for a review of the voice alone.
    --warnings-as-errors
                        Give a failure exit code when only warnings occur
    --terms <FILE>      The technical noun list. Without it, no technical noun is known
    --no-long-dash      Report the long dash (U+2014) as an error. It joins two
                        sentences as a semicolon does, but ASD-STE100 does not
                        name it
    --exclude <PATH>    Do not check the files in this directory (repeat for more)
    --quiet             Print only the summary
    --stats             Print the dictionary size and stop
    -h, --help          Print this text
";

/// The dictionary file when no option and no variable names one. `ste-lint
/// extract` writes this file by default.
const DEFAULT_DICTIONARY: &str = "ste-dictionary.tsv";

struct Options {
    paths: Vec<PathBuf>,
    dictionary: Option<PathBuf>,
    long_dash: bool,
    terms: Option<PathBuf>,
    excludes: Vec<PathBuf>,
    strict: bool,
    voice: bool,
    warnings_as_errors: bool,
    quiet: bool,
    stats: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        paths: Vec::new(),
        dictionary: None,
        long_dash: false,
        terms: None,
        excludes: Vec::new(),
        strict: false,
        voice: false,
        warnings_as_errors: false,
        quiet: false,
        stats: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                let mut report = Report::new();
                report.line(format_args!("{}", USAGE.trim_end()));
                std::process::exit(report.finish(0).into());
            }
            "--strict" => opts.strict = true,
            "--voice" => opts.voice = true,
            "--warnings-as-errors" => opts.warnings_as_errors = true,
            "--quiet" => opts.quiet = true,
            "--stats" => opts.stats = true,
            "--no-long-dash" => opts.long_dash = true,
            "--dictionary" => {
                let value = args.next().ok_or("--dictionary needs a file path")?;
                opts.dictionary = Some(PathBuf::from(value));
            }
            "--terms" => {
                let value = args.next().ok_or("--terms needs a file path")?;
                opts.terms = Some(PathBuf::from(value));
            }
            "--exclude" => {
                let value = args.next().ok_or("--exclude needs a path")?;
                opts.excludes.push(PathBuf::from(value));
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option: {other}"));
            }
            other => opts.paths.push(PathBuf::from(other)),
        }
    }
    if opts.paths.is_empty() && !opts.stats {
        opts.paths.push(PathBuf::from("."));
    }
    Ok(opts)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(message) => {
            eprintln!("ste-lint: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    // WASI has no current directory of its own. The Node wrapper gives the
    // directory of the shell in PWD, so a relative path means the same thing
    // as in a native build.
    #[cfg(target_os = "wasi")]
    if let Some(directory) = std::env::var_os("PWD")
        && let Err(e) = std::env::set_current_dir(&directory)
    {
        eprintln!(
            "ste-lint: cannot open the directory {}: {e}",
            PathBuf::from(directory).display()
        );
        return ExitCode::from(2);
    }

    let dictionary_path = opts
        .dictionary
        .clone()
        .or_else(|| std::env::var_os("STE_LINT_DICTIONARY").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DICTIONARY));
    let dictionary = match Dictionary::load(&dictionary_path) {
        Ok(dictionary) => dictionary,
        Err(message) => {
            eprintln!(
                "ste-lint: {message}\n\nste-lint needs the ASD-STE100 dictionary. ASD owns its copyright, thus this tool does not contain it.\nMake it one time from your copy of the specification:\n\n    ste-lint extract ASD-STE100_ISSUE9.pdf\n"
            );
            return ExitCode::from(2);
        }
    };
    let mut report = Report::new();
    if opts.stats {
        report.line(format_args!(
            "ASD-STE100 Issue 9 dictionary: {} entries, {} approved",
            dictionary.entry_count(),
            dictionary.approved_count()
        ));
        return report.finish(0).into();
    }

    let technical = match opts.terms.as_deref().map_or(Ok(HashSet::new()), load_terms) {
        Ok(terms) => terms,
        Err(message) => {
            eprintln!("ste-lint: {message}");
            return ExitCode::from(2);
        }
    };
    let mut files = Vec::new();
    for path in &opts.paths {
        if let Err(message) = collect(path, &opts.excludes, &mut files) {
            eprintln!("ste-lint: {message}");
            return ExitCode::from(2);
        }
    }
    files.sort();

    if files.is_empty() {
        eprintln!("ste-lint: no Markdown file found");
        return ExitCode::from(2);
    }

    let mut errors = 0usize;
    let mut warnings = 0usize;

    for file in &files {
        let source = match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ste-lint: cannot read {}: {e}", file.display());
                errors += 1;
                continue;
            }
        };
        let doc = md::parse(&source);
        let checker = Checker {
            dict: &dictionary,
            technical: &technical,
            limits: Limits::default(),
            procedural: doc.procedural,
            strict: opts.strict,
            voice: opts.voice,
            long_dash: opts.long_dash,
        };
        let mut findings: Vec<Finding> = doc.blocks.iter().flat_map(|block| checker.check_block(block)).collect();
        findings.sort_by_key(|f| (f.line, f.rule));

        for finding in &findings {
            match finding.severity {
                Severity::Error => errors += 1,
                Severity::Warning => warnings += 1,
            }
            if !opts.quiet {
                report.line(format_args!(
                    "{}:{}: {}: [{}] {}\n    {}",
                    file.display(),
                    finding.line,
                    finding.severity.label(),
                    finding.rule,
                    finding.message,
                    finding.excerpt
                ));
            }
        }
    }

    report.line(format_args!(
        "\nste-lint: {} file(s), {errors} error(s), {warnings} warning(s)",
        files.len()
    ));

    let code = if errors > 0 || (opts.warnings_as_errors && warnings > 0) {
        1
    } else {
        0
    };
    report.finish(code).into()
}

/// The report on stdout.
///
/// `println!` panics when stdout is closed, for example when `| head` stops
/// reading. The panic gives exit code 101, and its message is lost when stderr
/// goes to the same closed pipe. This writer stops at the first write error,
/// and the exit code stays the result of the check.
struct Report {
    out: std::io::StdoutLock<'static>,
    failed: Option<std::io::Error>,
}

impl Report {
    fn new() -> Self {
        Report {
            out: std::io::stdout().lock(),
            failed: None,
        }
    }

    fn line(&mut self, args: std::fmt::Arguments) {
        if self.failed.is_none()
            && let Err(e) = self.out.write_fmt(args).and_then(|()| self.out.write_all(b"\n"))
        {
            self.failed = Some(e);
        }
    }

    /// Flushes the report, tells on stderr when a write failed, and gives `code`.
    fn finish(mut self, code: u8) -> u8 {
        if self.failed.is_none()
            && let Err(e) = self.out.flush()
        {
            self.failed = Some(e);
        }
        if let Some(e) = self.failed {
            let _ = writeln!(std::io::stderr(), "ste-lint: cannot write the report to stdout: {e}");
        }
        code
    }
}

/// Adds each Markdown file at `path`, or under it, to `out`. A path that can
/// not be read is an error, so a mistyped path does not pass with no check.
fn collect(path: &Path, excludes: &[PathBuf], out: &mut Vec<PathBuf>) -> Result<(), String> {
    if excludes.iter().any(|e| path.starts_with(e)) {
        return Ok(());
    }
    if path.is_file() {
        if path.extension().is_some_and(|e| e == "md") {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    let cannot_read = |e: std::io::Error| format!("cannot read {}: {e}", path.display());
    for entry in std::fs::read_dir(path).map_err(cannot_read)? {
        let entry = entry.map_err(cannot_read)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        collect(&entry.path(), excludes, out)?;
    }
    Ok(())
}

/// Reads the technical noun list. Rules 1.5, 1.6, and 1.12 permit a technical
/// noun and a technical verb that the dictionary does not hold.
fn load_terms(path: &Path) -> Result<HashSet<String>, String> {
    let mut out = HashSet::new();
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    for line in text.lines() {
        let term = line.split('#').next().unwrap_or("").trim().to_lowercase();
        if term.is_empty() {
            continue;
        }
        out.insert(term.clone());
        // A technical noun also occurs in its plural form.
        if !term.ends_with('s') {
            out.insert(format!("{term}s"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{collect, load_terms};
    use std::path::PathBuf;

    #[test]
    fn collect_skips_an_excluded_directory() {
        let root = std::env::temp_dir().join(format!("ste-lint-exclude-{}", std::process::id()));
        std::fs::create_dir_all(root.join("books")).unwrap();
        std::fs::write(root.join("a.md"), "x").unwrap();
        std::fs::write(root.join("books/b.md"), "x").unwrap();

        let mut files = Vec::new();
        collect(&root, &[root.join("books")], &mut files).unwrap();
        assert_eq!(files, vec![root.join("a.md")]);

        let mut all: Vec<PathBuf> = Vec::new();
        collect(&root, &[], &mut all).unwrap();
        assert_eq!(all.len(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn collect_stops_on_a_path_that_is_not_there() {
        let missing = std::env::temp_dir().join(format!("ste-lint-missing-{}", std::process::id()));
        let error = collect(&missing, &[], &mut Vec::new()).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
    }

    #[test]
    fn load_terms_stops_on_a_file_that_is_not_there() {
        let missing = std::env::temp_dir().join(format!("ste-lint-terms-{}.txt", std::process::id()));
        let error = load_terms(&missing).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
    }
}
