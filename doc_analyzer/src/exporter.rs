use std::fs;
use std::path::Path;
use crate::model::{KhmerDocument, BlockType};

pub fn export_json(doc: &KhmerDocument, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn export_markdown(doc: &KhmerDocument, path: &Path) -> Result<(), String> {
    let mut md = format!("# Khmer Document Analysis: {}\n\n", doc.source_filename);

    for block in &doc.blocks {
        match &block.block_type {
            BlockType::Heading(lvl) => {
                let hashes = "#".repeat(*lvl as usize);
                md.push_str(&format!("{} {}\n\n", hashes, block.content));
            }
            BlockType::Paragraph => {
                md.push_str(&format!("{}\n\n", block.content));
            }
            BlockType::ListItem => {
                md.push_str(&format!("* {}\n", block.content));
            }
            BlockType::Table { rows } => {
                md.push_str("\n| Table Data |\n| --- |\n");
                for row in rows {
                    let row_str = row.join(" | ");
                    md.push_str(&format!("| {} |\n", row_str));
                }
                md.push('\n');
            }
            BlockType::Caption => {
                md.push_str(&format!("*_{}_*\n\n", block.content));
            }
            BlockType::PageNumber(p) => {
                md.push_str(&format!("\n--- *Page {}* ---\n\n", p));
            }
            _ => {
                md.push_str(&format!("{}\n\n", block.content));
            }
        }
    }

    fs::write(path, md).map_err(|e| e.to_string())
}