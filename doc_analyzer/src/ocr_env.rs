use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone)]
pub struct TesseractConfig {
    pub exe_path: PathBuf,
    pub tessdata_dir: Option<PathBuf>,
}

fn has_khmer_traineddata(dir: &Path) -> bool {
    dir.join("khm.traineddata").is_file()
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

    candidates.into_iter().find(|c| has_khmer_traineddata(c))
}

pub fn resolve_tesseract(app: Option<&AppHandle>) -> Result<TesseractConfig, String> {
    let mut exe_candidates: Vec<PathBuf> = Vec::new();
    let mut dir_candidates: Vec<PathBuf> = Vec::new();

    // 1. Tauri bundled resource directory ($RESOURCE)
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

    // 2. Executable directory (portable layout: app.exe next to tesseract/ or tessdata/)
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            exe_candidates.push(exe_dir.join("tesseract").join("tesseract.exe"));
            exe_candidates.push(exe_dir.join("tesseract.exe"));
            exe_candidates.push(exe_dir.join("resources").join("tesseract").join("tesseract.exe"));
            dir_candidates.push(exe_dir.to_path_buf());
            dir_candidates.push(exe_dir.join("tesseract"));
        }
    }

    // 3. Common Windows installation paths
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
            if has_khmer_traineddata(&p) {
                tessdata_dir = Some(p);
            } else if has_khmer_traineddata(&p.join("tessdata")) {
                tessdata_dir = Some(p.join("tessdata"));
            }
        }
    }

    Ok(TesseractConfig {
        exe_path: resolved_exe,
        tessdata_dir,
    })
}

pub fn run_khmer_ocr(app: Option<&AppHandle>, image_path: &Path) -> Result<String, String> {
    let cfg = resolve_tesseract(app)?;

    let mut cmd = Command::new(&cfg.exe_path);
    cmd.arg(image_path).arg("stdout").arg("-l").arg("khm");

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