//! The ASD-STE100 writing rules that this checker applies.
//!
//! Each rule keeps the identifier that ASD-STE100 Issue 9, Part 1 gives it.
//! The checker does not apply every rule. A rule that needs a part-of-speech
//! analysis of the full sentence is not in this set, because a wrong report
//! costs the writer more time than it saves.

use crate::dict::Dictionary;
use crate::md::{Block, Kind};
use crate::text::{self, Token};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub line: usize,
    pub message: String,
    /// The text that caused the report.
    pub excerpt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Rule 5.1 gives 20 words for a procedure.
    pub procedural_words: usize,
    /// Rule 6.3 gives 25 words for a description.
    pub descriptive_words: usize,
    /// Rule 6.6 gives six sentences for a paragraph.
    pub paragraph_sentences: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            procedural_words: 20,
            descriptive_words: 25,
            paragraph_sentences: 6,
        }
    }
}

/// The level that the configuration gives a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Off,
    Warning,
    Error,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Off => "off",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }

    pub fn parse(text: &str) -> Option<Level> {
        match text.to_ascii_lowercase().as_str() {
            "off" | "0" => Some(Level::Off),
            "warn" | "warning" | "1" => Some(Level::Warning),
            "error" | "2" => Some(Level::Error),
            _ => None,
        }
    }
}

/// One rule that the checker can report.
pub struct RuleInfo {
    pub id: &'static str,
    /// The level when the configuration gives none.
    pub default: &'static str,
    pub subject: &'static str,
}

/// Each rule that the checker can report, in the sequence of ASD-STE100.
pub const RULES: &[RuleInfo] = &[
    RuleInfo {
        id: "STE-1.1",
        default: "error",
        subject: "The dictionary has no approval for the word",
    },
    RuleInfo {
        id: "STE-1.5",
        default: "warning",
        subject: "The word is not in the dictionary, thus it can be a technical noun",
    },
    RuleInfo {
        id: "STE-1.6",
        default: "warning",
        subject: "The dictionary gives the word as a technical noun, and not as a verb",
    },
    RuleInfo {
        id: "STE-1.14",
        default: "error",
        subject: "British English spelling, and not American English spelling",
    },
    RuleInfo {
        id: "STE-3.4",
        default: "error",
        subject: "An auxiliary verb makes a tense that is not approved",
    },
    RuleInfo {
        id: "STE-3.5",
        default: "error",
        subject: "The \"-ing\" form makes a progressive tense",
    },
    RuleInfo {
        id: "STE-3.6",
        default: "error",
        subject: "The passive voice with a known agent (with no agent: a warning, only with voice)",
    },
    RuleInfo {
        id: "STE-4.2",
        default: "error",
        subject: "A contraction",
    },
    RuleInfo {
        id: "STE-5.1",
        default: "error",
        subject: "A procedural sentence that is too long",
    },
    RuleInfo {
        id: "STE-6.3",
        default: "error",
        subject: "A descriptive sentence that is too long",
    },
    RuleInfo {
        id: "STE-6.6",
        default: "error",
        subject: "A paragraph that has too many sentences",
    },
    RuleInfo {
        id: "STE-8.1",
        default: "error",
        subject: "A semicolon",
    },
    RuleInfo {
        id: "STE-GR-6",
        default: "error",
        subject: "A Latin abbreviation",
    },
    RuleInfo {
        id: "STE-GR-7",
        default: "error",
        subject: "Language that is not gender neutral",
    },
    RuleInfo {
        id: "LONG-DASH",
        default: "off",
        subject: "A long dash (U+2014)",
    },
    RuleInfo {
        id: "WORD",
        default: "error",
        subject: "A word that the \"words\" list of the configuration does not permit",
    },
];

/// The identifier of the rule that `name` names, or `None`. The test ignores
/// case, and the "STE-" prefix is optional: "1.5", "ste-1.5", and "STE-1.5"
/// all give "STE-1.5".
pub fn rule_id(name: &str) -> Option<&'static str> {
    let upper = name.trim().to_ascii_uppercase();
    let full = if upper.starts_with(|c: char| c.is_ascii_digit()) || upper.starts_with("GR-") {
        format!("STE-{upper}")
    } else {
        upper
    };
    RULES.iter().map(|r| r.id).find(|id| *id == full)
}

/// The levels that apply when the configuration gives none. A rule that is
/// not in the map keeps the severity that the checker gives it.
pub fn default_levels() -> BTreeMap<&'static str, Level> {
    BTreeMap::from([("LONG-DASH", Level::Off)])
}

