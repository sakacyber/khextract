use crate::model::{BlockType, Document, DocumentBlock};

/// Classify extracted text into document blocks.
///
/// Heuristics, in priority order:
/// - Official Khmer document header lines and explicit section keywords
///   (ជំពូក / ផ្នែក = Heading 1, មាត្រា / ប្រការ = Heading 2).
/// - Bullet lines become list items (marker stripped; the UI re-adds it).
/// - Numbered lines (`1.`, `១.`, `1.1`, ...) that do not end a sentence
///   become headings; numbered lines ending in `។` become list items.
/// - A short line set apart by blank lines, with no sentence-ending
///   punctuation, is treated as a heading. Short wrapped lines inside a
///   paragraph stay paragraphs.
/// - Standalone page markers (`ទំព័រ ២`, `Page 2`, a lone number between
///   blank lines) become page-number blocks.
pub fn analyze_structure(filename: &str, raw_text: &str) -> Document {
    struct Line {
        text: String,
        blank_before: bool,
        blank_after: bool,
    }

    let mut lines: Vec<Line> = Vec::new();
    let mut blank_pending = true; // start of document counts as blank before
    for raw in raw_text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            blank_pending = true;
            if let Some(last) = lines.last_mut() {
                last.blank_after = true;
            }
            continue;
        }
        lines.push(Line {
            text: trimmed.to_string(),
            blank_before: blank_pending,
            blank_after: false,
        });
        blank_pending = false;
    }

    let mut blocks = Vec::new();
    let mut current_page = 1usize;

    for line in &lines {
        let text = line.text.as_str();

        if let Some(page) = page_marker(text, line.blank_before, line.blank_after) {
            current_page = page;
            blocks.push(DocumentBlock {
                block_type: BlockType::PageNumber(page),
                content: String::new(),
                page_number: page,
            });
            continue;
        }

        let (block_type, content) = classify(text, line.blank_before, line.blank_after);
        blocks.push(DocumentBlock {
            block_type,
            content,
            page_number: current_page,
        });
    }

    Document {
        source_filename: filename.to_string(),
        blocks,
    }
}

fn classify(text: &str, blank_before: bool, blank_after: bool) -> (BlockType, String) {
    let char_count = text.chars().count();
    let ends_sentence = text.ends_with('។') || text.ends_with('?') || text.ends_with('!');

    // Official document header lines.
    if text.starts_with("ព្រះរាជាណាចក្រកម្ពុជា") || text.starts_with("ជាតិ សាសនា ព្រះមហាក្សត្រ") {
        return (BlockType::Heading(1), text.to_string());
    }

    // Explicit section keywords.
    if text.starts_with("ជំពូក") || text.starts_with("ផ្នែក") {
        return (BlockType::Heading(1), text.to_string());
    }
    if text.starts_with("មាត្រា") || text.starts_with("ប្រការ") {
        return (BlockType::Heading(2), text.to_string());
    }

    // Common standalone section titles.
    const SECTION_TITLES: [&str; 6] = [
        "សេចក្តីផ្តើម",
        "សេចក្តីសន្និដ្ឋាន",
        "អារម្ភកថា",
        "ឯកសារយោង",
        "ឧបសម្ព័ន្ធ",
        "បញ្ជីមាតិកា",
    ];
    if char_count <= 60 && SECTION_TITLES.iter().any(|t| text.starts_with(t)) {
        return (BlockType::Heading(2), text.to_string());
    }

    // Bullet list items (checked before headings so short bullets stay lists).
    if let Some(stripped) = strip_bullet(text) {
        return (BlockType::ListItem, stripped.to_string());
    }
    if is_parenthesized_number_list(text) {
        return (BlockType::ListItem, text.to_string());
    }

    // Khmer-letter sections: ក. ខ. គ. ... Short ones are subheadings,
    // longer ones ending a sentence are list items.
    if is_khmer_letter_marker(text) {
        if char_count <= 60 && !ends_sentence {
            return (BlockType::Heading(3), text.to_string());
        }
        return (BlockType::ListItem, text.to_string());
    }

    // Numbered sections / items: 1. ១. 1.1 ១.១ ...
    if let Some(level) = numbered_level(text) {
        if char_count <= 80 && !ends_sentence {
            return (BlockType::Heading(level), text.to_string());
        }
        return (BlockType::ListItem, text.to_string());
    }

    // Label lines ending in a colon.
    if char_count <= 60 && (text.ends_with('៖') || text.ends_with(':')) {
        return (BlockType::Heading(2), text.to_string());
    }

    // All-caps Latin headings.
    if char_count <= 60 && is_all_caps(text) {
        return (BlockType::Heading(2), text.to_string());
    }

    // Short line set apart by blank lines, without sentence punctuation.
    let ends_punctuation =
        ends_sentence || text.ends_with('.') || text.ends_with(',') || text.ends_with(';');
    if char_count <= 60 && !ends_punctuation && (blank_before || blank_after) {
        return (BlockType::Heading(2), text.to_string());
    }

    (BlockType::Paragraph, text.to_string())
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || ('\u{17E0}'..='\u{17E9}').contains(&c)
}

