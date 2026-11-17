// Prevents additional console window on Windows in release builds, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use doc_analyzer::parser;
use tauri::command;
use std::path::PathBuf;

#[command]
async fn process_document_flow(file_path: String) -> Result<serde_json::Value, String> {
    let path = PathBuf::from(file_path);

    // Parse document (PDF text extraction, DOCX XML parsing, or Tesseract OCR for Khmer images)
    let doc = parser::parse_document(&path)?;

    // Serialize document hierarchy to JSON for the frontend WebView2 UI
    let json_value = serde_json::to_value(&doc)
        .map_err(|e| format!("JSON Serialization Error: {}", e))?;

    Ok(json_value)
}


fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init()) // Register Tauri dialog plugin
        .invoke_handler(tauri::generate_handler![process_document_flow])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}