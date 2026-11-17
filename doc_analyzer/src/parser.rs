use crate::model::KhmerDocument;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs;
use std::path::Path;
use std::process::Command;
use zip::ZipArchive;

pub fn parse_document(path: &Path) -> Result<KhmerDocument, String> {
    let extension = path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let filename = path.file_name().unwrap_or_default().to_string_lossy().to_string();

    let raw_text = match extension.as_str() {
        "pdf" => parse_pdf(path)?,
        "docx" => parse_docx(path)?,
        "png" | "jpg" | "jpeg" | "tiff" => parse_image_ocr(path)?,
        _ => return Err(format!("Unsupported file extension: .{}", extension)),
    };

    Ok(crate::analyzer::analyze_structure(&filename, &raw_text))
}

fn parse_pdf(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    // Try extracting embedded text first via pure Rust pdf-extract
    match pdf_extract::extract_text_from_mem(&bytes) {
        Ok(text) if !text.trim().is_empty() => Ok(text),
        _ => {
            // Fallback: If scanned PDF, render pages or invoke Tesseract on image representations
            Err("PDF contains no embedded text or requires rasterized OCR scan.".into())
        }
    }
}

fn parse_image_ocr(path: &Path) -> Result<String, String> {
    let path_str = path.to_str().ok_or("Invalid path encoding")?;
    let output = Command::new("tesseract")
        .arg(path_str)
        .arg("stdout")
        .arg("-l")
        .arg("khm")
        .output()
        .map_err(|e| format!("Failed to execute Tesseract OCR. Ensure Tesseract is installed and on PATH. Details: {}", e))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        Err(format!("Tesseract OCR failed: {}", err))
    }
}

fn parse_docx(path: &Path) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut doc_file = archive.by_name("word/document.xml").map_err(|_e| "Invalid DOCX structure".to_string())?;

    let mut xml_data = String::new();
    std::io::Read::read_to_string(&mut doc_file, &mut xml_data).map_err(|e| e.to_string())?;

    let mut reader = Reader::from_str(&xml_data);
    reader.trim_text(true);
    let mut buf = Vec::new();
    let mut text_content = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Ok(Event::Text(e)) => {
                let txt = e.unescape().unwrap_or_default();
                text_content.push_str(&txt);
                text_content.push(' ');
            }
            Ok(Event::End(e)) => {
                if e.name().as_ref() == b"w:p" {
                    text_content.push('\n');
                }
            }
            Err(e) => return Err(format!("Error parsing DOCX XML: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    Ok(text_content)
}