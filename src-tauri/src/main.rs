// Prevents additional console window on Windows in release builds, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use doc_analyzer::exporter;
use doc_analyzer::model::Document;
use doc_analyzer::ocr_env;
use doc_analyzer::parser;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{command, AppHandle};

#[command]
async fn process_document_flow(
    app: AppHandle,
    file_path: String,
    ocr_lang: Option<String>,
) -> Result<serde_json::Value, String> {
    let path = PathBuf::from(file_path);
    let _ocr_cfg = ocr_env::resolve_tesseract(Some(&app))?;

    let doc = parser::parse_document(&path, Some(&app), ocr_lang.as_deref())?;

    serde_json::to_value(&doc).map_err(|e| format!("JSON Serialization Error: {}", e))
}

#[command]
async fn process_pasted_bytes(
    app: AppHandle,
    data: Vec<u8>,
    extension: String,
    file_name: Option<String>,
    ocr_lang: Option<String>,
) -> Result<serde_json::Value, String> {
    if data.is_empty() {
        return Err("ទិន្នន័យដែលបានផាត់ (Pasted data) ទទេ។".to_string());
    }

    let clean_ext = extension.trim_start_matches('.').to_lowercase();
    let allowed = ["pdf", "png", "jpg", "jpeg", "tiff", "docx"];
    if !allowed.contains(&clean_ext.as_str()) {
        return Err(format!("មិនគាំទ្រទម្រង់ឯកសារដែលបានផាត់៖ .{}", clean_ext));
    }

    let _ocr_cfg = ocr_env::resolve_tesseract(Some(&app))?;

    let base_name = file_name.unwrap_or_else(|| "clipboard_input".to_string());
    let temp_path = std::env::temp_dir().join(format!(
        "khmer_doc_paste_{}_{}.{}",
        std::process::id(),
        base_name,
        clean_ext
    ));

    fs::write(&temp_path, &data)
        .map_err(|e| format!("បរាជ័យក្នុងការបង្កើតឯកសារបណ្តោះអាសន្ន៖ {}", e))?;

    let parse_result = parser::parse_document(&temp_path, Some(&app), ocr_lang.as_deref());
    let _ = fs::remove_file(&temp_path);

    let doc = parse_result?;
    serde_json::to_value(&doc).map_err(|e| format!("JSON Serialization Error: {}", e))
}

#[command]
async fn export_document(
    path: String,
    format: String,
    document: serde_json::Value,
) -> Result<String, String> {
    let doc: Document = serde_json::from_value(document)
        .map_err(|e| format!("ទិន្នន័យឯកសារមិនត្រឹមត្រូវ៖ {}", e))?;

    let target = Path::new(&path);
    match format.as_str() {
        "markdown" | "md" => exporter::export_markdown(&doc, target)?,
        "json" => exporter::export_json(&doc, target)?,
        "docx" => exporter::export_docx(&doc, target)?,
        _ => return Err(format!("មិនគាំទ្រទម្រង់នាំចេញ៖ {}", format)),
    }

    Ok(path)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            process_document_flow,
            process_pasted_bytes,
            export_document
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}