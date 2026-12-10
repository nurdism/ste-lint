//! Markdown segmentation.
//!
//! The checker reads prose, not markup. This module divides a Markdown file
//! into blocks and removes the markup that STE does not control. ASD-STE100
//! gives no rules for text format, thus code, link targets, and raw HTML are
//! not part of the check.

/// What kind of text a block holds. The kind selects which rules apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A heading. Rule 8.6 counts a heading as one word, thus only the word
    /// rules apply to it.
    Heading,
    /// Body text. The descriptive limit of 25 words applies (rule 6.3).
    Paragraph,
    /// One item of a bullet list or a numbered list.
    ListItem,
    /// One cell of a table. Tables hold data, thus only the word rules apply.
    TableCell,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: Kind,
    /// The line where the block starts. The first line is line 1.
    pub line: usize,
    /// The prose text, after the tool removes the markup.
    pub text: String,
}

/// The marker that tells the checker to apply the procedural sentence limit
/// of 20 words (rule 5.1) to the remainder of the file.
pub const PROCEDURAL_MARKER: &str = "<!-- ste: procedural -->";
/// The marker that tells the checker to ignore the lines that follow, until
/// the end marker.
pub const IGNORE_START: &str = "<!-- ste: ignore -->";
pub const IGNORE_END: &str = "<!-- ste: end-ignore -->";
/// The start of the marker that turns rules off for the full file:
/// `<!-- ste: disable STE-1.5, STE-GR-7 -->`.
pub const DISABLE_START: &str = "<!-- ste: disable";

pub struct Document {
    pub blocks: Vec<Block>,
    /// True when the file asks for the procedural sentence limit.
    pub procedural: bool,
    /// The rule names of each disable marker, as the writer typed them.
    pub disabled: Vec<String>,
}

pub fn parse(source: &str) -> Document {
    let mut blocks = Vec::new();
    let mut procedural = false;
    let mut disabled = Vec::new();
    let mut ignoring = false;
    let mut in_code = false;
    let mut fence = String::new();
    let mut para: Vec<(usize, String)> = Vec::new();
    // The kind of the open block: a paragraph, or a list item and its next lines.
    let mut kind = Kind::Paragraph;
    let lines: Vec<&str> = source.lines().collect();

    let mut i = 0;
    // Skip a YAML front matter block.
    if lines.first().map(|l| l.trim_end() == "---").unwrap_or(false) {
        i = 1;
        while i < lines.len() && lines[i].trim_end() != "---" {
            i += 1;
        }
        i += 1;
    }

    while i < lines.len() {
        let raw = lines[i];
        let line_no = i + 1;
        let trimmed = raw.trim();

        // A fenced code block starts and ends with three or more backticks or
        // tildes. The tool ignores everything between the two fences. This
        // test comes first, because a marker in an example is not a marker.
        if let Some(mark) = fence_marker(trimmed) {
            if in_code {
                if trimmed.starts_with(&fence) {
                    in_code = false;
                    fence.clear();
                }
            } else {
                in_code = true;
                fence = mark;
            }
            i += 1;
            continue;
        }
        if in_code {
            i += 1;
            continue;
        }

        // Each marker must start the line. Thus a marker in inline code, for
        // example in a table that tells about the markers, is text.
        if trimmed.starts_with(IGNORE_START) {
            ignoring = true;
        }
        if trimmed.starts_with(IGNORE_END) {
            ignoring = false;
            i += 1;
            continue;
        }
        if trimmed.starts_with(PROCEDURAL_MARKER) {
            procedural = true;
        }
        if let Some(rest) = trimmed.strip_prefix(DISABLE_START) {
            let names = rest.split("-->").next().unwrap_or("");
            disabled.extend(
                names
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|n| !n.is_empty())
                    .map(String::from),
            );
        }
        if ignoring {
            i += 1;
            continue;
        }

        // An empty line ends a paragraph. In a block quotation, a line that
        // holds only the ">" mark does the same work.
        if trimmed.is_empty() || trimmed == ">" {
            flush_paragraph(&mut para, &mut kind, &mut blocks);
            i += 1;
            continue;
        }

        // An indented code block holds four or more leading spaces.
        if raw.starts_with("    ") && para.is_empty() {
            i += 1;
            continue;
        }

        if let Some(text) = heading_text(trimmed) {
            flush_paragraph(&mut para, &mut kind, &mut blocks);
            push(&mut blocks, Kind::Heading, line_no, &text);
            i += 1;
            continue;
        }

        if is_table_row(trimmed) {
            flush_paragraph(&mut para, &mut kind, &mut blocks);
            for cell in table_cells(trimmed) {
                push(&mut blocks, Kind::TableCell, line_no, &cell);
            }
            i += 1;
            continue;
        }

        // A list item continues on the next lines until an empty line or a
        // different block, as a paragraph does.
        if let Some(text) = list_item_text(trimmed) {
            flush_paragraph(&mut para, &mut kind, &mut blocks);
            kind = Kind::ListItem;
            para.push((line_no, text));
            i += 1;
            continue;
        }

        if trimmed.chars().all(|c| c == '-' || c == '*' || c == '_') && trimmed.len() >= 3 {
            i += 1;
            continue;
        }

        let body = trimmed.strip_prefix("> ").unwrap_or(trimmed);
        para.push((line_no, body.to_string()));
        i += 1;
    }

    flush_paragraph(&mut para, &mut kind, &mut blocks);
    Document {
        blocks,
        procedural,
        disabled,
    }
}

