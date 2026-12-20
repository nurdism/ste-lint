//! `ste-lint` checks that Markdown documentation obeys ASD-STE100 Simplified
//! Technical English, Issue 9.
//!
//! `README.md` gives the rules that this tool applies, and the rules that a
//! person must check.

mod config;
mod dict;
mod json;
mod md;
mod rules;
mod text;

use config::{Config, Format, Pattern};
use dict::Dictionary;
use rules::{Checker, Finding, Level, Severity};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
ste-lint: an ASD-STE100 Simplified Technical English checker

USAGE:
    ste-lint [OPTIONS] <PATH>...

ARGS:
    <PATH>...    Markdown files, or directories to search for them
                 (default: the \"paths\" of the configuration, or .)

COMMANDS:
    ste-lint extract [SPEC.pdf] [-o FILE] [--refresh]
                        Make the dictionary file from the ASD-STE100 Issue 9
                        specification. Without SPEC.pdf: download the PDF
                        from asd-ste100.org one time and keep it in the cache
                        (--refresh downloads it again). Default FILE:
                        ste-dictionary.tsv
    ste-lint init [--json|--js|--ts]
                        Write a configuration file in the current directory

OPTIONS:
    --config <FILE>     The configuration file. Without it: the first
                        .stelintrc, .stelintrc.{json,jsonc,js,mjs,cjs,ts,mts,cts},
                        ste-lint.config.*, or \"ste-lint\" key of package.json in
                        the current directory or a parent directory
    --no-config         Do not read a configuration file
    --print-config      Print the configuration that applies, as JSON, and stop
    --list-rules        Print each rule, its default level, and its subject
    --dictionary <FILE> The dictionary file. Without it: the file in the
                        STE_LINT_DICTIONARY variable, the \"dictionary\" of the
                        configuration, or ste-dictionary.tsv
    --file <FILE>       A Markdown file to check (repeat for more). It is
                        the same as a <PATH> argument
    --terms <FILE>      A technical term list (repeat for more)
    --rule <RULE>=<LEVEL>
                        Set the level of a rule: off, warning, or error
                        (repeat for more). Example: --rule STE-1.5=off
    --strict            Report an unknown word as an error (--rule STE-1.5=error)
    --voice             Report a passive voice construction that has no agent.
                        Rule 3.3 permits a past participle as an adjective, thus
                        most of these reports are correct text. Use this option
                        for a review of the voice alone.
    --no-long-dash      Report the long dash (U+2014) as an error
                        (--rule LONG-DASH=error)
    --procedural        Apply the procedural sentence limit to each file
    --warnings-as-errors
                        Give a failure exit code when only warnings occur
    --exclude <PATH>    Do not check this file or directory, or the paths that
                        this glob matches (repeat for more)
    --format <FORMAT>   text (default), json, or github
    --quiet             Print only the summary
    --no-dictionary     Check with no dictionary. Only the rules that need no
                        dictionary apply: rules 1.1, 1.5, and 1.6 do not
    --stats             Print the dictionary size and stop
    -h, --help          Print this text
";

/// The dictionary file when no option and no variable names one. `ste-lint
/// extract` writes this file by default.
const DEFAULT_DICTIONARY: &str = "ste-dictionary.tsv";

#[derive(Default)]
struct Options {
    paths: Vec<PathBuf>,
    config: Option<PathBuf>,
    no_config: bool,
    print_config: bool,
    list_rules: bool,
    dictionary: Option<PathBuf>,
    no_dictionary: bool,
    terms: Vec<PathBuf>,
    rules: Vec<(&'static str, Level)>,
    excludes: Vec<String>,
    format: Option<Format>,
    strict: bool,
    voice: bool,
    long_dash: bool,
    procedural: bool,
    warnings_as_errors: bool,
    quiet: bool,
    stats: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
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
            "--procedural" => opts.procedural = true,
            "--no-config" => opts.no_config = true,
            "--no-dictionary" => opts.no_dictionary = true,
            "--print-config" => opts.print_config = true,
            "--list-rules" => opts.list_rules = true,
            "--config" => opts.config = Some(PathBuf::from(value("--config")?)),
            "--dictionary" => opts.dictionary = Some(PathBuf::from(value("--dictionary")?)),
            "--terms" => opts.terms.push(PathBuf::from(value("--terms")?)),
            "--exclude" => opts.excludes.push(value("--exclude")?),
            "--file" => opts.paths.push(PathBuf::from(value("--file")?)),
            "--format" => {
                let text = value("--format")?;
                opts.format =
                    Some(Format::parse(&text).ok_or(format!("--format: \"{text}\" is not text, json, or github"))?);
            }
            "--rule" => {
                let text = value("--rule")?;
                let (name, level) = text
                    .split_once('=')
                    .ok_or(format!("--rule: \"{text}\" is not RULE=LEVEL"))?;
                let id = rules::rule_id(name).ok_or(format!("--rule: \"{name}\" is not a rule, see --list-rules"))?;
                let level = Level::parse(level).ok_or(format!("--rule: \"{level}\" is not off, warning, or error"))?;
                opts.rules.push((id, level));
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option: {other}"));
            }
            other => opts.paths.push(PathBuf::from(other)),
        }
    }
    Ok(opts)
}

