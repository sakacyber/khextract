use regex::Regex;
use crate::model::{KhmerDocument, DocumentBlock, BlockType};

pub fn analyze_structure(filename: &str, raw_text: &str) -> KhmerDocument {
    let mut blocks = Vec::new();
    let lines = raw_text.lines();

    // Khmer numbering and heading heuristics
    // e.g., ជំពូក (Chapter), ផ្នែក (Section), មាត្រា (Article), or numeric prefixes 1., ១.
    let heading_regex = Regex::new(r#"^(ជំពូក|ផ្នែក|មាត្រា|\d+\.|\x{17E1}\x{17E0}\.)"#).unwrap();
    let bullet_regex = Regex::new(r#"^[\x{1780}-\x{17D3}\-•◦*]\s+"#).unwrap();

    let mut current_page = 1;

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Detect Page Break indicators or headers/footers
        if trimmed.contains("ទំព័រ") || trimmed.starts_with("Page ") {
            blocks.push(DocumentBlock {
                block_type: BlockType::PageNumber(current_page),
                content: trimmed.to_string(),
                page_number: current_page,
            });
            current_page += 1;
            continue;
        }

        let block_type = if heading_regex.is_match(trimmed) || trimmed.chars().count() < 60 && !trimmed.ends_with('。') && !trimmed.ends_with('.') {
            // Distinguish main heading vs subheading based on length/keywords
            if trimmed.contains("ជំពូក") || trimmed.contains("ផ្នែក") {
                BlockType::Heading(1)
            } else {
                BlockType::Heading(2)
            }
        } else if bullet_regex.is_match(trimmed) {
            BlockType::ListItem
        } else {
            BlockType::Paragraph
        };

        blocks.push(DocumentBlock {
            block_type,
            content: trimmed.to_string(),
            page_number: current_page,
        });
    }

    KhmerDocument {
        source_filename: filename.to_string(),
        blocks,
    }
}