fn push(blocks: &mut Vec<Block>, kind: Kind, line: usize, raw: &str) {
    let text = strip_inline(raw);
    if text.trim().is_empty() {
        return;
    }
    blocks.push(Block { kind, line, text });
}

fn flush_paragraph(para: &mut Vec<(usize, String)>, kind: &mut Kind, blocks: &mut Vec<Block>) {
    let block_kind = std::mem::replace(kind, Kind::Paragraph);
    if para.is_empty() {
        return;
    }
    let line = para[0].0;
    let joined = para.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" ");
    para.clear();
    push(blocks, block_kind, line, &joined);
}

fn fence_marker(line: &str) -> Option<String> {
    for mark in ["```", "~~~"] {
        if line.starts_with(mark) {
            return Some(mark.to_string());
        }
    }
    None
}

fn heading_text(line: &str) -> Option<String> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &line[hashes..];
    if !rest.starts_with(' ') {
        return None;
    }
    Some(rest.trim().trim_end_matches('#').trim().to_string())
}

fn is_table_row(line: &str) -> bool {
    line.starts_with('|') && line.matches('|').count() >= 2
}

fn table_cells(line: &str) -> Vec<String> {
    line.trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty() && !c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '))
        .collect()
}

fn list_item_text(line: &str) -> Option<String> {
    for mark in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some(rest.trim().to_string());
        }
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &line[digits..];
        for mark in [". ", ") "] {
            if let Some(text) = rest.strip_prefix(mark) {
                return Some(text.trim().to_string());
            }
        }
    }
    None
}

