# KhmerDoc Analyzer (KhmerDocument)

A desktop application for extracting and structuring text from Khmer documents.
It reads **PDF, DOCX and image files** (PNG, JPG, TIFF), runs **Khmer OCR** when
needed, classifies the extracted text into document blocks, and shows the result
in a Khmer-friendly UI.

The UI is a single static HTML page bundled into a **Tauri 2** desktop shell; the
document processing lives in a reusable Rust library (`doc_analyzer`).

## Features

- Open files from disk or paste images / PDFs straight from the clipboard.
- Khmer OCR via Tesseract, with language selection: `khm`, `eng` or `khm+eng`.
- Scanned PDF fallback: pages are rendered to PNG and OCR'd when a PDF has no
  extractable text.
- DOCX text extraction (unzips `word/document.xml` and parses it).
- Batch image gallery with thumbnails, previous/next navigation and a zoomable
  full-size lightbox.
- Selectable Khmer display fonts (Google Sans, Siemreap, Hanuman/Kantumruy Pro,
  Battambang, system fonts, monospace), persisted in `localStorage`.
- Copy the whole result or a single line, with or without type markers
  (`•`, page markers) and without line numbers.
- JSON / Markdown export helpers in the library (`doc_analyzer::exporter`).

## Project structure

```
KhmerDocument/
├─ Cargo.toml                  # Workspace root (shared lockfile/target; placeholder crate)
├─ doc_analyzer/               # Core Rust library (parsing, OCR, analysis, export)
│  ├─ Cargo.toml
│  └─ src/
│     ├─ lib.rs                # Public module exports
│     ├─ model.rs              # Document, DocumentBlock, BlockType
│     ├─ parser.rs             # PDF / DOCX / image ingestion + OCR fallback
│     ├─ analyzer.rs           # Khmer heading / list / page heuristics
│     ├─ exporter.rs           # JSON and Markdown export
│     └─ ocr_env.rs            # Tesseract + tessdata discovery
└─ src-tauri/                  # Tauri 2 desktop application
   ├─ Cargo.toml               # Binary crate `tauri-doc`
   ├─ tauri.conf.json          # App config (product name, window, bundle)
   ├─ capabilities/default.json
   ├─ src/main.rs              # Tauri commands: process_document_flow, process_pasted_bytes
   ├─ ui/
   │  ├─ index.html            # Single-file HTML/CSS/JS frontend
   │  └─ fonts/                # Bundled Khmer-capable fonts
   └─ tests/khmer_tests.rs     # Khmer Unicode round-trip test
```

## How it works

1. The UI calls a Tauri command with either a file path
   (`process_document_flow`) or raw bytes from the clipboard
   (`process_pasted_bytes`).
2. `doc_analyzer::parser::parse_document` dispatches on the file extension:
   - **Images** → Tesseract OCR directly.
   - **PDF** → native text extraction first; if the text is empty (scanned PDF),
     each page is rendered with `pdftoppm` and OCR'd.
   - **DOCX** → unzip and parse `word/document.xml` with `quick-xml`.
3. Extracted lines are classified into `BlockType`s (heading, paragraph, list
   item, page number, …).
4. The `Document` is serialized to JSON and returned to the UI, which renders
   each block with a line number gutter and a per-line copy button.

## Requirements

- **Rust** toolchain (the `src-tauri` crate uses edition 2024, so Rust 1.85+).
- **Tauri prerequisites** for your OS (on Windows: WebView2; see
  <https://tauri.app/start/prerequisites/>).
- **Tesseract OCR** with Khmer language data:
  - `khm.traineddata` (required for Khmer OCR), optionally `eng.traineddata`.
  - Tesseract is searched for in bundled resources, next to the executable,
    common Windows install paths (`C:\Program Files\Tesseract-OCR`), and `PATH`.
  - `TESSDATA_PREFIX` is honored as a tessdata location.
- **Poppler `pdftoppm`** (on `PATH`) for OCR of scanned PDFs.

## Build and run

Development:

```bash
cd src-tauri
cargo run
```

With the Tauri CLI (if installed):

```bash
cd src-tauri
cargo tauri dev
```

Build a Windows installer (NSIS / MSI targets are configured):

```bash
cd src-tauri
cargo tauri build
```

Run the tests:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

## Supported input formats

| Format          | Extension              | Handling                          |
| --------------- | ---------------------- | --------------------------------- |
| PDF (text)      | `.pdf`                 | Native text extraction            |
| PDF (scanned)   | `.pdf`                 | Render pages + Khmer OCR          |
| Word document   | `.docx`                | XML extraction via `quick-xml`     |
| Images          | `.png .jpg .jpeg .tif .tiff` | Khmer OCR via Tesseract       |

## Data model

A parsed document is a `Document { source_filename, blocks }`, where each
`DocumentBlock { block_type, content, page_number }` carries pristine Khmer
Unicode text. Supported block types:

`Heading(level)`, `Paragraph`, `ListItem`, `Table { rows }`, `Caption`,
`Header`, `Footer`, `PageNumber(page)`.

## Notes

- The UI requires `withGlobalTauri: true` (set in `src-tauri/tauri.conf.json`)
  because it accesses `window.__TAURI__` directly.
- The app is currently Windows-oriented: Tesseract discovery hardcodes Windows
  install paths (it still falls back to `tesseract` on `PATH`).