/// Reads the configuration: from `--config`, or from the Node command, which
/// finds the file and gives it as JSON.
fn load_config(opts: &Options, cwd: &Path) -> Result<Config, String> {
    if opts.no_config {
        return Ok(Config::default());
    }
    let (text, source) = if let Some(file) = &opts.config {
        let file = config::absolute(cwd, file);
        let text = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        (text, file)
    } else if let Ok(text) = std::env::var("STE_LINT_CONFIG_JSON") {
        let source = std::env::var_os("STE_LINT_CONFIG_PATH")
            .map(|p| config::absolute(cwd, Path::new(&p)))
            .unwrap_or_else(|| cwd.join("(configuration)"));
        (text, source)
    } else {
        return Ok(Config::default());
    };
    let base = source.parent().unwrap_or(cwd).to_path_buf();
    let value = json::parse(&text).map_err(|e| format!("{}: {e}", source.display()))?;
    Config::from_json(&value, &base, Some(source.clone())).map_err(|e| format!("{}: {e}", source.display()))
}

/// Puts the options of the command line over the configuration.
fn apply_options(config: &mut Config, opts: &Options, cwd: &Path) {
    if opts.strict {
        config.strict = true;
        config.rules.insert("STE-1.5", Level::Error);
    }
    if opts.long_dash {
        config.rules.insert("LONG-DASH", Level::Error);
    }
    config.rules.extend(opts.rules.iter().copied());
    config.voice |= opts.voice;
    config.procedural |= opts.procedural;
    config.warnings_as_errors |= opts.warnings_as_errors;
    config.quiet |= opts.quiet;
    if let Some(format) = opts.format {
        config.format = format;
    }
    config
        .exclude
        .extend(opts.excludes.iter().map(|p| Pattern::new(p, cwd)));
    config
        .terms_files
        .extend(opts.terms.iter().map(|p| config::absolute(cwd, p)));
    // `--no-dictionary` has precedence. Then a dictionary from the command
    // line or the variable turns the dictionary on again, also when the
    // configuration gives `"dictionary": false`.
    if opts.no_dictionary {
        config.use_dictionary = false;
    } else if let Some(dictionary) = &opts.dictionary {
        config.dictionary = Some(config::absolute(cwd, dictionary));
        config.use_dictionary = true;
    } else if let Some(dictionary) = std::env::var_os("STE_LINT_DICTIONARY") {
        config.dictionary = Some(config::absolute(cwd, Path::new(&dictionary)));
        config.use_dictionary = true;
    } else if config.dictionary.is_none() && config.use_dictionary {
        config.dictionary = Some(cwd.join(DEFAULT_DICTIONARY));
    }
    if !opts.paths.is_empty() {
        config.paths = opts.paths.clone();
    } else if config.paths.is_empty() {
        config.paths = vec![PathBuf::from(".")];
    }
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
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));

    let mut report = Report::new();
    if opts.list_rules {
        for rule in rules::RULES {
            report.line(format_args!("{:<10} {:<8} {}", rule.id, rule.default, rule.subject));
        }
        return report.finish(0).into();
    }

    let mut config = match load_config(&opts, &cwd) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("ste-lint: {message}");
            return ExitCode::from(2);
        }
    };
    apply_options(&mut config, &opts, &cwd);

    if opts.print_config {
        report.line(format_args!("{}", json::pretty(&config.to_json())));
        return report.finish(0).into();
    }

    let dictionary = if config.use_dictionary {
        let dictionary_path = config
            .dictionary
            .clone()
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DICTIONARY));
        match Dictionary::load(&dictionary_path) {
            Ok(dictionary) => dictionary,
            Err(message) => {
                eprintln!(
                    "ste-lint: {message}\n\nste-lint needs the ASD-STE100 dictionary. ASD owns its copyright, thus this tool does not contain it.\nMake it one time. This command downloads the specification from asd-ste100.org:\n\n    ste-lint extract\n\nOr make it from your copy of the specification:\n\n    ste-lint extract ASD-STE100_ISSUE9.pdf\n\nTo check only the rules that need no dictionary, use --no-dictionary.\n"
                );
                return ExitCode::from(2);
            }
        }
    } else if opts.stats {
        eprintln!("ste-lint: --stats needs a dictionary, and the dictionary is off");
        return ExitCode::from(2);
    } else {
        Dictionary::empty()
    };
    if opts.stats {
        report.line(format_args!(
            "ASD-STE100 Issue 9 dictionary: {} entries, {} approved",
            dictionary.entry_count(),
            dictionary.approved_count()
        ));
        return report.finish(0).into();
    }

    let mut technical = HashSet::new();
    for term in &config.terms {
        add_term(&mut technical, term);
    }
    for file in &config.terms_files {
        if let Err(message) = load_terms(file, &mut technical) {
            eprintln!("ste-lint: {message}");
            return ExitCode::from(2);
        }
    }

    let mut files = Vec::new();
    for path in &config.paths {
        if let Err(message) = collect(path, &cwd, &config, true, &mut files) {
            eprintln!("ste-lint: {message}");
            return ExitCode::from(2);
        }
    }
    files.sort();
    files.dedup();

    if files.is_empty() {
        eprintln!("ste-lint: no Markdown file found");
        return ExitCode::from(2);
    }

    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut reported: Vec<(String, Finding)> = Vec::new();

    for (shown, absolute) in &files {
        let source = match std::fs::read_to_string(absolute) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ste-lint: cannot read {shown}: {e}");
                errors += 1;
                continue;
            }
        };
        let doc = md::parse(&source);
        let mut settings = config.for_file(&config::slashes(absolute));
        for name in &doc.disabled {
            match rules::rule_id(name) {
                Some(id) => {
                    settings.rules.insert(id, Level::Off);
                }
                None => eprintln!("ste-lint: {shown}: \"{name}\" in a disable marker is not a rule"),
            }
        }
        let checker = Checker {
            dict: &dictionary,
            technical: &technical,
            lists: &config.lists,
            words: &config.words,
            limits: settings.limits,
            approval: config.use_dictionary,
            procedural: doc.procedural || settings.procedural,
            voice: settings.voice,
        };
        let mut findings: Vec<Finding> = doc
            .blocks
            .iter()
            .flat_map(|block| checker.check_block(block))
            .filter_map(|mut f| {
                f.severity = rules::resolve(&f, &settings.rules)?;
                Some(f)
            })
            .collect();
        findings.sort_by_key(|f| (f.line, f.rule));

        for finding in findings {
            match finding.severity {
                Severity::Error => errors += 1,
                Severity::Warning => warnings += 1,
            }
            match config.format {
                Format::Text if !config.quiet => report.line(format_args!(
                    "{shown}:{}: {}: [{}] {}\n    {}",
                    finding.line,
                    finding.severity.label(),
                    finding.rule,
                    finding.message,
                    finding.excerpt
                )),
                Format::Github if !config.quiet => report.line(format_args!(
                    "::{} file={},line={},title={}::{}",
                    if finding.severity == Severity::Error {
                        "error"
                    } else {
                        "warning"
                    },
                    github_property(shown),
                    finding.line,
                    github_property(&format!("ste-lint {}", finding.rule)),
                    github_data(&format!("{} ({})", finding.message, finding.excerpt))
                )),
                Format::Json => reported.push((shown.clone(), finding)),
                _ => {}
            }
        }
    }

    if config.format == Format::Json {
        let findings = reported
            .iter()
            .map(|(file, f)| {
                let mut o = json::Object::new();
                o.insert("file".into(), json::Value::Str(file.clone()));
                o.insert("line".into(), json::Value::Int(f.line as i64));
                o.insert("severity".into(), json::Value::Str(f.severity.label().into()));
                o.insert("rule".into(), json::Value::Str(f.rule.into()));
                o.insert("message".into(), json::Value::Str(f.message.clone()));
                o.insert("excerpt".into(), json::Value::Str(f.excerpt.clone()));
                json::Value::Object(o)
            })
            .collect();
        let mut root = json::Object::new();
        root.insert("files".into(), json::Value::Int(files.len() as i64));
        root.insert("dictionary".into(), json::Value::Bool(config.use_dictionary));
        root.insert("errors".into(), json::Value::Int(errors as i64));
        root.insert("warnings".into(), json::Value::Int(warnings as i64));
        root.insert("findings".into(), json::Value::Array(findings));
        report.line(format_args!("{}", json::pretty(&json::Value::Object(root))));
    } else {
        report.line(format_args!(
            "\nste-lint: {} file(s), {errors} error(s), {warnings} warning(s)",
            files.len()
        ));
        if !config.use_dictionary {
            report.line(format_args!(
                "ste-lint: no dictionary, thus rules 1.1, 1.5, and 1.6 did not apply"
            ));
        }
    }

    let code = if errors > 0 || (config.warnings_as_errors && warnings > 0) {
        1
    } else {
        0
    };
    report.finish(code).into()
}

