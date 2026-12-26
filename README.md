# OCR (GNOME / GTK4 / Rust)

A fast, native GNOME desktop application (GTK4 + libadwaita) for Optical Character Recognition (OCR) from images and PDF documents supporting **English, German, and Arabic**.

## Features
- **Images & PDFs:** Supports common image formats (PNG, JPG, WebP, TIFF, BMP) as well as multi-page PDF documents.
- **Smart PDF Handling:** Extracts embedded text directly from digital PDFs and applies OCR (rendered at 300 DPI) only to scanned pages.
- **Image Preprocessing:** Automatic grayscale conversion and 2× Lanczos3 upscaling to improve accuracy on small fonts and screenshots.
- **Multilingual:** Supports *Auto-detect (German + English)*, *Arabic*, *German*, and *English* — automatically re-running recognition when switching languages.
- **GNOME Integration:** Clean libadwaita interface with drag-and-drop support, one-click clipboard copy, and `.txt` export.

## Prerequisites

### Fedora
```bash
sudo dnf install rust cargo gcc pkgconf-pkg-config \
  gtk4-devel libadwaita-devel poppler-glib-devel clang-devel \
  tesseract tesseract-devel leptonica-devel \
  tesseract-langpack-ara tesseract-langpack-deu tesseract-langpack-eng
```

### Ubuntu / Debian
Install the required system libraries and Tesseract language packs:
```bash
sudo apt update && sudo apt install -y build-essential pkg-config clang libclang-dev \
  libgtk-4-dev libadwaita-1-dev libpoppler-glib-dev \
  tesseract-ocr libtesseract-dev libleptonica-dev \
  tesseract-ocr-ara tesseract-ocr-deu tesseract-ocr-eng
```

> **Note:** The `rustc` and `cargo` packages in the default Ubuntu/Debian repositories are often too old for recent `gtk4` and `libadwaita` crates. Install an up-to-date Rust toolchain via [rustup](https://rustup.rs):
> ```bash
> curl --proto '=https' --tlsv1.2 -sSf https://rustup.rs | sh
> ```

## Build & Run
```bash
cargo run --release
```
