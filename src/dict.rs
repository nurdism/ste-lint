//! The ASD-STE100 dictionary and the lookup that the rules use.
//!
//! A dictionary file holds one row for each dictionary entry of ASD-STE100
//! Issue 9, Part 2. The extraction keeps the word, the part of speech, the
//! approval status, the other approved forms, the approved alternatives, and a
//! short note.
//!
//! ASD owns the copyright of the dictionary, thus this program does not
//! contain it. Each user makes the file from a copy of the specification with
//! `ste-lint extract` (`lib/extract.js`).

use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct Entry {
    pub word: String,
    pub pos: String,
    pub approved: bool,
    /// The other approved forms of a verb or an adjective.
    pub forms: Vec<String>,
    /// The approved replacements for a word that is not approved.
    pub alternatives: Vec<String>,
    /// The approved meaning, or the replacement phrase.
    pub note: String,
    /// True when the dictionary gives this same word back as a technical noun.
    ///
    /// The dictionary writes `force (v)` with the alternatives `PUSH (v)` and
    /// `FORCE (TN)`. The "TN" mark means technical noun. Thus the verb is not
    /// approved, but the noun is correct. `load` and `gouge` are two more
    /// examples. The checker can not find the part of speech in a sentence,
    /// thus it reports these words as a warning and not as an error.
    pub technical_noun: bool,
}

impl Entry {
    /// The text that tells the writer what to use in place of this word.
    pub fn suggestion(&self) -> String {
        if !self.alternatives.is_empty() {
            return self.alternatives.join(", ");
        }
        if !self.note.is_empty() {
            return self.note.clone();
        }
        String::from("no approved alternative")
    }
}

pub struct Dictionary {
    /// Each lemma, with one entry for each part of speech.
    entries: HashMap<String, Vec<Entry>>,
    /// Each inflected form, mapped to its lemma.
    forms: HashMap<String, String>,
    /// The past participle of each approved verb, and the common irregular ones.
    participles: HashSet<String>,
    /// Words that this tool knows, in any form.
    known: HashSet<String>,
}

/// Past participles of irregular verbs that the dictionary does not list.
const IRREGULAR_PARTICIPLES: &[&str] = &[
    "been",
    "done",
    "gone",
    "given",
    "taken",
    "seen",
    "known",
    "shown",
    "written",
    "driven",
    "broken",
    "chosen",
    "frozen",
    "spoken",
    "stolen",
    "woken",
    "worn",
    "torn",
    "born",
    "borne",
    "found",
    "held",
    "kept",
    "left",
    "lost",
    "made",
    "meant",
    "met",
    "paid",
    "put",
    "read",
    "run",
    "said",
    "sent",
    "set",
    "shut",
    "sold",
    "spent",
    "split",
    "spread",
    "told",
    "thought",
    "understood",
    "won",
    "cut",
    "hit",
    "let",
    "brought",
    "built",
    "bought",
    "caught",
    "dealt",
    "felt",
    "fed",
    "led",
    "swept",
    "taught",
    "become",
    "come",
    "begun",
    "drawn",
    "fallen",
    "grown",
    "hidden",
    "risen",
    "shaken",
    "thrown",
    "worn",
];

fn parse_line(line: &str) -> Option<Entry> {
    if line.starts_with('#') || line.trim().is_empty() {
        return None;
    }
    let mut cols = line.split('\t');
    let word = cols.next()?.trim().to_string();
    let pos = cols.next()?.trim().to_string();
    let approved = cols.next()?.trim() == "1";
    let forms = split_list(cols.next().unwrap_or(""));
    let raw_alternatives = split_list(cols.next().unwrap_or(""));
    // `force (v)` gives the alternative `FORCE (TN)`. That mark says that the
    // same spelling is correct as a technical noun.
    let technical_noun = raw_alternatives.iter().any(|a| {
        let mut parts = a.split(':');
        let alt = parts.next().unwrap_or("").trim();
        let alt_pos = parts.next().unwrap_or("").trim();
        alt_pos == "TN" && alt.eq_ignore_ascii_case(&word)
    });
    let alternatives = raw_alternatives
        .into_iter()
        .map(|a| a.split(':').next().unwrap_or(&a).to_string())
        .collect();
    let note = cols.next().unwrap_or("").trim().to_string();
    if word.is_empty() {
        return None;
    }
    Some(Entry {
        word,
        pos,
        approved,
        forms,
        alternatives,
        note,
        technical_noun,
    })
}

