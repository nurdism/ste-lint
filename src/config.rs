//! The configuration.
//!
//! The Node command finds the configuration file (`.stelintrc`,
//! `.stelintrc.json`, `.stelintrc.js`, `.stelintrc.ts`, `ste-lint.config.*`,
//! or the "ste-lint" key of `package.json`), loads it, and gives it to the
//! checker as JSON in `STE_LINT_CONFIG_JSON`. `STE_LINT_CONFIG_PATH` gives the
//! file. A relative path in the configuration starts at the directory of
//! that file.
//!
//! `docs/configuration.md` gives each key.

use crate::json::{self, Object, Value};
use crate::rules::{self, Level, Limits, Lists};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
    Github,
}

impl Format {
    pub fn parse(text: &str) -> Option<Format> {
        match text {
            "text" => Some(Format::Text),
            "json" => Some(Format::Json),
            "github" => Some(Format::Github),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Text => "text",
            Format::Json => "json",
            Format::Github => "github",
        }
    }
}

/// A path pattern. A pattern with no `*` and no `?` is a path: it matches
/// that file, or each file in that directory. Else it is a glob: `*` and `?`
/// match in one path segment, and `**` matches zero or more segments.
#[derive(Debug, Clone)]
pub struct Pattern {
    /// The pattern as the writer typed it.
    pub text: String,
    /// The absolute, normal form of the pattern.
    absolute: String,
}

impl Pattern {
    pub fn new(text: &str, base: &Path) -> Pattern {
        Pattern {
            text: text.to_string(),
            absolute: slashes(&absolute(base, Path::new(text))),
        }
    }

    /// True when the pattern matches the absolute path `path`.
    pub fn matches(&self, path: &str) -> bool {
        if !self.absolute.contains(['*', '?']) {
            return path == self.absolute
                || path
                    .strip_prefix(&self.absolute)
                    .is_some_and(|rest| rest.starts_with('/'))
                || self.absolute == "/";
        }
        let pattern: Vec<&str> = self.absolute.split('/').collect();
        let segments: Vec<&str> = path.split('/').collect();
        glob_segments(&pattern, &segments)
    }
}

fn glob_segments(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| glob_segments(rest, &path[skip..])),
        Some((first, rest)) => match path.split_first() {
            Some((segment, path_rest)) => glob(first, segment) && glob_segments(rest, path_rest),
            None => false,
        },
    }
}

/// True when the glob `pattern` matches the one path segment `text`.
pub fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// `path` with `/` as the separator.
pub fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// `path` joined to `base` when it is relative, with each "." and ".."
/// removed. The function does not read the file system.
pub fn absolute(base: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let mut out = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The settings of one `overrides` entry. Each one that is `None` keeps the
/// value of the main configuration.
#[derive(Debug, Clone, Default)]
pub struct Override {
    pub files: Vec<Pattern>,
    pub procedural: Option<bool>,
    pub voice: Option<bool>,
    pub procedural_words: Option<usize>,
    pub descriptive_words: Option<usize>,
    pub paragraph_sentences: Option<usize>,
    pub rules: BTreeMap<&'static str, Level>,
}

/// The settings that apply to one file.
pub struct FileSettings {
    pub procedural: bool,
    pub voice: bool,
    pub limits: Limits,
    pub rules: BTreeMap<&'static str, Level>,
}

#[derive(Debug, Clone)]
pub struct Config {
    /// The configuration file, when there is one.
    pub source: Option<PathBuf>,
    pub dictionary: Option<PathBuf>,
    /// False when the configuration or `--no-dictionary` turns the dictionary
    /// off. Then only the rules that need no dictionary apply.
    pub use_dictionary: bool,
    pub terms: Vec<String>,
    pub terms_files: Vec<PathBuf>,
    pub paths: Vec<PathBuf>,
    pub exclude: Vec<Pattern>,
    pub extensions: Vec<String>,
    pub skip_dirs: Vec<String>,
    pub strict: bool,
    pub voice: bool,
    pub warnings_as_errors: bool,
    pub quiet: bool,
    pub procedural: bool,
    pub format: Format,
    pub limits: Limits,
    pub rules: BTreeMap<&'static str, Level>,
    pub words: BTreeMap<String, String>,
    pub lists: Lists,
    pub overrides: Vec<Override>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            source: None,
            dictionary: None,
            use_dictionary: true,
            terms: Vec::new(),
            terms_files: Vec::new(),
            paths: Vec::new(),
            exclude: Vec::new(),
            extensions: vec![String::from("md")],
            skip_dirs: [".*", "node_modules", "target"].map(String::from).to_vec(),
            strict: false,
            voice: false,
            warnings_as_errors: false,
            quiet: false,
            procedural: false,
            format: Format::Text,
            limits: Limits::default(),
            rules: rules::default_levels(),
            words: BTreeMap::new(),
            lists: Lists::default(),
            overrides: Vec::new(),
        }
    }
}