/// A value for a property of a GitHub Actions workflow command.
fn github_property(text: &str) -> String {
    github_data(text).replace(':', "%3A").replace(',', "%2C")
}

/// The message of a GitHub Actions workflow command.
fn github_data(text: &str) -> String {
    text.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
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

/// Adds each Markdown file at `path`, or under it, to `out`, as the path to
/// show and the absolute path. A path that can not be read is an error, so a
/// mistyped path does not pass with no check. A file that the command line
/// names is checked, whatever its extension.
fn collect(
    path: &Path,
    cwd: &Path,
    config: &Config,
    named: bool,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let absolute = config::absolute(cwd, path);
    if config.is_excluded(&config::slashes(&absolute)) {
        return Ok(());
    }
    if path.is_file() {
        if named || config.has_extension(path) {
            let shown = match absolute.strip_prefix(cwd) {
                Ok(relative) if path.is_absolute() => relative.to_path_buf(),
                _ => path.to_path_buf(),
            };
            let shown: PathBuf = shown
                .components()
                .filter(|c| *c != std::path::Component::CurDir)
                .collect();
            out.push((config::slashes(&shown), absolute));
        }
        return Ok(());
    }
    let cannot_read = |e: std::io::Error| format!("cannot read {}: {e}", path.display());
    for entry in std::fs::read_dir(path).map_err(cannot_read)? {
        let entry = entry.map_err(cannot_read)?;
        let child = entry.path();
        if child.is_dir() && config.skips_dir(&entry.file_name().to_string_lossy()) {
            continue;
        }
        collect(&child, cwd, config, false, out)?;
    }
    Ok(())
}

/// Adds a technical term, and its plural form.
fn add_term(out: &mut HashSet<String>, term: &str) {
    let term = term.trim().to_lowercase();
    if term.is_empty() {
        return;
    }
    // A technical noun also occurs in its plural form.
    if !term.ends_with('s') {
        out.insert(format!("{term}s"));
    }
    out.insert(term);
}

/// Reads a technical term list. Rules 1.5, 1.6, and 1.12 permit a technical
/// noun and a technical verb that the dictionary does not hold.
fn load_terms(path: &Path, out: &mut HashSet<String>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    for line in text.lines() {
        add_term(out, line.split('#').next().unwrap_or(""));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{collect, load_terms};
    use crate::config::{Config, Pattern};
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    fn files(root: &Path, config: &Config) -> Vec<PathBuf> {
        let mut out = Vec::new();
        collect(root, Path::new("/"), config, true, &mut out).unwrap();
        let mut paths: Vec<PathBuf> = out.into_iter().map(|(_, p)| p).collect();
        paths.sort();
        paths
    }

    #[test]
    fn collect_skips_an_excluded_directory() {
        let root = std::env::temp_dir().join(format!("ste-lint-exclude-{}", std::process::id()));
        std::fs::create_dir_all(root.join("books")).unwrap();
        std::fs::write(root.join("a.md"), "x").unwrap();
        std::fs::write(root.join("books/b.md"), "x").unwrap();

        let mut config = Config::default();
        assert_eq!(files(&root, &config).len(), 2);
        config.exclude.push(Pattern::new("books", &root));
        assert_eq!(files(&root, &config), vec![root.join("a.md")]);
        config.exclude = vec![Pattern::new("**/b.md", &root)];
        assert_eq!(files(&root, &config), vec![root.join("a.md")]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn collect_stops_on_a_path_that_is_not_there() {
        let missing = std::env::temp_dir().join(format!("ste-lint-missing-{}", std::process::id()));
        let error = collect(&missing, Path::new("/"), &Config::default(), true, &mut Vec::new()).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
    }

    #[test]
    fn load_terms_stops_on_a_file_that_is_not_there() {
        let missing = std::env::temp_dir().join(format!("ste-lint-terms-{}.txt", std::process::id()));
        let error = load_terms(&missing, &mut HashSet::new()).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
    }
}