fn split_list(raw: &str) -> Vec<String> {
    raw.split('|')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

impl Dictionary {
    /// Reads the dictionary file at `path`.
    pub fn load(path: &std::path::Path) -> Result<Dictionary, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Dictionary::parse(&text).map_err(|message| format!("{}: {message}", path.display()))
    }

    /// Reads the rows of a dictionary file. A text with no entry is an error,
    /// because each word would then be unknown.
    pub fn parse(text: &str) -> Result<Dictionary, String> {
        let mut entries: HashMap<String, Vec<Entry>> = HashMap::new();
        let mut forms: HashMap<String, String> = HashMap::new();
        let mut participles: HashSet<String> = HashSet::new();
        let mut known: HashSet<String> = HashSet::new();

        for line in text.lines() {
            let Some(entry) = parse_line(line) else {
                continue;
            };
            known.insert(entry.word.clone());
            for form in &entry.forms {
                let form = form.to_lowercase();
                forms.insert(form.clone(), entry.word.clone());
                known.insert(form);
            }
            // The dictionary prints the verb forms in this sequence: the third
            // person singular, the simple past, then the past participle.
            // `SHOW (v), SHOWS, SHOWED, SHOWN` gives "shown" as the last form.
            // `data/extract.py` keeps that sequence, thus the last form is the
            // past participle. Do not sort the forms.
            //
            // "be" is the one entry with a different shape. It prints IS, WAS,
            // ARE, WERE, and none of those is a past participle. "been" is in
            // the irregular list below.
            if entry.pos == "v"
                && entry.approved
                && entry.word != "be"
                && let Some(last) = entry.forms.last()
            {
                participles.insert(last.to_lowercase());
            }
            entries.entry(entry.word.clone()).or_default().push(entry);
        }

        for word in IRREGULAR_PARTICIPLES {
            participles.insert((*word).to_string());
            known.insert((*word).to_string());
        }

        if entries.is_empty() {
            return Err(String::from("the file holds no dictionary entry"));
        }
        Ok(Dictionary {
            entries,
            forms,
            participles,
            known,
        })
    }

    /// A dictionary with no entry, for a check with no dictionary file. It
    /// knows only the irregular past participles. Thus rule 3.4 and rule 3.6
    /// find the participles that end in "-ed" and the irregular ones.
    pub fn empty() -> Dictionary {
        Dictionary {
            entries: HashMap::new(),
            forms: HashMap::new(),
            participles: IRREGULAR_PARTICIPLES.iter().map(|w| w.to_string()).collect(),
            known: HashSet::new(),
        }
    }

    pub fn entry_count(&self) -> usize {
        self.entries.values().map(|v| v.len()).sum()
    }

    pub fn approved_count(&self) -> usize {
        self.entries.values().flatten().filter(|e| e.approved).count()
    }

    /// The lemma for a word, after the tool removes a regular inflection.
    pub fn lemma(&self, word: &str) -> Option<String> {
        let w = word.to_lowercase();
        if self.entries.contains_key(&w) {
            return Some(w);
        }
        if let Some(base) = self.forms.get(&w) {
            return Some(base.clone());
        }
        regular_stems(&w)
            .into_iter()
            .find(|candidate| self.entries.contains_key(candidate))
    }

    /// All dictionary entries for a word, in every part of speech.
    pub fn lookup(&self, word: &str) -> Option<&[Entry]> {
        let lemma = self.lemma(word)?;
        self.entries.get(&lemma).map(|v| v.as_slice())
    }

    /// True if the tool has seen the word in the dictionary in any form.
    pub fn is_known(&self, word: &str) -> bool {
        let w = word.to_lowercase();
        if self.known.contains(&w) {
            return true;
        }
        regular_stems(&w).into_iter().any(|s| self.known.contains(&s))
    }

    /// True if the word can be a past participle.
    pub fn is_past_participle(&self, word: &str) -> bool {
        let w = word.to_lowercase();
        self.participles.contains(&w) || (w.ends_with("ed") && w.len() > 3)
    }
}

/// The candidate stems after the tool removes a regular English inflection.
fn regular_stems(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let w = word;
    if let Some(stem) = w.strip_suffix("ies") {
        out.push(format!("{stem}y"));
    }
    if let Some(stem) = w.strip_suffix("es") {
        out.push(stem.to_string());
    }
    if let Some(stem) = w.strip_suffix('s') {
        out.push(stem.to_string());
    }
    if let Some(stem) = w.strip_suffix("ed") {
        out.push(stem.to_string());
        out.push(format!("{stem}e"));
        if let Some(short) = double_consonant_stem(stem) {
            out.push(short);
        }
    }
    if let Some(stem) = w.strip_suffix("ing") {
        out.push(stem.to_string());
        out.push(format!("{stem}e"));
        if let Some(short) = double_consonant_stem(stem) {
            out.push(short);
        }
    }
    if let Some(stem) = w.strip_suffix("er") {
        out.push(stem.to_string());
    }
    if let Some(stem) = w.strip_suffix("est") {
        out.push(stem.to_string());
    }
    out.retain(|s| s.len() > 1);
    out
}

