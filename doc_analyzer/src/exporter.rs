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

// ---- DOCX export -----------------------------------------------------------
// Minimal OOXML writer: a .docx is a zip of XML parts. No extra crates
// beyond `zip` (already used for reading DOCX).

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn docx_run(text: &str, bold: bool, italic: bool, size_half_points: u32) -> String {
    let mut rpr = String::from(
        "<w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Khmer OS\" w:cs=\"Khmer OS\"/>",
    );
    if bold {
        rpr.push_str("<w:b/><w:bCs/>");
    }
    if italic {
        rpr.push_str("<w:i/><w:iCs/>");
    }
    rpr.push_str(&format!(
        "<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/><w:lang w:val=\"km-KH\" w:bidi=\"km-KH\"/>",
        size_half_points
    ));
    format!(
        "<w:r><w:rPr>{}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
        rpr,
        xml_escape(text)
    )
}

fn docx_paragraph(style: &str, text: &str, bold: bool, italic: bool, size: u32) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{}\"/><w:spacing w:after=\"120\"/></w:pPr>{}</w:p>",
        style,
        docx_run(text, bold, italic, size)
    )
}

fn docx_table(rows: &[Vec<String>]) -> String {
    let mut xml = String::from(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>\
         <w:top w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/>\
         <w:bottom w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/>\
         <w:insideH w:val=\"single\" w:sz=\"4\"/><w:insideV w:val=\"single\" w:sz=\"4\"/>\
         </w:tblBorders></w:tblPr>",
    );
    for (row_idx, row) in rows.iter().enumerate() {
        xml.push_str("<w:tr>");
        for cell in row {
            xml.push_str("<w:tc>");
            xml.push_str(&docx_paragraph("Normal", cell, row_idx == 0, false, 24));
            xml.push_str("</w:tc>");
        }
        xml.push_str("</w:tr>");
    }
    xml.push_str("</w:tbl>");
    xml
}

const DOCX_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;

const DOCX_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const DOCX_DOCUMENT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

const DOCX_STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Khmer OS" w:cs="Khmer OS"/><w:sz w:val="24"/><w:szCs w:val="24"/><w:lang w:val="km-KH" w:bidi="km-KH"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="240"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val="36"/><w:szCs w:val="36"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="100"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val="30"/><w:szCs w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="220" w:after="80"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr></w:style>
</w:styles>"#;

pub fn export_docx(doc: &Document, path: &Path) -> Result<(), String> {
    use std::io::Write;

    let mut body = String::new();
    let title = if doc.source_filename.trim().is_empty() {
        "Khmer Document Analysis".to_string()
    } else {
        doc.source_filename.trim().to_string()
    };
    body.push_str(&docx_paragraph("Title", &title, true, false, 40));

    for block in &doc.blocks {
        match &block.block_type {
            BlockType::Heading(lvl) => {
                let (style, size) = match lvl {
                    1 => ("Heading1", 36),
                    2 => ("Heading2", 30),
                    _ => ("Heading3", 26),
                };
                body.push_str(&docx_paragraph(style, &block.content, true, false, size));
            }
            BlockType::Paragraph | BlockType::Header | BlockType::Footer => {
                if !block.content.trim().is_empty() {
                    body.push_str(&docx_paragraph("Normal", &block.content, false, false, 24));
                }
            }
            BlockType::ListItem => {
                body.push_str(&docx_paragraph(
                    "Normal",
                    &format!("\u{2022} {}", block.content),
                    false,
                    false,
                    24,
                ));
            }
            BlockType::Table { rows } => {
                body.push_str(&docx_table(rows));
            }
            BlockType::Caption => {
                body.push_str(&docx_paragraph("Normal", &block.content, false, true, 22));
            }
            BlockType::PageNumber(page) => {
                body.push_str(&docx_paragraph(
                    "Normal",
                    &format!("\u{2014} Page {} \u{2014}", page),
                    false,
                    true,
                    20,
                ));
            }
        }
    }

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134"/></w:sectPr></w:body></w:document>"#,
        body
    );

    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let parts: [(&str, &str); 4] = [
            ("[Content_Types].xml", DOCX_CONTENT_TYPES),
            ("_rels/.rels", DOCX_RELS),
            ("word/_rels/document.xml.rels", DOCX_DOCUMENT_RELS),
            ("word/styles.xml", DOCX_STYLES),
        ];
        for (name, content) in parts {
            zip.start_file(name, options).map_err(|e| e.to_string())?;
            zip.write_all(content.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        zip.start_file("word/document.xml", options)
            .map_err(|e| e.to_string())?;
        zip.write_all(document_xml.as_bytes())
            .map_err(|e| e.to_string())?;
        zip.finish().map_err(|e| e.to_string())?;
    }

    fs::write(path, cursor.into_inner()).map_err(|e| e.to_string())
}