const TOP_KEYS: &[&str] = &[
    "$schema",
    "dictionary",
    "terms",
    "termsFiles",
    "paths",
    "exclude",
    "extensions",
    "skipDirs",
    "strict",
    "voice",
    "warningsAsErrors",
    "quiet",
    "procedural",
    "format",
    "limits",
    "rules",
    "words",
    "lists",
    "overrides",
];

const LIMIT_KEYS: &[&str] = &["proceduralWords", "descriptiveWords", "paragraphSentences"];
const OVERRIDE_KEYS: &[&str] = &["files", "procedural", "voice", "limits", "rules"];
const LIST_NAMES: &[&str] = &["contractions", "latin", "gendered", "spelling"];

impl Config {
    /// Reads the configuration in `value`. A relative path in it starts at
    /// `base`.
    pub fn from_json(value: &Value, base: &Path, source: Option<PathBuf>) -> Result<Config, String> {
        // A key with the value null is the same as no key.
        let root: Object = object(value, "the configuration")?
            .iter()
            .filter(|(_, v)| **v != Value::Null)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let root = &root;
        check_keys(root, TOP_KEYS, "")?;
        let mut config = Config {
            source,
            ..Config::default()
        };
        let path = |text: String| absolute(base, Path::new(&text));

        match root.get("dictionary") {
            Some(Value::Bool(false)) => config.use_dictionary = false,
            Some(v) => {
                let text = string(v, "dictionary")
                    .map_err(|_| format!("dictionary: expected a file path or false, found {}", v.type_name()))?;
                config.dictionary = Some(path(text));
            }
            None => {}
        }
        if let Some(v) = root.get("terms") {
            config.terms = strings(v, "terms")?;
        }
        if let Some(v) = root.get("termsFiles") {
            config.terms_files = strings(v, "termsFiles")?.into_iter().map(path).collect();
        }
        if let Some(v) = root.get("paths") {
            config.paths = strings(v, "paths")?.into_iter().map(path).collect();
        }
        if let Some(v) = root.get("exclude") {
            config.exclude = strings(v, "exclude")?.iter().map(|p| Pattern::new(p, base)).collect();
        }
        if let Some(v) = root.get("extensions") {
            config.extensions = strings(v, "extensions")?
                .into_iter()
                .map(|e| e.trim_start_matches('.').to_string())
                .collect();
        }
        if let Some(v) = root.get("skipDirs") {
            config.skip_dirs = strings(v, "skipDirs")?;
        }
        for (key, slot) in [
            ("strict", &mut config.strict),
            ("voice", &mut config.voice),
            ("warningsAsErrors", &mut config.warnings_as_errors),
            ("quiet", &mut config.quiet),
            ("procedural", &mut config.procedural),
        ] {
            if let Some(v) = root.get(key) {
                *slot = boolean(v, key)?;
            }
        }
        if let Some(v) = root.get("format") {
            let text = string(v, "format")?;
            config.format = Format::parse(&text).ok_or(format!("format: \"{text}\" is not text, json, or github"))?;
        }
        if let Some(v) = root.get("limits") {
            let limits = object(v, "limits")?;
            check_keys(limits, LIMIT_KEYS, "limits.")?;
            let read = |key: &str, slot: &mut usize| -> Result<(), String> {
                if let Some(v) = limits.get(key) {
                    *slot = count(v, &format!("limits.{key}"))?;
                }
                Ok(())
            };
            read("proceduralWords", &mut config.limits.procedural_words)?;
            read("descriptiveWords", &mut config.limits.descriptive_words)?;
            read("paragraphSentences", &mut config.limits.paragraph_sentences)?;
        }
        if config.strict {
            config.rules.insert("STE-1.5", Level::Error);
        }
        if let Some(v) = root.get("rules") {
            config.rules.extend(levels(v, "rules")?);
        }
        if let Some(v) = root.get("words") {
            for (word, replacement) in object(v, "words")? {
                let replacement = match replacement {
                    Value::Str(s) => s.clone(),
                    Value::Null | Value::Bool(true) => String::new(),
                    other => return Err(format!("words.{word}: expected a string, found {}", other.type_name())),
                };
                config.words.insert(word.trim().to_lowercase(), replacement);
            }
        }
        if let Some(v) = root.get("lists") {
            read_lists(v, &mut config.lists)?;
        }
        if let Some(v) = root.get("overrides") {
            let Value::Array(items) = v else {
                return Err(format!("overrides: expected an array, found {}", v.type_name()));
            };
            for (i, item) in items.iter().enumerate() {
                config
                    .overrides
                    .push(read_override(item, base, &format!("overrides[{i}]"))?);
            }
        }
        Ok(config)
    }

