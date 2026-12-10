//! Sentences, tokens, and the STE word count.
//!
//! Section 8 of ASD-STE100 gives the count rules. Rule 8.5 counts the text in
//! parentheses as one word. Rule 8.6 counts a number, a number with a unit, an
//! abbreviation, an alphanumeric identifier, quoted text, a title, and a proper
//! noun as one word. Rule 8.7 counts a hyphenated word as one word. Rule 8.4
//! gives a colon the same effect as a period in a vertical list.

#[derive(Debug, Clone)]
pub struct Sentence {
    /// The sentence text, with the terminator.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The word, in lower case, with the outer punctuation removed.
    pub word: String,
    /// The word as the writer typed it.
    pub raw: String,
    /// True when rule 8.5, 8.6, or 8.7 makes this token exempt from the word
    /// rules, such as a number, an abbreviation, or a code identifier.
    pub opaque: bool,
}

/// Divides a block into sentences. A period, a question mark, an exclamation
/// mark, and a colon each end a sentence.
pub fn sentences(text: &str) -> Vec<Sentence> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            '.' | '!' | '?' | ':' if depth == 0 => {
                if c == '.' && is_inner_period(&chars, i) {
                    i += 1;
                    continue;
                }
                let end = run_end(&chars, i);
                let slice: String = chars[start..end].iter().collect();
                if !slice.trim().is_empty() {
                    out.push(Sentence {
                        text: slice.trim().to_string(),
                    });
                }
                i = end;
                start = end;
                continue;
            }
            _ => {}
        }
        i += 1;
    }

    let tail: String = chars[start..].iter().collect();
    if !tail.trim().is_empty() {
        out.push(Sentence {
            text: tail.trim().to_string(),
        });
    }
    out
}

/// True when a period belongs to a number or to an abbreviation, and does not
/// end a sentence.
fn is_inner_period(chars: &[char], at: usize) -> bool {
    let next = chars.get(at + 1).copied();
    let prev = chars.get(at.wrapping_sub(1)).copied();
    // A decimal point, such as "0.5".
    if prev.map(|c| c.is_ascii_digit()).unwrap_or(false) && next.map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return true;
    }
    // A single letter before the period, such as "e.g." or "U.S.".
    if prev.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
        && chars
            .get(at.wrapping_sub(2))
            .map(|c| !c.is_ascii_alphanumeric())
            .unwrap_or(true)
        && next.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
    {
        return true;
    }
    // A period that no space follows, and that is not the last character.
    matches!(next, Some(n) if !n.is_whitespace() && n != '"' && n != '\'' && n != ')')
}

/// The end of a run of terminators, together with the closing quotation mark.
fn run_end(chars: &[char], at: usize) -> usize {
    let mut end = at + 1;
    while end < chars.len() && matches!(chars[end], '.' | '!' | '?' | '"' | '\'' | ')') {
        end += 1;
    }
    end
}

/// Divides a sentence into the tokens that the STE word count uses.
pub fn tokens(sentence: &str) -> Vec<Token> {
    let chars: Vec<char> = sentence.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Rule 8.5: the text in parentheses counts as one word.
        if c == '(' {
            let end = crate::md::skip_bracketed(&chars, i, '(', ')');
            out.push(Token {
                word: String::from("(...)"),
                raw: chars[i..end].iter().collect(),
                opaque: true,
            });
            i = end;
            continue;
        }
        // Rule 8.6: quoted text counts as one word.
        if c == '"' {
            let end = chars[i + 1..]
                .iter()
                .position(|q| *q == '"')
                .map(|p| i + p + 2)
                .unwrap_or(chars.len());
            out.push(Token {
                word: String::from("\"...\""),
                raw: chars[i..end].iter().collect(),
                opaque: true,
            });
            i = end;
            continue;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '(' && chars[i] != '"' {
            i += 1;
        }
        let raw: String = chars[start..i].iter().collect();
        if let Some(token) = make_token(&raw) {
            out.push(token);
        }
    }
    out
}

fn make_token(raw: &str) -> Option<Token> {
    let trimmed =
        raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’' && c != '-' && c != '_' && c != '/');
    if trimmed.is_empty() {
        return None;
    }
    let word = trimmed.to_lowercase();
    let opaque = is_opaque(trimmed);
    Some(Token {
        word,
        raw: trimmed.to_string(),
        opaque,
    })
}

/// True when rule 8.6 or rule 8.7 makes a token exempt from the word rules.
fn is_opaque(word: &str) -> bool {
    // A number, or a number with a unit, such as "64" or "20ms".
    if word.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return true;
    }
    // The placeholder that the Markdown reader writes for a code span.
    if word == "CODE" {
        return true;
    }
    // An abbreviation or an acronym, such as "QUIC" or "GPU".
    let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase()) {
        return true;
    }
    // An alphanumeric identifier, such as "Rapier2D" or "wgpu_core".
    if word.contains('_') || word.contains('/') {
        return true;
    }
    if word.chars().any(|c| c.is_ascii_digit()) && word.chars().any(|c| c.is_alphabetic()) {
        return true;
    }
    // Rule 8.7: a hyphenated word counts as one word, and the checker reads
    // each part on its own, thus the token stays visible to the word rules.
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The STE word count of a sentence.
    fn word_count(sentence: &str) -> usize {
        tokens(sentence).len()
    }

    #[test]
    fn divides_text_into_sentences() {
        let out = sentences("The sand falls. The water flows.");
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, "The sand falls.");
        assert_eq!(out[1].text, "The water flows.");
    }

    #[test]
    fn a_colon_ends_a_sentence() {
        // Rule 8.4.
        let out = sentences("The chunk holds three items: a grid, a mask, and a hash.");
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn a_decimal_point_does_not_end_a_sentence() {
        let out = sentences("The density is 0.5 for this material.");
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn parentheses_count_as_one_word() {
        // Rule 8.5.
        assert_eq!(word_count("Make sure that the switch is off (the light is off)."), 8);
    }

    #[test]
    fn a_number_with_a_unit_counts_as_one_word() {
        // Rule 8.6.
        assert_eq!(word_count("The tick rate is 60Hz."), 5);
    }

    #[test]
    fn quoted_text_counts_as_one_word() {
        // Rule 8.6.
        assert_eq!(word_count("Set the mode to \"relay only\" now."), 6);
    }

    #[test]
    fn marks_an_abbreviation_as_opaque() {
        let t = tokens("The GPU reads the data.");
        let gpu = t.iter().find(|t| t.raw == "GPU").expect("GPU is a token");
        assert!(gpu.opaque);
    }

    #[test]
    fn keeps_a_hyphenated_word_visible() {
        let t = tokens("Use a server-authoritative model.");
        assert!(t.iter().any(|t| t.word == "server-authoritative"));
    }
}
