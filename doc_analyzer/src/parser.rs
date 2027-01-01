use crate::analyzer;
use crate::model::{BlockType, Document, DocumentBlock};
use crate::ocr_env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "tif", "tiff"];

pub fn parse_document(
    path: &Path,
    app: Option<&AppHandle>,
    ocr_lang: Option<&str>,
) -> Result<Document, String> {
    if !path.is_file() {
        return Err(format!("រកមិនឃើញឯកសារ៖ {}", path.display()));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    let mut doc = if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        let ocr_text = ocr_env::run_khmer_ocr(app, path, ocr_lang)?;
        text_to_document(&ocr_text)
    } else {
        match ext.as_str() {
            "pdf" => parse_pdf_with_ocr_fallback(path, app, ocr_lang)?,
            "docx" => parse_docx(path)?,
            _ => return Err(format!("មិនគាំទ្រប្រភេទឯកសារ៖ .{}", ext)),
        }
    };

    if doc.source_filename.is_empty() {
        doc.source_filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string();
    }

    Ok(doc)
}

fn parse_pdf_with_ocr_fallback(
    path: &Path,
    app: Option<&AppHandle>,
    ocr_lang: Option<&str>,
) -> Result<Document, String> {
    // 1. Attempt native PDF text extraction first
    let extracted_result = pdf_extract::extract_text(path);

    if let Ok(ref text) = extracted_result {
        let has_meaningful_text = text.chars().any(|c| !c.is_whitespace());
        if has_meaningful_text {
            return Ok(text_to_document(text));
        }
    }

    // 2. Scanned or image-only PDF fallback: render pages to PNG via pdftoppm (if available)
    // and run Khmer OCR on each rendered page image.
    match ocr_scanned_pdf_pages(path, app, ocr_lang) {
        Ok(ocr_doc) => Ok(ocr_doc),
        Err(ocr_err) => {
            if let Err(pdf_err) = extracted_result {
                Err(format!(
                    "មិនអាចទាញអត្ថបទ PDF បាន ({}) ហើយ OCR ទំព័រស្កេនក៏បរាជ័យដែរ៖ {}",
                    pdf_err, ocr_err
                ))
            } else {
                Err(format!(
                    "PDF ហាក់ដូចជាឯកសារស្កេន (គ្មានអត្ថបទ) ប៉ុន្តែ OCR បរាជ័យ៖ {}",
                    ocr_err
                ))
            }
        }
    }
}

/// Locate pdftoppm (Poppler). PATH first via the bare name, but also probe
/// the usual Windows install locations so the app still works when it was
/// launched before Poppler was added to PATH (stale environment).
fn resolve_pdftoppm(app: Option<&AppHandle>) -> PathBuf {
    // Bundled copy first: the installer ships Poppler under resources/poppler.
    if let Some(handle) = app {
        if let Ok(bundled) = handle
            .path()
            .resolve("resources/poppler/bin/pdftoppm.exe", BaseDirectory::Resource)
        {
            if bundled.is_file() {
                return bundled;
            }
        }
    }
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            let bundled = exe_dir
                .join("resources")
                .join("poppler")
                .join("bin")
                .join("pdftoppm.exe");
            if bundled.is_file() {
                return bundled;
            }
        }
    }

    if let Ok(custom) = std::env::var("PDFTOPPM_PATH") {
        let candidate = PathBuf::from(custom);
        if candidate.is_file() {
            return candidate;
        }
    }

    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\poppler\Library\bin\pdftoppm.exe"),
        PathBuf::from(r"C:\Program Files\poppler\Library\bin\pdftoppm.exe"),
        PathBuf::from(r"C:\Program Files (x86)\poppler\Library\bin\pdftoppm.exe"),
    ];

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let winget = Path::new(&local_app_data).join("Microsoft").join("WinGet");
        candidates.push(winget.join("Links").join("pdftoppm.exe"));

        // winget portable layout:
        // WinGet\Packages\oschwartz10612.Poppler_*\poppler-*\Library\bin\pdftoppm.exe
        if let Ok(packages) = fs::read_dir(winget.join("Packages")) {
            for package in packages.flatten() {
                let name = package.file_name().to_string_lossy().to_lowercase();
                if !name.contains("poppler") {
                    continue;
                }
                if let Ok(inner) = fs::read_dir(package.path()) {
                    for entry in inner.flatten() {
                        candidates.push(
                            entry
                                .path()
                                .join("Library")
                                .join("bin")
                                .join("pdftoppm.exe"),
                        );
                    }
                }
            }
        }
    }

    for candidate in candidates {
        if candidate.is_file() {
            return candidate;
        }
    }

    // Fall back to PATH lookup.
    PathBuf::from("pdftoppm")
}