    /// The settings for the file at the absolute path `file`. Each override
    /// that matches the file applies, in sequence.
    pub fn for_file(&self, file: &str) -> FileSettings {
        let mut settings = FileSettings {
            procedural: self.procedural,
            voice: self.voice,
            limits: self.limits,
            rules: self.rules.clone(),
        };
        for o in &self.overrides {
            if !o.files.iter().any(|p| p.matches(file)) {
                continue;
            }
            if let Some(v) = o.procedural {
                settings.procedural = v;
            }
            if let Some(v) = o.voice {
                settings.voice = v;
            }
            if let Some(v) = o.procedural_words {
                settings.limits.procedural_words = v;
            }
            if let Some(v) = o.descriptive_words {
                settings.limits.descriptive_words = v;
            }
            if let Some(v) = o.paragraph_sentences {
                settings.limits.paragraph_sentences = v;
            }
            settings.rules.extend(o.rules.iter().map(|(k, v)| (*k, *v)));
        }
        settings
    }

    /// True when the checker must not read the file or directory at the
    /// absolute path `path`.
    pub fn is_excluded(&self, path: &str) -> bool {
        self.exclude.iter().any(|p| p.matches(path))
    }

    pub fn skips_dir(&self, name: &str) -> bool {
        self.skip_dirs.iter().any(|p| glob(p, name))
    }

    pub fn has_extension(&self, path: &Path) -> bool {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        self.extensions
            .iter()
            .any(|e| name.ends_with(&format!(".{}", e.to_lowercase())))
    }