/// The severity of `finding` after the levels in `levels`, or `None` when
/// the rule is off.
pub fn resolve(finding: &Finding, levels: &BTreeMap<&'static str, Level>) -> Option<Severity> {
    match levels.get(finding.rule) {
        Some(Level::Off) => None,
        Some(Level::Warning) => Some(Severity::Warning),
        Some(Level::Error) => Some(Severity::Error),
        None => Some(finding.severity),
    }
}

/// The word lists of the rules. The configuration can add to them and remove
/// from them.
#[derive(Debug, Clone)]
pub struct Lists {
    /// Rule 4.2.
    pub contractions: BTreeSet<String>,
    /// GR-6: each abbreviation without its periods, and the plain words.
    pub latin: BTreeMap<String, String>,
    /// GR-7.
    pub gendered: BTreeSet<String>,
    /// Rule 1.14: each British spelling, and the American spelling.
    pub spelling: BTreeMap<String, String>,
}

impl Default for Lists {
    fn default() -> Self {
        let set = |words: &[&str]| words.iter().map(|w| w.to_string()).collect();
        let map = |pairs: &[(&str, &str)]| pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        Lists {
            contractions: set(CONTRACTIONS),
            latin: map(LATIN),
            gendered: set(GENDERED),
            spelling: map(BRITISH),
        }
    }
}

pub struct Checker<'a> {
    pub dict: &'a Dictionary,
    /// The technical nouns and technical verbs of the terms files and the
    /// configuration. Rules 1.5, 1.6, and 1.12 permit these words.
    pub technical: &'a HashSet<String>,
    pub lists: &'a Lists,
    /// The words that the configuration does not permit, each with the word
    /// to use. A key can hold more than one word, such as "in order to".
    pub words: &'a BTreeMap<String, String>,
    pub limits: Limits,
    /// True when the dictionary is available. Without it, the checker does not
    /// apply rules 1.1, 1.5, and 1.6, because each word would be unknown.
    pub approval: bool,
    /// True when the file uses the procedural sentence limit.
    pub procedural: bool,
    /// True when the checker reports a passive voice construction that has no
    /// agent. Rule 3.3 permits a past participle as an adjective, thus such a
    /// construction is correct much more frequently than it is incorrect.
    pub voice: bool,
}

/// Contractions are not permitted (rule 4.2).
const CONTRACTIONS: &[&str] = &[
    "don't",
    "doesn't",
    "didn't",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "can't",
    "cannot",
    "won't",
    "wouldn't",
    "shouldn't",
    "couldn't",
    "hasn't",
    "haven't",
    "hadn't",
    "it's",
    "that's",
    "there's",
    "here's",
    "what's",
    "let's",
    "we're",
    "they're",
    "you're",
    "i'm",
    "we've",
    "they've",
    "you've",
    "i've",
    "we'll",
    "they'll",
    "you'll",
    "i'll",
    "it'll",
];

/// Latin abbreviations are not recommended (GR-6). The checker removes each
/// period before it compares a token to this list, thus "e.g." matches "eg".
const LATIN: &[(&str, &str)] = &[
    ("eg", "for example"),
    ("ie", "that is"),
    ("etc", "and so on"),
    ("vs", "compared to"),
    ("cf", "refer to"),
    ("viz", "that is"),
    ("nb", "note"),
    ("ca", "approximately"),
];

/// Gender-specific words are not permitted (GR-7).
const GENDERED: &[&str] = &[
    "he", "she", "him", "her", "hers", "his", "himself", "herself", "man", "woman", "men", "women", "mankind",
    "manpower", "he's", "she's",
];

/// The forms of the verb "to be". Rule 3.6 and rule 3.5 use these.
const BE_FORMS: &[&str] = &["is", "are", "was", "were", "be", "been", "being", "am"];

/// The forms of the verb "to have" that rule 3.4 does not permit as an auxiliary.
const HAVE_FORMS: &[&str] = &["have", "has", "had", "having"];

/// The words before a verb: "to", a modal, "not", and a pronoun. A technical noun after one of them is the verb, for
/// example "You can force the lock".
const VERB_BEFORE: &[&str] = &[
    "to", "can", "must", "will", "shall", "should", "may", "might", "could", "would", "do", "does", "did", "not",
    "you", "we", "they", "then", "also",
];

