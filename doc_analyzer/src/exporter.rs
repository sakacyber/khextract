use std::fs;
use std::path::Path;

use crate::model::{BlockType, Document};

pub fn export_json(doc: &Document, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn export_markdown(doc: &Document, path: &Path) -> Result<(), String> {
    let mut md = if doc.source_filename.trim().is_empty() {
        "# Khmer Document Analysis\n\n".to_string()
    } else {
        format!("# {}\n\n", doc.source_filename.trim())
    };

    for block in &doc.blocks {
        match &block.block_type {
            BlockType::Heading(lvl) => {
                // The document title takes '#', so headings shift one level.
                let hashes = "#".repeat(((*lvl as usize) + 1).clamp(2, 6));
                md.push_str(&format!("{} {}\n\n", hashes, block.content));
            }
            BlockType::Paragraph => {
                md.push_str(&format!("{}\n\n", block.content));
            }
            BlockType::ListItem => {
                md.push_str(&format!("- {}\n", block.content));
            }
            BlockType::Table { rows } => {
                if let Some((header, body)) = rows.split_first() {
                    let columns = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                    let render_row = |row: &[String]| {
                        let mut cells: Vec<String> =
                            row.iter().map(|c| c.replace('|', "\\|")).collect();
                        cells.resize(columns, String::new());
                        format!("| {} |\n", cells.join(" | "))
                    };
                    md.push_str(&render_row(header));
                    md.push_str(&format!("|{}|\n", " --- |".repeat(columns)));
                    for row in body {
                        md.push_str(&render_row(row));
                    }
                    md.push('\n');
                }
            }
            BlockType::Caption => {
                md.push_str(&format!("*{}*\n\n", block.content));
            }
            BlockType::PageNumber(page) => {
                md.push_str(&format!("\n--- *Page {}* ---\n\n", page));
            }
            BlockType::Header | BlockType::Footer => {
                md.push_str(&format!("{}\n\n", block.content));
            }
        }
    }

    fs::write(path, md).map_err(|e| e.to_string())
}