fn ocr_scanned_pdf_pages(
    pdf_path: &Path,
    app: Option<&AppHandle>,
    ocr_lang: Option<&str>,
) -> Result<Document, String> {
    let work_dir = std::env::temp_dir().join(format!(
        "khmer_pdf_ocr_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));

    fs::create_dir_all(&work_dir)
        .map_err(|e| format!("បរាជ័យក្នុងការបង្កើតថតបណ្តោះអាសន្នសម្រាប់ PDF៖ {}", e))?;

    let prefix = work_dir.join("page");
    let status = Command::new(ocr_env::normalize_path(resolve_pdftoppm(app)))
        .arg("-png")
        .arg("-r")
        .arg("200")
        .arg(pdf_path)
        .arg(&prefix)
        .output();

    let mut blocks: Vec<DocumentBlock> = Vec::new();

    match status {
        Ok(output) if output.status.success() => {
            let mut page_images: Vec<_> = fs::read_dir(&work_dir)
                .map_err(|e| format!("បរាជ័យក្នុងការអានរូបភាពទំព័រ PDF៖ {}", e))?
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("png"))
                        .unwrap_or(false)
                })
                .collect();

            page_images.sort();

            if page_images.is_empty() {
                let _ = fs::remove_dir_all(&work_dir);
                return Err("pdftoppm មិនបានបង្កើតរូបភាពទំព័រ PDF ណាមួយឡើយ។".to_string());
            }

            for (idx, img_path) in page_images.iter().enumerate() {
                let page_num = idx + 1;
                blocks.push(DocumentBlock {
                    block_type: BlockType::PageNumber(page_num),
                    content: String::new(),
                    page_number: page_num,
                });

                let page_text = ocr_env::run_khmer_ocr(app, img_path, ocr_lang)?;
                let mut page_doc = text_to_document(&page_text);
                for block in &mut page_doc.blocks {
                    block.page_number = page_num;
                }
                blocks.extend(page_doc.blocks);
            }

            let _ = fs::remove_dir_all(&work_dir);
            Ok(Document {
                source_filename: "".to_string(),
                blocks,
            })
        }
        Ok(output) => {
            let _ = fs::remove_dir_all(&work_dir);
            let err_msg = String::from_utf8_lossy(&output.stderr);
            Err(format!("pdftoppm បរាជ័យ៖ {}", err_msg.trim()))
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&work_dir);
            Err(format!(
                "មិនអាចបំប្លែងទំព័រ PDF ទៅជារូបភាពបានទេ៖ រកមិនឃើញ pdftoppm (Poppler)។ ដំឡើងដោយពាក្យបញ្ជា៖ winget install --id oschwartz10612.Poppler --exact រួចបើកកម្មវិធីឡើងវិញ។ ({})", 
                e
            ))
        }
    }
}

fn parse_docx(path: &Path) -> Result<Document, String> {
    let file = fs::File::open(path).map_err(|e| format!("មិនអាចបើកឯកសារ DOCX បានទេ៖ {}", e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("ទម្រង់ DOCX មិនត្រឹមត្រូវ៖ {}", e))?;

    let mut xml_entry = archive
        .by_name("word/document.xml")
        .map_err(|e| format!("រកមិនឃើញ word/document.xml ក្នុង DOCX៖ {}", e))?;

    let mut xml_content = String::new();
    xml_entry
        .read_to_string(&mut xml_content)
        .map_err(|e| format!("បរាជ័យក្នុងការអាន XML ក្នុង DOCX៖ {}", e))?;

    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut reader = Reader::from_str(&xml_content);
    let mut buf = Vec::new();
    let mut in_text = false;
    let mut current_para = String::new();
    let mut paragraphs: Vec<String> = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let local_name = e.local_name();
                if local_name.as_ref() == b"t" {
                    in_text = true;
                }
            }
            Ok(Event::Text(e)) if in_text => {
                if let Ok(unescaped) = e.unescape() {
                    current_para.push_str(&unescaped);
                }
            }
            Ok(Event::End(ref e)) => {
                let local_name = e.local_name();
                if local_name.as_ref() == b"t" {
                    in_text = false;
                } else if local_name.as_ref() == b"p" {
                    let trimmed = current_para.trim().to_string();
                    if !trimmed.is_empty() {
                        paragraphs.push(trimmed);
                    }
                    current_para.clear();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("កំហុសក្នុងការវិភាគ XML នៃ DOCX៖ {}", e)),
            _ => {}
        }
        buf.clear();
    }

    // Blank line between paragraphs so the analyzer can tell headings
    // (short paragraphs) from body text.
    Ok(analyzer::analyze_structure("", &paragraphs.join("\n\n")))
}

fn text_to_document(raw_text: &str) -> Document {
    analyzer::analyze_structure("", raw_text)
}