/// The words that start a noun group. A technical noun at the start of a sentence and before one of them is an
/// instruction, for example "Center the sketch".
const DETERMINERS: &[&str] = &[
    "the", "a", "an", "each", "this", "these", "that", "those", "its", "your", "their", "all",
];

/// True when the words around the token `i` show a verb: a word of `VERB_BEFORE` before it, or the start of the
/// sentence and a word of `DETERMINERS` after it.
fn is_verb(tokens: &[Token], i: usize) -> bool {
    match i.checked_sub(1).map(|p| tokens[p].word.as_str()) {
        Some(before) => VERB_BEFORE.contains(&before),
        None => tokens
            .get(i + 1)
            .is_some_and(|next| DETERMINERS.contains(&next.word.as_str())),
    }
}

/// British spellings and their American forms (rule 1.14).
const BRITISH: &[(&str, &str)] = &[
    ("colour", "color"),
    ("colours", "colors"),
    ("coloured", "colored"),
    ("behaviour", "behavior"),
    ("behaviours", "behaviors"),
    ("favour", "favor"),
    ("honour", "honor"),
    ("labour", "labor"),
    ("neighbour", "neighbor"),
    ("centre", "center"),
    ("centres", "centers"),
    ("metre", "meter"),
    ("metres", "meters"),
    ("litre", "liter"),
    ("litres", "liters"),
    ("fibre", "fiber"),
    ("theatre", "theater"),
    ("defence", "defense"),
    ("offence", "offense"),
    ("pretence", "pretense"),
    ("analyse", "analyze"),
    ("analysed", "analyzed"),
    ("paralyse", "paralyze"),
    ("organise", "organize"),
    ("organised", "organized"),
    ("realise", "realize"),
    ("recognise", "recognize"),
    ("optimise", "optimize"),
    ("optimised", "optimized"),
    ("initialise", "initialize"),
    ("serialise", "serialize"),
    ("normalise", "normalize"),
    ("visualise", "visualize"),
    ("minimise", "minimize"),
    ("maximise", "maximize"),
    ("summarise", "summarize"),
    ("prioritise", "prioritize"),
    ("customise", "customize"),
    ("synchronise", "synchronize"),
    ("travelling", "traveling"),
    ("modelling", "modeling"),
    ("labelled", "labeled"),
    ("signalling", "signaling"),
    ("cancelled", "canceled"),
    ("programme", "program"),
    ("grey", "gray"),
    ("aluminium", "aluminum"),
    ("sulphur", "sulfur"),
    ("tyre", "tire"),
    ("plough", "plow"),
    ("mould", "mold"),
    ("storey", "story"),
    ("whilst", "while"),
    ("amongst", "among"),
    ("catalogue", "catalog"),
    ("dialogue", "dialog"),
    ("analogue", "analog"),
    ("licence", "license"),
];