    /// The configuration as JSON, for `--print-config`.
    pub fn to_json(&self) -> Value {
        let s = |t: &str| Value::Str(t.to_string());
        let strs = |items: &mut dyn Iterator<Item = String>| Value::Array(items.map(Value::Str).collect());
        let path = |p: &Path| Value::Str(slashes(p));
        let mut o = Object::new();
        o.insert("configFile".into(), self.source.as_deref().map_or(Value::Null, path));
        let dictionary = match &self.dictionary {
            _ if !self.use_dictionary => Value::Bool(false),
            Some(p) => path(p),
            None => Value::Null,
        };
        o.insert("dictionary".into(), dictionary);
        o.insert("terms".into(), strs(&mut self.terms.iter().cloned()));
        o.insert(
            "termsFiles".into(),
            Value::Array(self.terms_files.iter().map(|p| path(p)).collect()),
        );
        o.insert(
            "paths".into(),
            Value::Array(self.paths.iter().map(|p| path(p)).collect()),
        );
        o.insert("exclude".into(), strs(&mut self.exclude.iter().map(|p| p.text.clone())));
        o.insert("extensions".into(), strs(&mut self.extensions.iter().cloned()));
        o.insert("skipDirs".into(), strs(&mut self.skip_dirs.iter().cloned()));
        o.insert("strict".into(), Value::Bool(self.strict));
        o.insert("voice".into(), Value::Bool(self.voice));
        o.insert("warningsAsErrors".into(), Value::Bool(self.warnings_as_errors));
        o.insert("quiet".into(), Value::Bool(self.quiet));
        o.insert("procedural".into(), Value::Bool(self.procedural));
        o.insert("format".into(), s(self.format.label()));
        o.insert("limits".into(), limits_json(&self.limits));
        let mut rule_levels = Object::new();
        for rule in rules::RULES {
            let level = match self.rules.get(rule.id) {
                Some(level) => level.label(),
                None => rule.default,
            };
            rule_levels.insert(rule.id.into(), s(level));
        }
        o.insert("rules".into(), Value::Object(rule_levels));
        o.insert(
            "words".into(),
            Value::Object(self.words.iter().map(|(k, v)| (k.clone(), s(v))).collect()),
        );
        let mut lists = Object::new();
        lists.insert(
            "contractions".into(),
            strs(&mut self.lists.contractions.iter().cloned()),
        );
        lists.insert("gendered".into(), strs(&mut self.lists.gendered.iter().cloned()));
        lists.insert(
            "latin".into(),
            Value::Object(self.lists.latin.iter().map(|(k, v)| (k.clone(), s(v))).collect()),
        );
        lists.insert(
            "spelling".into(),
            Value::Object(self.lists.spelling.iter().map(|(k, v)| (k.clone(), s(v))).collect()),
        );
        o.insert("lists".into(), Value::Object(lists));
        let overrides = self
            .overrides
            .iter()
            .map(|ov| {
                let mut m = Object::new();
                m.insert("files".into(), strs(&mut ov.files.iter().map(|p| p.text.clone())));
                if let Some(v) = ov.procedural {
                    m.insert("procedural".into(), Value::Bool(v));
                }
                if let Some(v) = ov.voice {
                    m.insert("voice".into(), Value::Bool(v));
                }
                let mut l = Object::new();
                for (key, v) in [
                    ("proceduralWords", ov.procedural_words),
                    ("descriptiveWords", ov.descriptive_words),
                    ("paragraphSentences", ov.paragraph_sentences),
                ] {
                    if let Some(v) = v {
                        l.insert(key.into(), Value::Int(v as i64));
                    }
                }
                if !l.is_empty() {
                    m.insert("limits".into(), Value::Object(l));
                }
                if !ov.rules.is_empty() {
                    m.insert(
                        "rules".into(),
                        Value::Object(ov.rules.iter().map(|(k, v)| (k.to_string(), s(v.label()))).collect()),
                    );
                }
                Value::Object(m)
            })
            .collect();
        o.insert("overrides".into(), Value::Array(overrides));
        Value::Object(o)
    }
}

fn limits_json(limits: &Limits) -> Value {
    let mut l = Object::new();
    l.insert("proceduralWords".into(), Value::Int(limits.procedural_words as i64));
    l.insert("descriptiveWords".into(), Value::Int(limits.descriptive_words as i64));
    l.insert(
        "paragraphSentences".into(),
        Value::Int(limits.paragraph_sentences as i64),
    );
    Value::Object(l)
}

