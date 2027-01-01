use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone)]
pub struct TesseractConfig {
    pub exe_path: PathBuf,
    pub tessdata_dir: Option<PathBuf>,
}

/// Tauri resource resolution returns extended-length paths (\\?\C:\...)
/// with mixed slashes. Tesseract's file open cannot handle that form, so
/// strip the prefix and normalize to backslashes before handing paths over.
pub fn normalize_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().replace('/', "\\");
    let stripped = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text
    };
    PathBuf::from(stripped)
}

fn has_traineddata(dir: &Path, lang: &str) -> bool {
    dir.join(format!("{}.traineddata", lang)).is_file()
}

fn find_tessdata_near(base_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        base_dir.join("tessdata"),
        base_dir.join("resources").join("tesseract").join("tessdata"),
        base_dir.join("tesseract").join("tessdata"),
        base_dir.parent().map(|p| p.join("tessdata")).unwrap_or_default(),
        base_dir
            .parent()
            .map(|p| p.join("resources").join("tesseract").join("tessdata"))
            .unwrap_or_default(),
    ];

    candidates.into_iter().find(|c| has_traineddata(c, "khm"))
}

pub fn resolve_tesseract(app: Option<&AppHandle>) -> Result<TesseractConfig, String> {
    let mut exe_candidates: Vec<PathBuf> = Vec::new();
    let mut dir_candidates: Vec<PathBuf> = Vec::new();

    if let Some(handle) = app {
        if let Ok(res_exe) = handle
            .path()
            .resolve("resources/tesseract/tesseract.exe", BaseDirectory::Resource)
        {
            exe_candidates.push(res_exe);
        }
        if let Ok(res_dir) = handle
            .path()
            .resolve("resources/tesseract", BaseDirectory::Resource)
        {
            dir_candidates.push(res_dir);
        }
        if let Ok(res_root) = handle.path().resolve("", BaseDirectory::Resource) {
            dir_candidates.push(res_root);
        }
    }

    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            exe_candidates.push(exe_dir.join("tesseract").join("tesseract.exe"));
            exe_candidates.push(exe_dir.join("tesseract.exe"));
            exe_candidates.push(exe_dir.join("resources").join("tesseract").join("tesseract.exe"));
            dir_candidates.push(exe_dir.to_path_buf());
            dir_candidates.push(exe_dir.join("tesseract"));
        }
    }

    exe_candidates.push(PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"));
    exe_candidates.push(PathBuf::from(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe"));
    dir_candidates.push(PathBuf::from(r"C:\Program Files\Tesseract-OCR"));
    dir_candidates.push(PathBuf::from(r"C:\Program Files (x86)\Tesseract-OCR"));

    let resolved_exe = exe_candidates
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("tesseract"));

    let mut tessdata_dir = resolved_exe
        .parent()
        .and_then(|parent| find_tessdata_near(parent));

    if tessdata_dir.is_none() {
        for dir in dir_candidates {
            if let Some(found) = find_tessdata_near(&dir) {
                tessdata_dir = Some(found);
                break;
            }
        }
    }

    if tessdata_dir.is_none() {
        if let Ok(env_prefix) = std::env::var("TESSDATA_PREFIX") {
            let p = PathBuf::from(env_prefix);
            if has_traineddata(&p, "khm") {
                tessdata_dir = Some(p);
            } else if has_traineddata(&p.join("tessdata"), "khm") {
                tessdata_dir = Some(p.join("tessdata"));
            }
        }
    }

    Ok(TesseractConfig {
        exe_path: normalize_path(resolved_exe),
        tessdata_dir: tessdata_dir.map(normalize_path),
    })
}

fn select_ocr_languages(tessdata_dir: Option<&Path>) -> String {
    match tessdata_dir {
        Some(dir) if has_traineddata(dir, "khm") && has_traineddata(dir, "eng") => {
            "khm+eng".to_string()
        }
        _ => "khm".to_string(),
    }
}

fn execute_tesseract(
    cfg: &TesseractConfig,
    image_path: &Path,
    langs: &str,
) -> Result<String, String> {
    let mut cmd = Command::new(&cfg.exe_path);
    // --psm 3 (auto page segmentation) & preserve_interword_spaces=1 help mixed Khmer/English lines
    cmd.arg(image_path)
        .arg("stdout")
        .arg("-l")
        .arg(langs)
        .arg("--psm")
        .arg("3")
        .arg("-c")
        .arg("preserve_interword_spaces=1");

    if let Some(ref td) = cfg.tessdata_dir {
        cmd.arg("--tessdata-dir").arg(td);
        cmd.env("TESSDATA_PREFIX", td);
    }

    let output = cmd.output().map_err(|e| {
        format!(
            "មិនអាចដំណើរការ Tesseract ({}) បានទេ៖ {}",
            cfg.exe_path.display(),
            e
        )
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Tesseract OCR បរាជ័យ៖ {}", stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn normalize_ocr_lang(requested: Option<&str>, tessdata_dir: Option<&Path>) -> String {
    match requested.map(|s| s.trim().to_lowercase()).as_deref() {
        Some("khm") => "khm".to_string(),
        Some("eng") => "eng".to_string(),
        Some("khm+eng") | Some("eng+khm") => {
            if let Some(dir) = tessdata_dir {
                if has_traineddata(dir, "khm") && has_traineddata(dir, "eng") {
                    return "khm+eng".to_string();
                }
            }
            "khm+eng".to_string()
        }
        _ => match tessdata_dir {
            Some(dir) if has_traineddata(dir, "khm") && has_traineddata(dir, "eng") => {
                "khm+eng".to_string()
            }
            _ => "khm".to_string(),
        },
    }
}

pub fn run_khmer_ocr(
    app: Option<&AppHandle>,
    image_path: &Path,
    ocr_lang: Option<&str>,
) -> Result<String, String> {
    let cfg = resolve_tesseract(app)?;
    let chosen_lang = normalize_ocr_lang(ocr_lang, cfg.tessdata_dir.as_deref());

    match execute_tesseract(&cfg, image_path, &chosen_lang) {
        Ok(text) => Ok(text),
        Err(err) if chosen_lang == "khm+eng" => {
            // Fallback to khm-only if eng.traineddata is unavailable on a target PC
            execute_tesseract(&cfg, image_path, "khm").map_err(|_| err)
        }
        Err(err) => Err(err),
    }
}