fn digit_value(c: char) -> Option<usize> {
    if c.is_ascii_digit() {
        c.to_digit(10).map(|d| d as usize)
    } else if ('\u{17E0}'..='\u{17E9}').contains(&c) {
        Some(c as usize - '\u{17E0}' as usize)
    } else {
        None
    }
}

fn parse_number(text: &str) -> Option<usize> {
    if text.is_empty() || !text.chars().all(is_digit) {
        return None;
    }
    let mut value = 0usize;
    for c in text.chars() {
        value = value.checked_mul(10)?.checked_add(digit_value(c)?)?;
    }
    Some(value)
}

/// Returns the page number if the line is only a page marker.
fn page_marker(text: &str, blank_before: bool, blank_after: bool) -> Option<usize> {
    if let Some(rest) = text.strip_prefix("ទំព័រ") {
        return parse_number(rest.trim());
    }
    if let Some(rest) = text.strip_prefix("Page ") {
        return parse_number(rest.trim());
    }
    // A lone short number between blank lines is most likely a page number.
    if blank_before && blank_after && text.chars().count() <= 3 {
        return parse_number(text);
    }
    None
}

fn strip_bullet(text: &str) -> Option<&str> {
    let first = text.chars().next()?;
    if !matches!(first, '•' | '◦' | '▪' | '·' | '-' | '*' | '–' | '—') {
        return None;
    }
    let rest = &text[first.len_utf8()..];
    if !rest.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let stripped = rest.trim_start();
    if stripped.is_empty() {
        None
    } else {
        Some(stripped)
    }
}

fn is_parenthesized_number_list(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if chars.first() != Some(&'(') {
        return false;
    }
    let mut i = 1;
    while i < chars.len() && is_digit(chars[i]) {
        i += 1;
    }
    i > 1 && i < chars.len() && chars[i] == ')'
}

fn is_khmer_letter_marker(text: &str) -> bool {
    let mut chars = text.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some(first), Some(marker), next) => {
            ('\u{1780}'..='\u{17A2}').contains(&first)
                && (marker == '.' || marker == ')')
                && next.map(|c| c.is_whitespace()).unwrap_or(true)
        }
        _ => false,
    }
}

/// Heading level for a numbered prefix like `1.`, `១.`, `1.1`, `2.3.1`.
/// Each number group must be 1-2 digits (so years and dates do not match),
/// and some text must follow the prefix.
fn numbered_level(text: &str) -> Option<u8> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut groups = 0usize;
    let mut saw_marker = false;

    while i < chars.len() {
        let start = i;
        while i < chars.len() && is_digit(chars[i]) {
            i += 1;
        }
        let digits = i - start;
        if digits == 0 || digits > 2 {
            return None;
        }
        groups += 1;

        if i < chars.len() && chars[i] == '.' {
            saw_marker = true;
            i += 1;
            if i < chars.len() && is_digit(chars[i]) {
                continue;
            }
            break;
        }
        if i < chars.len() && chars[i] == ')' {
            saw_marker = true;
            i += 1;
            break;
        }
        break;
    }

    if groups == 0 || !saw_marker {
        return None;
    }
    // Require whitespace (or end) after the prefix, plus actual text.
    if i < chars.len() && !chars[i].is_whitespace() {
        return None;
    }
    if !chars[i..].iter().any(|c| !c.is_whitespace()) {
        return None;
    }

    Some(((groups + 1).min(6)) as u8)
}

fn is_all_caps(text: &str) -> bool {
    let mut letters = 0;
    for c in text.chars() {
        if c.is_alphabetic() {
            if !c.is_uppercase() {
                return false;
            }
            letters += 1;
        }
    }
    letters >= 4
}
