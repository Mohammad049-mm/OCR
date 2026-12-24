# OCR (GNOME / GTK4 / Rust)

Eine native GNOME-App (GTK4 + libadwaita) zur Texterkennung (OCR) aus PDFs und Bildern für **Arabisch, Deutsch und Englisch**.

## Voraussetzungen (Fedora)
```bash
sudo dnf install rust cargo gtk4-devel libadwaita-devel \
tesseract tesseract-devel tesseract-langpack-ara tesseract-langpack-deu tesseract-langpack-eng \
poppler-glib-devel clang-devel
```

## Starten
```bash
cargo run --release
```