fn read_override(value: &Value, base: &Path, at: &str) -> Result<Override, String> {
    let item = object(value, at)?;
    check_keys(item, OVERRIDE_KEYS, &format!("{at}."))?;
    let files = item.get("files").ok_or(format!("{at}: \"files\" is necessary"))?;
    let mut o = Override {
        files: strings(files, &format!("{at}.files"))?
            .iter()
            .map(|p| Pattern::new(p, base))
            .collect(),
        ..Override::default()
    };
    if let Some(v) = item.get("procedural") {
        o.procedural = Some(boolean(v, &format!("{at}.procedural"))?);
    }
    if let Some(v) = item.get("voice") {
        o.voice = Some(boolean(v, &format!("{at}.voice"))?);
    }
    if let Some(v) = item.get("limits") {
        let limits = object(v, &format!("{at}.limits"))?;
        check_keys(limits, LIMIT_KEYS, &format!("{at}.limits."))?;
        let read = |key: &str| -> Result<Option<usize>, String> {
            limits
                .get(key)
                .map(|v| count(v, &format!("{at}.limits.{key}")))
                .transpose()
        };
        o.procedural_words = read("proceduralWords")?;
        o.descriptive_words = read("descriptiveWords")?;
        o.paragraph_sentences = read("paragraphSentences")?;
    }
    if let Some(v) = item.get("rules") {
        o.rules = levels(v, &format!("{at}.rules"))?;
    }
    Ok(o)
}

/// Reads the "lists" object. Each list takes one of two forms:
///
/// * `{ "add": ..., "remove": [...] }` changes the default list.
/// * The full list replaces the default list: an array of words for
///   "contractions" and "gendered", and an object of words and their
///   replacements for "latin" and "spelling".
fn read_lists(value: &Value, lists: &mut Lists) -> Result<(), String> {
    let root = object(value, "lists")?;
    check_keys(root, LIST_NAMES, "lists.")?;
    for (name, edit) in root {
        let at = format!("lists.{name}");
        let is_set = name == "contractions" || name == "gendered";
        let is_edit =
            matches!(edit, Value::Object(o) if !o.is_empty() && o.keys().all(|k| k == "add" || k == "remove"));
        if !is_edit {
            if is_set {
                let set = if name == "contractions" {
                    &mut lists.contractions
                } else {
                    &mut lists.gendered
                };
                *set = strings(edit, &at)?.iter().map(|w| w.to_lowercase()).collect();
            } else {
                let map = if name == "latin" {
                    &mut lists.latin
                } else {
                    &mut lists.spelling
                };
                *map = pairs(edit, &at, name == "latin")?;
            }
            continue;
        }
        let Value::Object(edit) = edit else { unreachable!() };
        let remove = match edit.get("remove") {
            Some(v) => strings(v, &format!("{at}.remove"))?,
            None => Vec::new(),
        };
        let remove: Vec<String> = remove.iter().map(|w| w.to_lowercase()).collect();
        if is_set {
            let set = if name == "contractions" {
                &mut lists.contractions
            } else {
                &mut lists.gendered
            };
            for word in &remove {
                set.remove(word);
            }
            if let Some(v) = edit.get("add") {
                set.extend(strings(v, &format!("{at}.add"))?.iter().map(|w| w.to_lowercase()));
            }
        } else {
            let map = if name == "latin" {
                &mut lists.latin
            } else {
                &mut lists.spelling
            };
            for word in &remove {
                map.remove(&word.replace('.', ""));
                map.remove(word);
            }
            if let Some(v) = edit.get("add") {
                map.extend(pairs(v, &format!("{at}.add"), name == "latin")?);
            }
        }
    }
    Ok(())
}

/// An object of words and their replacements. A Latin abbreviation loses its
/// periods, because the checker compares the word without them.
fn pairs(value: &Value, at: &str, latin: bool) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for (word, plain) in object(value, at)? {
        let plain = string(plain, &format!("{at}.{word}"))?;
        let key = word.to_lowercase();
        out.insert(if latin { key.replace('.', "") } else { key }, plain);
    }
    Ok(out)
}