/// Removes the inline markup and keeps the prose.
///
/// Code spans become the placeholder `CODE`, because rule 8.6 counts an
/// alphanumeric identifier as one word. A link keeps its text and loses its
/// target. An image gives no prose at all.
pub fn strip_inline(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        match c {
            '`' => {
                let ticks = chars[i..].iter().take_while(|c| **c == '`').count();
                let close = find_run(&chars, i + ticks, '`', ticks);
                out.push_str("CODE");
                i = match close {
                    Some(end) => end + ticks,
                    None => chars.len(),
                };
            }
            '!' if chars.get(i + 1) == Some(&'[') => {
                // An image gives no prose.
                let after_text = skip_bracketed(&chars, i + 1, '[', ']');
                i = skip_target(&chars, after_text);
            }
            '[' => {
                let close = matching(&chars, i, '[', ']');
                match close {
                    Some(end) => {
                        out.push_str(&strip_inline(&chars[i + 1..end].iter().collect::<String>()));
                        i = skip_target(&chars, end + 1);
                    }
                    None => {
                        out.push(c);
                        i += 1;
                    }
                }
            }
            '<' => {
                // A raw HTML tag or an autolink gives no prose.
                match chars[i..].iter().position(|c| *c == '>') {
                    Some(offset) => i += offset + 1,
                    None => {
                        out.push(c);
                        i += 1;
                    }
                }
            }
            // An underscore in the middle of a word is part of that word, and
            // not an emphasis mark. CommonMark gives this rule. Thus
            // `bevy_ecs` outside a code span keeps its underscore.
            '_' if is_in_word(&chars, i) => {
                out.push(c);
                i += 1;
            }
            '*' | '_' | '~' => {
                i += 1;
            }
            '\\' => {
                if let Some(next) = chars.get(i + 1) {
                    out.push(*next);
                }
                i += 2;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True when an alphanumeric character is on each side of the position.
fn is_in_word(chars: &[char], at: usize) -> bool {
    let before = at
        .checked_sub(1)
        .and_then(|i| chars.get(i))
        .map(|c| c.is_alphanumeric())
        .unwrap_or(false);
    let after = chars.get(at + 1).map(|c| c.is_alphanumeric()).unwrap_or(false);
    before && after
}

fn find_run(chars: &[char], from: usize, target: char, count: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] == target {
            let run = chars[i..].iter().take_while(|c| **c == target).count();
            if run >= count {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn matching(chars: &[char], start: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, c) in chars[start..].iter().enumerate() {
        if *c == open {
            depth += 1;
        } else if *c == close {
            depth -= 1;
            if depth == 0 {
                return Some(start + offset);
            }
        }
    }
    None
}

/// The place after the bracket that closes the one at `start`, or the end of `chars` when none closes it.
pub(crate) fn skip_bracketed(chars: &[char], start: usize, open: char, close: char) -> usize {
    match matching(chars, start, open, close) {
        Some(end) => end + 1,
        None => chars.len(),
    }
}

/// Steps over a link target, either `(url)` or `[reference]`.
fn skip_target(chars: &[char], at: usize) -> usize {
    match chars.get(at) {
        Some('(') => skip_bracketed(chars, at, '(', ')'),
        Some('[') => skip_bracketed(chars, at, '[', ']'),
        _ => at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_link_text_and_drops_the_target() {
        assert_eq!(strip_inline("See [the guide](docs/a.md) now."), "See the guide now.");
    }

    #[test]
    fn replaces_a_code_span_with_one_token() {
        assert_eq!(strip_inline("Run `cargo test` first."), "Run CODE first.");
    }

    #[test]
    fn drops_an_image() {
        assert_eq!(strip_inline("![alt text](a.png) Text."), "Text.");
    }

    #[test]
    fn drops_emphasis_marks() {
        assert_eq!(strip_inline("This is **very** important."), "This is very important.");
        assert_eq!(strip_inline("This is _very_ important."), "This is very important.");
    }

    #[test]
    fn keeps_an_underscore_in_a_word() {
        // CommonMark gives no emphasis to an underscore in a word. Thus an
        // identifier outside a code span keeps each underscore.
        assert_eq!(strip_inline("The bevy_ecs crate."), "The bevy_ecs crate.");
        assert_eq!(strip_inline("Read terrain_bg.png."), "Read terrain_bg.png.");
    }

    #[test]
    fn ignores_a_fenced_code_block() {
        let doc = parse("Text one.\n\n```rust\nlet x = 1;\n```\n\nText two.\n");
        let paragraphs: Vec<&str> = doc
            .blocks
            .iter()
            .filter(|b| b.kind == Kind::Paragraph)
            .map(|b| b.text.as_str())
            .collect();
        assert_eq!(paragraphs, vec!["Text one.", "Text two."]);
    }

    #[test]
    fn reads_headings_and_list_items() {
        let doc = parse("# Title\n\n- First item\n- Second item\n");
        assert_eq!(doc.blocks[0].kind, Kind::Heading);
        assert_eq!(doc.blocks[0].text, "Title");
        assert_eq!(doc.blocks[1].kind, Kind::ListItem);
        assert_eq!(doc.blocks[2].text, "Second item");
    }

    #[test]
    fn a_list_item_holds_its_next_lines() {
        let doc = parse("- The first item\n  continues here.\n- Second item\n\nA paragraph.\n");
        assert_eq!(doc.blocks.len(), 3, "{:?}", doc.blocks);
        assert_eq!(doc.blocks[0].kind, Kind::ListItem);
        assert_eq!(doc.blocks[0].text, "The first item continues here.");
        assert_eq!(doc.blocks[1].text, "Second item");
        assert_eq!(doc.blocks[2].kind, Kind::Paragraph);
    }

    #[test]
    fn reads_table_cells() {
        let doc = parse("| Name | Use |\n|------|-----|\n| Sand | Falls down |\n");
        let cells: Vec<&str> = doc
            .blocks
            .iter()
            .filter(|b| b.kind == Kind::TableCell)
            .map(|b| b.text.as_str())
            .collect();
        assert_eq!(cells, vec!["Name", "Use", "Sand", "Falls down"]);
    }

    #[test]
    fn skips_the_front_matter() {
        let doc = parse("---\ntitle: A document\n---\n\nThe text.\n");
        assert_eq!(doc.blocks.len(), 1);
        assert_eq!(doc.blocks[0].text, "The text.");
    }

    #[test]
    fn an_empty_quotation_line_ends_a_paragraph() {
        // A block quotation uses a line with only ">" between two paragraphs.
        // Without this rule the checker reads the full quotation as one
        // paragraph, and rule 6.6 gives an incorrect report.
        let doc = parse("> One is here. Two is here.\n>\n> Three is here.\n");
        let paragraphs: Vec<&str> = doc
            .blocks
            .iter()
            .filter(|b| b.kind == Kind::Paragraph)
            .map(|b| b.text.as_str())
            .collect();
        assert_eq!(paragraphs, vec!["One is here. Two is here.", "Three is here."]);
    }

    #[test]
    fn a_marker_in_a_code_block_is_not_a_marker() {
        let doc = parse("```markdown\n<!-- ste: procedural -->\n<!-- ste: disable STE-1.5 -->\n```\n\nThe text.\n");
        assert!(doc.disabled.is_empty());
        assert!(!doc.procedural);
        assert_eq!(doc.blocks.len(), 1);
    }

    #[test]
    fn obeys_the_ignore_markers() {
        let doc = parse("One.\n\n<!-- ste: ignore -->\nTwo.\n<!-- ste: end-ignore -->\n\nThree.\n");
        let texts: Vec<&str> = doc.blocks.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, vec!["One.", "Three."]);
    }

    #[test]
    fn reads_a_disable_marker() {
        let doc = parse("<!-- ste: disable STE-1.5, gr-7 LONG-DASH -->\n\nThe text.\n");
        assert_eq!(doc.disabled, ["STE-1.5", "gr-7", "LONG-DASH"]);
        let doc = parse("| `<!-- ste: disable STE-1.5 -->` | The effect |\n");
        assert!(doc.disabled.is_empty());
    }

    #[test]
    fn a_marker_in_inline_code_is_text() {
        let doc = parse(
            "| `<!-- ste: procedural -->` | The effect |\n\n| `<!-- ste: ignore -->` | The start |\n\nThe text.\n",
        );
        assert!(!doc.procedural);
        let texts: Vec<&str> = doc.blocks.iter().map(|b| b.text.as_str()).collect();
        assert!(texts.contains(&"The text."), "{texts:?}");
    }
}