impl Checker<'_> {
    pub fn check_block(&self, block: &Block) -> Vec<Finding> {
        let mut out = Vec::new();
        let sentences = text::sentences(&block.text);

        // Rule 6.6: a paragraph must not hold more than six sentences.
        if block.kind == Kind::Paragraph && sentences.len() > self.limits.paragraph_sentences {
            out.push(Finding {
                rule: "STE-6.6",
                severity: Severity::Error,
                line: block.line,
                message: format!(
                    "the paragraph has {} sentences, and the limit is {}",
                    sentences.len(),
                    self.limits.paragraph_sentences
                ),
                excerpt: first_words(&block.text, 12),
            });
        }

        let limit = if self.procedural {
            self.limits.procedural_words
        } else {
            self.limits.descriptive_words
        };

        for sentence in &sentences {
            let tokens = text::tokens(&sentence.text);

            // Rule 5.1 and rule 6.3: the sentence length limit. A heading and a
            // table cell hold data, thus the limit does not apply to them.
            if matches!(block.kind, Kind::Paragraph | Kind::ListItem) && tokens.len() > limit {
                out.push(Finding {
                    rule: if self.procedural { "STE-5.1" } else { "STE-6.3" },
                    severity: Severity::Error,
                    line: block.line,
                    message: format!("the sentence has {} words, and the limit is {limit}", tokens.len()),
                    excerpt: first_words(&sentence.text, 12),
                });
            }

            self.check_tokens(block, &tokens, &mut out);
        }

        // Rule 8.1: the semicolon is not permitted.
        if block.text.contains(';') {
            out.push(Finding {
                rule: "STE-8.1",
                severity: Severity::Error,
                line: block.line,
                message: String::from("the semicolon is not permitted, write two sentences"),
                excerpt: around(&block.text, ';'),
            });
        }

        // The long dash joins two sentences as a semicolon does (rule 8.1),
        // but ASD-STE100 does not name it. Thus its level is "off" by default,
        // and `resolve` removes the finding.
        if block.text.contains('\u{2014}') {
            out.push(Finding {
                rule: "LONG-DASH",
                severity: Severity::Error,
                line: block.line,
                message: String::from("the long dash is not permitted, write two sentences or a colon"),
                excerpt: around(&block.text, '\u{2014}'),
            });
        }

        out
    }

    /// The maximum word count of a dictionary headword. "by means of" is one
    /// example of the longest form.
    const MAX_PHRASE: usize = 3;

    /// Tests a group of words against the dictionary, longest group first.
    ///
    /// The dictionary holds 58 headwords of more than one word. "prior to",
    /// "shut down", and "in order to" are three examples. A test of one word at
    /// a time does not find them, thus this test comes first.
    ///
    /// It gives the word count that the caller must step over, and 0 when no
    /// group of two or more words agrees with a headword.
    fn check_phrase(&self, block: &Block, tokens: &[Token], i: usize, out: &mut Vec<Finding>) -> usize {
        let limit = Self::MAX_PHRASE.min(tokens.len() - i);
        for len in (2..=limit).rev() {
            let group = &tokens[i..i + len];
            if group.iter().any(|t| t.opaque) {
                continue;
            }
            let phrase = group.iter().map(|t| t.word.as_str()).collect::<Vec<_>>().join(" ");
            if let Some(replacement) = self.words.get(&phrase) {
                let raw = group.iter().map(|t| t.raw.as_str()).collect::<Vec<_>>().join(" ");
                out.push(word_finding(block, &raw, replacement));
                return len;
            }
            if self.technical.contains(&phrase) {
                return len;
            }
            let Some(entries) = self.dict.lookup(&phrase) else {
                continue;
            };
            if entries.iter().any(|e| e.approved) {
                return len;
            }
            let raw = group.iter().map(|t| t.raw.as_str()).collect::<Vec<_>>().join(" ");
            out.push(Finding {
                rule: "STE-1.1",
                severity: Severity::Error,
                line: block.line,
                message: format!("\"{raw}\" is not approved, use: {}", entries[0].suggestion()),
                excerpt: raw,
            });
            return len;
        }
        0
    }

    fn check_tokens(&self, block: &Block, tokens: &[Token], out: &mut Vec<Finding>) {
        let mut i = 0usize;
        while i < tokens.len() {
            let step = self.check_phrase(block, tokens, i, out);
            if step > 0 {
                i += step;
                continue;
            }
            let token = &tokens[i];
            i += 1;
            if token.opaque {
                continue;
            }
            let word = token.word.as_str();
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-');

            // The configuration can forbid a word, also an approved word.
            if let Some(replacement) = self.words.get(bare) {
                out.push(word_finding(block, &token.raw, replacement));
                continue;
            }
            if self.technical.contains(&token.word) {
                continue;
            }

            // Rule 4.2: a contraction is not permitted.
            if self.lists.contractions.contains(bare) {
                out.push(Finding {
                    rule: "STE-4.2",
                    severity: Severity::Error,
                    line: block.line,
                    message: format!("\"{}\" is a contraction, write the words in full", token.raw),
                    excerpt: token.raw.clone(),
                });
                continue;
            }

            // GR-6: a Latin abbreviation is not recommended.
            let no_dots = bare.replace('.', "");
            if let Some(plain) = self.lists.latin.get(&no_dots) {
                out.push(Finding {
                    rule: "STE-GR-6",
                    severity: Severity::Error,
                    line: block.line,
                    message: format!("\"{}\" is a Latin abbreviation, use \"{plain}\"", token.raw),
                    excerpt: token.raw.clone(),
                });
                continue;
            }

            // GR-7: gender-specific language is not permitted.
            if self.lists.gendered.contains(bare) {
                out.push(Finding {
                    rule: "STE-GR-7",
                    severity: Severity::Error,
                    line: block.line,
                    message: format!("\"{}\" is not gender neutral, use a neutral term", token.raw),
                    excerpt: token.raw.clone(),
                });
                continue;
            }

            // Rule 1.14: use American English spelling.
            if let Some(american) = self.lists.spelling.get(bare) {
                out.push(Finding {
                    rule: "STE-1.14",
                    severity: Severity::Error,
                    line: block.line,
                    message: format!("write \"{american}\" in American English spelling"),
                    excerpt: token.raw.clone(),
                });
                continue;
            }

            if self.approval {
                self.check_word_approval(block, tokens, i - 1, bare, out);
            }
            self.check_verb_forms(block, tokens, i - 1, out);
        }
    }

    /// Rule 1.1, rule 1.2, and rule 1.3: use the approved words.
    ///
    /// A word that the dictionary does not hold can be a technical noun or a
    /// technical verb, which rules 1.5 and 1.12 permit. Thus an unknown word
    /// gives a warning and not an error.
    fn check_word_approval(&self, block: &Block, tokens: &[Token], i: usize, bare: &str, out: &mut Vec<Finding>) {
        let token = &tokens[i];
        if bare.len() < 2 || bare.contains('-') {
            return;
        }
        if let Some(entries) = self.dict.lookup(bare) {
            if entries.iter().any(|e| e.approved) {
                return;
            }
            // Rule 1.6: the dictionary can give the same word back as a
            // technical noun. Then only the verb is incorrect. The checker
            // does not know the part of speech, thus it reports the word only
            // where the words around it show a verb (`is_verb`), and as a
            // warning.
            //
            // An inflected form is not the verb. "forced" and "forcing" are
            // each a participle, and rule 3.3 permits a past participle as an
            // adjective. Thus the checker gives no report for such a form.
            if entries.iter().any(|e| e.technical_noun) {
                let inflected = bare != entries[0].word;
                if !inflected && is_verb(tokens, i) {
                    out.push(Finding {
                        rule: "STE-1.6",
                        severity: Severity::Warning,
                        line: block.line,
                        message: format!(
                            "\"{}\" is correct only as a technical noun, and not as a verb",
                            token.raw
                        ),
                        excerpt: token.raw.clone(),
                    });
                }
                return;
            }
            let entry = &entries[0];
            out.push(Finding {
                rule: "STE-1.1",
                severity: Severity::Error,
                line: block.line,
                message: format!("\"{}\" is not approved, use: {}", token.raw, entry.suggestion()),
                excerpt: token.raw.clone(),
            });
            return;
        }
        if !self.dict.is_known(bare) {
            out.push(Finding {
                rule: "STE-1.5",
                severity: Severity::Warning,
                line: block.line,
                message: format!(
                    "\"{}\" is not in the dictionary, add it to the technical terms or replace it",
                    token.raw
                ),
                excerpt: token.raw.clone(),
            });
        }
    }

    /// Rule 3.4, rule 3.5, and rule 3.6: the verb forms and the voice.
    fn check_verb_forms(&self, block: &Block, tokens: &[Token], i: usize, out: &mut Vec<Finding>) {
        let word = tokens[i].word.as_str();
        let Some(next) = tokens.get(i + 1) else {
            return;
        };
        let next_word = next.word.as_str();

        // Rule 3.4: "have" with a past participle makes a tense that is not
        // approved, such as the present perfect.
        //
        // A conjunction after the word shows a list of nouns, and not a verb.
        // "It has read and write access" is one example. Thus the checker skips
        // that construction.
        let list_follows = tokens
            .get(i + 2)
            .map(|t| t.word == "and" || t.word == "or")
            .unwrap_or(false);
        if HAVE_FORMS.contains(&word) && self.dict.is_past_participle(next_word) && !list_follows {
            out.push(Finding {
                rule: "STE-3.4",
                severity: Severity::Error,
                line: block.line,
                message: format!(
                    "\"{} {}\" is not an approved tense, use the simple past or the simple present",
                    tokens[i].raw, next.raw
                ),
                excerpt: format!("{} {}", tokens[i].raw, next.raw),
            });
            return;
        }

        if !BE_FORMS.contains(&word) {
            return;
        }

        // Rule 3.5: the "-ing" form is only a technical noun or a modifier,
        // thus a progressive tense is not approved.
        if next_word.ends_with("ing") && next_word.len() > 4 {
            out.push(Finding {
                rule: "STE-3.5",
                severity: Severity::Error,
                line: block.line,
                message: format!(
                    "\"{} {}\" is a progressive tense, use the simple present tense",
                    tokens[i].raw, next.raw
                ),
                excerpt: format!("{} {}", tokens[i].raw, next.raw),
            });
            return;
        }

        // Rule 3.6: use the active voice. In a description, the passive voice is
        // permitted only when the agent is unknown.
        //
        // A form of "be" with a past participle has two meanings, and a machine
        // can not select between them:
        //   * The passive voice: "The data is sent by the server."
        //   * An adjective, which rule 3.3 permits: "The switch is closed."
        //
        // The word "by" after the participle shows that the agent is known.
        // That construction is the passive voice, thus it is an error.
        //
        // With no agent, the construction is correct much more frequently than
        // it is incorrect. A report for each of them trains a reader to ignore
        // the output. Thus the checker gives that report only with the `--voice`
        // option, for a review of the voice alone.
        let participle = tokens
            .get(i + 1)
            .filter(|t| self.dict.is_past_participle(&t.word))
            .or_else(|| tokens.get(i + 2).filter(|t| self.dict.is_past_participle(&t.word)));
        let Some(participle) = participle else { return };
        let agent_at = tokens.iter().skip(i + 1).take(4).any(|t| t.word == "by");

        if agent_at {
            out.push(Finding {
                rule: "STE-3.6",
                severity: Severity::Error,
                line: block.line,
                message: format!(
                    "\"{} {} ... by\" is the passive voice with a known agent, use the active voice",
                    tokens[i].raw, participle.raw
                ),
                excerpt: format!("{} {}", tokens[i].raw, participle.raw),
            });
        } else if self.voice {
            out.push(Finding {
                rule: "STE-3.6",
                severity: Severity::Warning,
                line: block.line,
                message: format!(
                    "\"{} {}\" can be the passive voice, use the active voice unless the agent is unknown",
                    tokens[i].raw, participle.raw
                ),
                excerpt: format!("{} {}", tokens[i].raw, participle.raw),
            });
        }
    }
}