fn levels(value: &Value, at: &str) -> Result<BTreeMap<&'static str, Level>, String> {
    let mut out = BTreeMap::new();
    for (name, level) in object(value, at)? {
        let id = rules::rule_id(name).ok_or_else(|| {
            let known: Vec<&str> = rules::RULES.iter().map(|r| r.id).collect();
            format!("{at}: \"{name}\" is not a rule. The rules are: {}", known.join(", "))
        })?;
        let parsed = match level {
            Value::Str(s) => Level::parse(s),
            Value::Int(n) => Level::parse(&n.to_string()),
            Value::Bool(false) => Some(Level::Off),
            _ => None,
        };
        let parsed = parsed.ok_or(format!("{at}.{name}: expected \"off\", \"warning\", or \"error\""))?;
        out.insert(id, parsed);
    }
    Ok(out)
}

fn check_keys(object: &Object, known: &[&str], prefix: &str) -> Result<(), String> {
    for key in object.keys() {
        if !known.contains(&key.as_str()) {
            return Err(format!(
                "\"{prefix}{key}\" is not a configuration key. The keys here are: {}",
                known.join(", ")
            ));
        }
    }
    Ok(())
}

fn object<'a>(value: &'a Value, at: &str) -> Result<&'a Object, String> {
    match value {
        Value::Object(o) => Ok(o),
        other => Err(format!("{at}: expected an object, found {}", other.type_name())),
    }
}

fn string(value: &Value, at: &str) -> Result<String, String> {
    match value {
        Value::Str(s) => Ok(s.clone()),
        other => Err(format!("{at}: expected a string, found {}", other.type_name())),
    }
}

/// A string, or an array of strings.
fn strings(value: &Value, at: &str) -> Result<Vec<String>, String> {
    match value {
        Value::Str(s) => Ok(vec![s.clone()]),
        Value::Array(items) => items.iter().map(|v| string(v, &format!("{at}[]"))).collect(),
        other => Err(format!(
            "{at}: expected an array of strings, found {}",
            other.type_name()
        )),
    }
}

fn boolean(value: &Value, at: &str) -> Result<bool, String> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(format!("{at}: expected true or false, found {}", other.type_name())),
    }
}