/// The stem of a word that doubles its final consonant, such as "stopp" to "stop".
fn double_consonant_stem(stem: &str) -> Option<String> {
    let bytes = stem.as_bytes();
    let n = bytes.len();
    if n >= 3 && bytes[n - 1] == bytes[n - 2] && (bytes[n - 1] as char).is_ascii_alphabetic() {
        return Some(stem[..n - 1].to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Dictionary {
        /// The dictionary of the tests: the file in `STE_LINT_DICTIONARY`, or
        /// `.local/dictionary.tsv`. Git does not hold it, because ASD owns its
        /// copyright. `ste-lint extract` makes it.
        pub fn for_tests() -> Dictionary {
            let path = std::env::var_os("STE_LINT_DICTIONARY")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/dictionary.tsv"));
            Dictionary::load(&path).unwrap_or_else(|message| {
                panic!("the tests need the dictionary: {message}. Make it with `node bin/ste-lint.js extract <spec.pdf> -o .local/dictionary.tsv`")
            })
        }

        /// True if the dictionary approves the word in one or more parts of speech.
        fn is_approved(&self, word: &str) -> bool {
            self.lookup(word)
                .map(|es| es.iter().any(|e| e.approved))
                .unwrap_or(false)
        }
    }

    fn dict() -> Dictionary {
        Dictionary::for_tests()
    }

    #[test]
    fn a_text_with_no_entry_is_an_error() {
        let error = Dictionary::parse("# word\tpos\n\n").err().expect("an error");
        assert!(error.contains("no dictionary entry"), "{error}");
    }

    #[test]
    fn load_stops_on_a_file_that_is_not_there() {
        let missing = std::env::temp_dir().join(format!("ste-lint-dictionary-{}.tsv", std::process::id()));
        let error = Dictionary::load(&missing).err().expect("an error");
        assert!(error.contains("cannot read"), "{error}");
    }

    #[test]
    fn loads_the_full_dictionary() {
        let d = dict();
        assert!(d.entry_count() > 2000, "entry count was {}", d.entry_count());
        assert!(d.approved_count() > 800, "approved count was {}", d.approved_count());
    }

    #[test]
    fn finds_approved_words() {
        let d = dict();
        assert!(d.is_approved("remove"));
        assert!(d.is_approved("install"));
        assert!(d.is_approved("make sure"));
        assert!(d.is_approved("good"));
    }

    #[test]
    fn finds_words_that_are_not_approved() {
        let d = dict();
        assert!(!d.is_approved("ensure"));
        assert!(!d.is_approved("utilize"));
        assert!(!d.is_approved("prior to"));
    }

    #[test]
    fn gives_the_approved_alternative() {
        let d = dict();
        let entries = d.lookup("ensure").expect("ensure is in the dictionary");
        assert!(entries[0].suggestion().contains("MAKE SURE"));
    }

    #[test]
    fn removes_regular_inflections() {
        let d = dict();
        assert_eq!(d.lemma("removes").as_deref(), Some("remove"));
        assert_eq!(d.lemma("removed").as_deref(), Some("remove"));
        assert_eq!(d.lemma("chunks"), None, "chunk is a technical noun");
        assert!(d.is_approved("installed"));
    }

    #[test]
    fn identifies_past_participles() {
        let d = dict();
        assert!(d.is_past_participle("removed"));
        assert!(d.is_past_participle("written"));
        assert!(!d.is_past_participle("chunk"));
    }

    #[test]
    fn reads_the_verb_forms_in_the_sequence_of_the_dictionary() {
        // `SHOW (v), SHOWS, SHOWED, SHOWN`. The last form is the past
        // participle. A sort of the forms would give "shows", which is the
        // third person singular.
        let d = dict();
        let show = d.lookup("show").expect("show is in the dictionary");
        let verb = show.iter().find(|e| e.pos == "v").expect("show has a verb entry");
        assert_eq!(verb.forms, vec!["shows", "showed", "shown"]);
        assert!(d.is_past_participle("shown"));
    }

    #[test]
    fn a_third_person_form_is_not_a_past_participle() {
        // `CAUSE (v), CAUSES, CAUSED`. "causes" is a plural noun and a third
        // person verb. It is not a past participle, thus "are two causes" must
        // give no voice report.
        let d = dict();
        assert!(d.is_past_participle("caused"));
        assert!(!d.is_past_participle("causes"));
        assert!(!d.is_past_participle("shows"));
        assert!(!d.is_past_participle("removes"));
    }

    #[test]
    fn treats_an_unknown_word_as_a_candidate_technical_noun() {
        let d = dict();
        assert!(!d.is_known("chunk"));
        assert!(!d.is_known("shader"));
        assert!(d.is_known("remove"));
    }
}