fn word_finding(block: &Block, raw: &str, replacement: &str) -> Finding {
    let message = if replacement.is_empty() {
        format!("\"{raw}\" is not permitted in this project")
    } else {
        format!("\"{raw}\" is not permitted in this project, use: {replacement}")
    };
    Finding {
        rule: "WORD",
        severity: Severity::Error,
        line: block.line,
        message,
        excerpt: raw.to_string(),
    }
}

fn first_words(text: &str, count: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().take(count).collect();
    let joined = words.join(" ");
    if text.split_whitespace().count() > count {
        format!("{joined} ...")
    } else {
        joined
    }
}

fn around(text: &str, needle: char) -> String {
    match text.char_indices().find(|(_, c)| *c == needle) {
        Some((at, _)) => {
            let start = text[..at].char_indices().rev().nth(30).map(|(i, _)| i).unwrap_or(0);
            let end = text[at..]
                .char_indices()
                .nth(20)
                .map(|(i, _)| at + i)
                .unwrap_or(text.len());
            text[start..end].trim().to_string()
        }
        None => first_words(text, 10),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::md;

    fn check(source: &str, strict: bool) -> Vec<Finding> {
        check_with(source, strict, true)
    }

    fn check_with(source: &str, strict: bool, long_dash: bool) -> Vec<Finding> {
        let dict = Dictionary::for_tests();
        let technical: HashSet<String> = [
            "chunk",
            "chunks",
            "grit",
            "sand",
            "tick",
            "ticks",
            "server",
            "client",
            "input",
            "inputs",
            "port",
            "ports",
            "material",
            "materials",
            "water",
            "file",
            "files",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let doc = md::parse(source);
        let lists = Lists::default();
        let words = BTreeMap::from([
            ("utilise".to_string(), "use".to_string()),
            ("in order to".to_string(), "to".to_string()),
        ]);
        let checker = Checker {
            dict: &dict,
            technical: &technical,
            lists: &lists,
            words: &words,
            limits: Limits::default(),
            approval: true,
            procedural: doc.procedural,
            voice: true,
        };
        let mut levels = default_levels();
        if strict {
            levels.insert("STE-1.5", Level::Error);
        }
        if long_dash {
            levels.insert("LONG-DASH", Level::Error);
        }
        doc.blocks
            .iter()
            .flat_map(|b| checker.check_block(b))
            .filter_map(|mut f| {
                f.severity = resolve(&f, &levels)?;
                Some(f)
            })
            .collect()
    }

    fn has(findings: &[Finding], rule: &str) -> bool {
        findings.iter().any(|f| f.rule == rule)
    }

    #[test]
    fn accepts_a_compliant_sentence() {
        let out = check("The server sends the data to the client.\n", false);
        assert!(out.is_empty(), "unexpected findings: {out:?}");
    }

    #[test]
    fn reports_a_word_that_is_not_approved() {
        let out = check("Ensure that the port is open.\n", false);
        assert!(has(&out, "STE-1.1"), "{out:?}");
        assert!(out[0].message.contains("MAKE SURE"));
    }

    #[test]
    fn a_technical_noun_as_a_verb_is_a_warning() {
        // `force (v)` is not approved, but `FORCE (TN)` is a technical noun.
        for text in [
            "The explosion can force the door.\n",
            "Force the door open.\n",
            "Do not force the door.\n",
        ] {
            let out = check(text, false);
            let f = out.iter().find(|f| f.excerpt.eq_ignore_ascii_case("force"));
            let f = f.unwrap_or_else(|| panic!("a finding for force in {text:?}: {out:?}"));
            assert_eq!(f.rule, "STE-1.6", "{out:?}");
            assert_eq!(f.severity, Severity::Warning, "{out:?}");
        }
    }

    #[test]
    fn a_technical_noun_as_a_noun_gives_no_report() {
        for text in [
            "The explosion gives a force to the body.\n",
            "Each token, key, and password is on the server.\n",
            "Force is a vector.\n",
        ] {
            let out = check(text, false);
            assert!(out.iter().all(|f| f.rule != "STE-1.6"), "{text:?}: {out:?}");
        }
    }

    #[test]
    fn reports_a_headword_of_more_than_one_word() {
        // The dictionary holds "prior to" as one headword. A test of one word
        // at a time does not find it.
        let out = check("Do the test prior to the round.\n", false);
        let f = out
            .iter()
            .find(|f| f.rule == "STE-1.1")
            .expect("a finding for the phrase");
        assert_eq!(f.excerpt, "prior to", "{out:?}");
        assert!(f.message.contains("BEFORE"), "{out:?}");
    }

    #[test]
    fn accepts_an_approved_headword_of_more_than_one_word() {
        // "make sure" and "in progress" are each approved as one headword.
        let out = check("Make sure that the test is in progress.\n", false);
        assert!(out.iter().all(|f| f.rule != "STE-1.1"), "{out:?}");
    }

    #[test]
    fn reports_a_phrasal_verb_that_the_dictionary_holds() {
        let out = check("The host will shut down the server.\n", false);
        let f = out
            .iter()
            .find(|f| f.excerpt == "shut down")
            .expect("a finding for shut down");
        assert_eq!(f.rule, "STE-1.1", "{out:?}");
    }

    #[test]
    fn reports_a_semicolon() {
        let out = check("The sand falls; the water flows.\n", false);
        assert!(has(&out, "STE-8.1"), "{out:?}");
    }

    #[test]
    fn reports_a_long_dash() {
        let out = check("The sketch closes \u{2014} the extrude starts.\n", false);
        assert!(has(&out, "LONG-DASH"), "{out:?}");
    }

    #[test]
    fn permits_a_long_dash_without_the_option() {
        let out = check_with("The sketch closes \u{2014} the extrude starts.\n", false, false);
        assert!(!has(&out, "LONG-DASH"), "{out:?}");
    }

    #[test]
    fn reports_a_contraction() {
        let out = check("The client doesn't send the input.\n", false);
        assert!(has(&out, "STE-4.2"), "{out:?}");
    }

    #[test]
    fn reports_a_latin_abbreviation() {
        let out = check("Use a material, e.g. water.\n", false);
        assert!(has(&out, "STE-GR-6"), "{out:?}");
    }

    #[test]
    fn reports_british_spelling() {
        let out = check("The tool will initialise the colour table.\n", false);
        assert!(has(&out, "STE-1.14"), "{out:?}");
    }

    #[test]
    fn a_plural_noun_after_a_be_form_is_not_the_passive_voice() {
        // "causes" is the third person form of CAUSE and a plural noun. The
        // dictionary prints CAUSES before CAUSED, thus only "caused" is the
        // past participle.
        let out = check("A material and a barrel are two causes.\n", false);
        assert!(
            out.iter().all(|f| f.rule != "STE-3.6"),
            "unexpected voice finding: {out:?}"
        );
    }

    #[test]
    fn a_noun_list_after_have_is_not_the_perfect_tense() {
        // "It has read and write access" is a list of nouns, and not a tense.
        let out = check("Each chunk has read and write access.\n", false);
        assert!(
            out.iter().all(|f| f.rule != "STE-3.4"),
            "unexpected tense finding: {out:?}"
        );
    }

    #[test]
    fn reports_the_passive_voice_with_an_agent() {
        let out = check("The data is sent by the server.\n", false);
        let f = out.iter().find(|f| f.rule == "STE-3.6").expect("a voice finding");
        assert_eq!(f.severity, Severity::Error, "{out:?}");
    }

    #[test]
    fn reports_a_progressive_tense() {
        let out = check("The server is sending the data.\n", false);
        assert!(has(&out, "STE-3.5"), "{out:?}");
    }

    #[test]
    fn reports_the_present_perfect_tense() {
        let out = check("The server has sent the data.\n", false);
        assert!(has(&out, "STE-3.4"), "{out:?}");
    }

    #[test]
    fn reports_a_long_sentence() {
        let long = format!("The server {} sends the data now.\n", "always ".repeat(24));
        let out = check(&long, false);
        assert!(has(&out, "STE-6.3"), "{out:?}");
    }

    #[test]
    fn reports_a_long_paragraph() {
        let out = check(
            "One is here. Two is here. Three is here. Four is here. Five is here. Six is here. Seven is here.\n",
            false,
        );
        assert!(has(&out, "STE-6.6"), "{out:?}");
    }

    #[test]
    fn reports_gendered_language() {
        let out = check("The user opens his file.\n", false);
        assert!(has(&out, "STE-GR-7"), "{out:?}");
    }

    #[test]
    fn treats_a_technical_noun_as_permitted() {
        let out = check("The chunk holds the sand.\n", false);
        assert!(!has(&out, "STE-1.5"), "{out:?}");
    }

    #[test]
    fn warns_about_an_unknown_word() {
        let out = check("The shader reads the buffer.\n", false);
        assert!(has(&out, "STE-1.5"), "{out:?}");
        assert_eq!(out[0].severity, Severity::Warning);
    }

    #[test]
    fn strict_mode_makes_an_unknown_word_an_error() {
        let out = check("The shader reads the buffer.\n", true);
        let f = out.iter().find(|f| f.rule == "STE-1.5").expect("a word finding");
        assert_eq!(f.severity, Severity::Error);
    }

    #[test]
    fn reports_a_word_of_the_configuration() {
        let out = check("Utilise the server in order to send the data.\n", false);
        let words: Vec<&str> = out
            .iter()
            .filter(|f| f.rule == "WORD")
            .map(|f| f.excerpt.as_str())
            .collect();
        assert_eq!(words, ["Utilise", "in order to"], "{out:?}");
    }

    #[test]
    fn with_no_dictionary_only_the_grammar_rules_apply() {
        let dict = Dictionary::empty();
        let technical = HashSet::new();
        let lists = Lists::default();
        let words = BTreeMap::new();
        let checker = Checker {
            dict: &dict,
            technical: &technical,
            lists: &lists,
            words: &words,
            limits: Limits::default(),
            approval: false,
            procedural: false,
            voice: false,
        };
        let doc = md::parse("Utilize the shader; it doesn't work, e.g. here. The data is sent by the server.\n");
        let rules: Vec<&str> = doc
            .blocks
            .iter()
            .flat_map(|b| checker.check_block(b))
            .map(|f| f.rule)
            .collect();
        assert!(rules.contains(&"STE-8.1"), "{rules:?}");
        assert!(rules.contains(&"STE-4.2"), "{rules:?}");
        assert!(rules.contains(&"STE-GR-6"), "{rules:?}");
        assert!(rules.contains(&"STE-3.6"), "{rules:?}");
        assert!(!rules.iter().any(|r| r.starts_with("STE-1.")), "{rules:?}");
    }

    #[test]
    fn names_a_rule_in_each_form() {
        assert_eq!(rule_id("1.5"), Some("STE-1.5"));
        assert_eq!(rule_id("ste-gr-7"), Some("STE-GR-7"));
        assert_eq!(rule_id("gr-6"), Some("STE-GR-6"));
        assert_eq!(rule_id("long-dash"), Some("LONG-DASH"));
        assert_eq!(rule_id("9.9"), None);
    }

    #[test]
    fn ignores_code_and_headings_for_the_length_limit() {
        let source = "# A heading that has many words in it and goes past the descriptive limit of words\n";
        let out = check(source, false);
        assert!(!has(&out, "STE-6.3"), "{out:?}");
    }
}