fn count(value: &Value, at: &str) -> Result<usize, String> {
    match value {
        Value::Int(n) if *n > 0 => Ok(*n as usize),
        other => Err(format!(
            "{at}: expected a positive integer, found {}",
            json::pretty(other)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(text: &str) -> Result<Config, String> {
        Config::from_json(&json::parse(text).unwrap(), Path::new("/project"), None)
    }

    #[test]
    fn an_empty_configuration_gives_the_defaults() {
        let config = load("{}").unwrap();
        assert_eq!(config.limits, Limits::default());
        assert_eq!(config.rules.get("LONG-DASH"), Some(&Level::Off));
        assert!(config.skips_dir(".git") && config.skips_dir("node_modules"));
        assert!(config.has_extension(Path::new("a.md")) && !config.has_extension(Path::new("a.txt")));
    }

    #[test]
    fn reads_each_key() {
        let config = load(
            r#"{
              "$schema": "x",
              "dictionary": "dict/ste.tsv",
              "terms": ["firmware"],
              "termsFiles": ["terms.txt"],
              "paths": ["docs"],
              "exclude": ["docs/legacy", "**/CHANGELOG.md"],
              "extensions": [".md", "mdx"],
              "strict": true,
              "format": "json",
              "limits": { "descriptiveWords": 30 },
              "rules": { "gr-7": "off", "LONG-DASH": "error", "STE-1.6": 2 },
              "words": { "Utilize": "use" },
              "lists": { "latin": { "add": { "al.": "and others" }, "remove": ["ca"] },
                         "contractions": { "remove": ["cannot"] } },
              "overrides": [{ "files": ["docs/procedures/**"], "procedural": true,
                              "limits": { "proceduralWords": 15 }, "rules": { "1.5": "off" } }]
            }"#,
        )
        .unwrap();
        assert_eq!(config.dictionary, Some(PathBuf::from("/project/dict/ste.tsv")));
        assert_eq!(config.limits.descriptive_words, 30);
        assert_eq!(config.rules.get("STE-1.5"), Some(&Level::Error));
        assert_eq!(config.rules.get("STE-GR-7"), Some(&Level::Off));
        assert_eq!(config.rules.get("LONG-DASH"), Some(&Level::Error));
        assert_eq!(config.rules.get("STE-1.6"), Some(&Level::Error));
        assert_eq!(config.words.get("utilize").map(String::as_str), Some("use"));
        assert_eq!(config.lists.latin.get("al").map(String::as_str), Some("and others"));
        assert!(!config.lists.latin.contains_key("ca"));
        assert!(!config.lists.contractions.contains("cannot"));
        assert!(config.has_extension(Path::new("x.mdx")));
        assert_eq!(config.format, Format::Json);

        assert!(config.is_excluded("/project/docs/legacy/a.md"));
        assert!(config.is_excluded("/project/a/b/CHANGELOG.md"));
        assert!(!config.is_excluded("/project/docs/legacyx.md"));

        let file = config.for_file("/project/docs/procedures/install.md");
        assert!(file.procedural);
        assert_eq!(file.limits.procedural_words, 15);
        assert_eq!(file.rules.get("STE-1.5"), Some(&Level::Off));
        let other = config.for_file("/project/docs/intro.md");
        assert!(!other.procedural);
        assert_eq!(other.rules.get("STE-1.5"), Some(&Level::Error));
    }

    #[test]
    fn the_dictionary_can_be_off() {
        let config = load(r#"{ "dictionary": false }"#).unwrap();
        assert!(!config.use_dictionary);
        assert_eq!(config.to_json(), load(r#"{ "dictionary": false }"#).unwrap().to_json());
        assert!(load(r#"{ "dictionary": true }"#).is_err());
    }

    #[test]
    fn stops_on_an_unknown_key_and_names_the_known_keys() {
        let error = load(r#"{ "limits": { "words": 3 } }"#).unwrap_err();
        assert!(error.contains("\"limits.words\" is not a configuration key"), "{error}");
        assert!(error.contains("descriptiveWords"), "{error}");
    }

    #[test]
    fn stops_on_an_unknown_rule() {
        let error = load(r#"{ "rules": { "STE-9.9": "off" } }"#).unwrap_err();
        assert!(error.contains("is not a rule"), "{error}");
    }

    #[test]
    fn stops_on_a_bad_level() {
        assert!(load(r#"{ "rules": { "1.1": "loud" } }"#).is_err());
        assert!(load(r#"{ "limits": { "proceduralWords": 0 } }"#).is_err());
        assert!(load(r#"{ "overrides": [{ "procedural": true }] }"#).is_err());
    }

    #[test]
    fn the_print_form_reads_back() {
        let config = load(r#"{ "rules": { "1.5": "off" }, "overrides": [{ "files": "x", "voice": true }] }"#).unwrap();
        let printed = json::pretty(&config.to_json());
        let value = json::parse(&printed).unwrap();
        let Value::Object(mut root) = value else { panic!() };
        root.remove("configFile");
        let again = Config::from_json(&Value::Object(root), Path::new("/project"), None).unwrap();
        assert_eq!(again.rules.get("STE-1.5"), Some(&Level::Off));
        assert_eq!(again.overrides.len(), 1);
        assert_eq!(again.lists.contractions, config.lists.contractions);
    }

    #[test]
    fn a_full_list_replaces_the_default_list() {
        let config = load(r#"{ "lists": { "gendered": ["chairman"], "spelling": { "colour": "color" } } }"#).unwrap();
        assert_eq!(config.lists.gendered.len(), 1);
        assert_eq!(config.lists.spelling.len(), 1);
    }

    #[test]
    fn globs_match() {
        assert!(glob("*.md", "a.md"));
        assert!(glob(".*", ".git"));
        assert!(!glob("*.md", "a.mdx"));
        assert!(glob("a?c", "abc"));
        let p = Pattern::new("docs/**/*.md", Path::new("/r"));
        assert!(p.matches("/r/docs/a.md"));
        assert!(p.matches("/r/docs/x/y/a.md"));
        assert!(!p.matches("/r/other/a.md"));
    }
}
