use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, Clamp, HeaderBar, StatusPage, Toast, ToastOverlay, ToolbarView,
    WindowTitle,
};
use gtk::{
    gdk, gio, glib, ActionBar, Box, Button, DropDown, DropTarget, FileDialog, FileFilter, Label,
    Orientation, ScrolledWindow, Spinner, Stack, StringList, TextView,
};
use leptess::LepTess;
use poppler::Document;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const APP_ID: &str = "org.example.Ocr";

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    let header = HeaderBar::new();
    header.set_show_start_title_buttons(false);

    // Links: Sauberes Dropdown-Menü für Sprache ("Arabisch" statt "العربية")
    let lang_model = StringList::new(&["Sprache erkennen", "Arabisch", "Deutsch", "Englisch"]);
    let lang_dropdown = DropDown::builder()
        .model(&lang_model)
        .tooltip_text("Sprache wählen")
        .build();
    header.pack_start(&lang_dropdown);

    // Mitte: Titel "OCR" (oder aktueller Dateiname)
    let window_title = WindowTitle::new("OCR", "");
    header.set_title_widget(Some(&window_title));

    // Rechts: Öffnen-Icon, Spinner & Kopieren-Button
    let copy_btn = Button::builder()
        .icon_name("edit-copy-symbolic")
        .label("Kopieren")
        .sensitive(false)
        .css_classes(["suggested-action"])
        .build();
    header.pack_end(&copy_btn);

    let open_header_btn = Button::builder()
        .icon_name("document-open-symbolic")
        .tooltip_text("PDF oder Bild öffnen")
        .build();
    // ohne Ordner-Icon oben rechts

    let spinner = Spinner::new();
    header.pack_end(&spinner);

    // Startansicht
    let open_hero_btn = Button::builder()
        .label("PDF oder Bild auswählen")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .build();

    let status_page = StatusPage::builder()
        .icon_name("scanner-symbolic")
        .title("OCR")
        .description("Öffne eine Datei oder ziehe ein PDF bzw. Bild direkt hier hinein.")
        .child(&open_hero_btn)
        .build();

    // Ergebnisansicht
    let text_view = TextView::builder()
        .editable(true)
        .wrap_mode(gtk::WrapMode::Word)
        .top_margin(20)
        .bottom_margin(20)
        .left_margin(24)
        .right_margin(24)
        .pixels_below_lines(4)
        .build();

    let scrolled = ScrolledWindow::builder()
        .vexpand(true)
        .child(&text_view)
        .build();

    let card_box = Box::builder()
        .orientation(Orientation::Vertical)
        .css_classes(["card"])
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    card_box.append(&scrolled);

    let clamp = Clamp::builder()
        .maximum_size(880)
        .child(&card_box)
        .build();

    // Untere Aktionsleiste
    let action_bar = ActionBar::new();
    action_bar.set_revealed(false);

    let clear_btn = Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Text verwerfen & zurück zur Startseite")
        .css_classes(["flat"])
        .build();
    action_bar.pack_start(&clear_btn);

    let stats_label = Label::builder()
        .label("0 Wörter · 0 Zeichen")
        .css_classes(["dim-label", "caption"])
        .build();
    action_bar.set_center_widget(Some(&stats_label));

    let save_btn = Button::builder()
        .icon_name("document-save-symbolic")
        .label("Als .txt speichern")
        .css_classes(["flat"])
        .build();
    action_bar.pack_end(&save_btn);

    let stats_clone = stats_label.clone();
    text_view.buffer().connect_changed(move |buf| {
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        let words = text.split_whitespace().count();
        let chars = text.chars().count();
        stats_clone.set_label(&format!("{words} Wörter · {chars} Zeichen"));
    });

    let stack = Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .build();
    stack.add_named(&status_page, Some("welcome"));
    stack.add_named(&clamp, Some("result"));
    stack.set_visible_child_name("welcome");

    let toast_overlay = ToastOverlay::new();
    toast_overlay.set_child(Some(&stack));

    let toolbar_view = ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&toast_overlay));
    toolbar_view.add_bottom_bar(&action_bar);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("OCR")
        .default_width(880)
        .default_height(620)
        .content(&toolbar_view)
        .build();

    let current_path: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));

    let get_selected_lang = {
        let lang_dropdown = lang_dropdown.clone();
        move || -> String {
            match lang_dropdown.selected() {
                1 => "ara".to_string(),
                2 => "deu".to_string(),
                3 => "eng".to_string(),
                _ => "deu+eng".to_string(),
            }
        }
    };
    let process_file = {
        let text_view = text_view.clone();
        let stack = stack.clone();
        let spinner = spinner.clone();
        let copy_btn = copy_btn.clone();
        let action_bar = action_bar.clone();
        let window_title = window_title.clone();
        let get_selected_lang = get_selected_lang.clone();
        let current_path = current_path.clone();

        move |path: PathBuf| {
            *current_path.borrow_mut() = Some(path.clone());

            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Dokument")
                .to_string();

            let lang_code = get_selected_lang();

            window_title.set_title(&file_name);
            window_title.set_subtitle("Texterkennung läuft...");
            spinner.start();
            copy_btn.set_sensitive(false);
            stack.set_visible_child_name("result");
            action_bar.set_revealed(true);
            text_view.buffer().set_text("Dokument wird verarbeitet, bitte warten...");

            let (sender, receiver) = async_channel::bounded::<String>(1);
            let path_clone = path.clone();

            std::thread::spawn(move || {
                let result = run_ocr(&path_clone, &lang_code);
                let _ = sender.send_blocking(result);
            });

            let text_view = text_view.clone();
            let spinner = spinner.clone();
            let copy_btn = copy_btn.clone();
            let window_title = window_title.clone();

            glib::spawn_future_local(async move {
                if let Ok(extracted) = receiver.recv().await {
                    text_view.buffer().set_text(&extracted);
                    spinner.stop();
                    window_title.set_subtitle("Fertig");
                    copy_btn.set_sensitive(!extracted.trim().is_empty());
                }
            });
        }
    };

    // Sprachwechsel im Dropdown erkennt offenes Dokument automatisch neu
    {
        let current_path = current_path.clone();
        let process_file = process_file.clone();
        lang_dropdown.connect_selected_notify(move |_| {
            let path = current_path.borrow().clone();
            if let Some(path) = path {
                process_file(path);
            }
        });
    }

    // Drag & Drop
    let drop_target = DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
    let process_drop = process_file.clone();
    let toast_drop = toast_overlay.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(file) = value.get::<gio::File>() {
            if let Some(path) = file.path() {
                process_drop(path);
                return true;
            }
        }
        toast_drop.add_toast(Toast::new("Datei konnte nicht geladen werden"));
        false
    });
    toolbar_view.add_controller(drop_target);

    // Kopieren
    let text_view_copy = text_view.clone();
    let toast_copy = toast_overlay.clone();
    copy_btn.connect_clicked(move |_| {
        let buf = text_view_copy.buffer();
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        if let Some(display) = gdk::Display::default() {
            display.clipboard().set_text(&text);
            toast_copy.add_toast(Toast::new("Text kopiert"));
        }
    });

    // Als .txt speichern
    let window_save = window.clone();
    let text_view_save = text_view.clone();
    let toast_save = toast_overlay.clone();
    save_btn.connect_clicked(move |_| {
        let dialog = FileDialog::builder()
            .title("Text speichern")
            .initial_name("ocr-text.txt")
            .build();

        let text_view_inner = text_view_save.clone();
        let toast_inner = toast_save.clone();
        dialog.save(Some(&window_save), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    let buf = text_view_inner.buffer();
                    let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                    if fs::write(&path, text.as_str()).is_ok() {
                        toast_inner.add_toast(Toast::new("Als Textdatei gespeichert"));
                    } else {
                        toast_inner.add_toast(Toast::new("Fehler beim Speichern"));
                    }
                }
            }
        });
    });

    // Zurück zur Startseite
    let stack_clear = stack.clone();
    let action_bar_clear = action_bar.clone();
    let copy_btn_clear = copy_btn.clone();
    let text_view_clear = text_view.clone();
    let title_clear = window_title.clone();
    let current_path_clear = current_path.clone();
    clear_btn.connect_clicked(move |_| {
        *current_path_clear.borrow_mut() = None;
        text_view_clear.buffer().set_text("");
        stack_clear.set_visible_child_name("welcome");
        action_bar_clear.set_revealed(false);
        copy_btn_clear.set_sensitive(false);
        title_clear.set_title("OCR");
        title_clear.set_subtitle("");
    });

    // Datei-Dialog
    let trigger_open = {
        let window = window.clone();
        let process_file = process_file.clone();

        move || {
            let filter = FileFilter::new();
            filter.set_name(Some("PDF & Bilder (PNG, JPG, WebP, TIFF)"));
            filter.add_mime_type("application/pdf");
            filter.add_mime_type("image/*");

            let filters = gio::ListStore::new::<FileFilter>();
            filters.append(&filter);

            let dialog = FileDialog::builder()
                .title("Datei auswählen")
                .filters(&filters)
                .build();

            let process_inner = process_file.clone();
            dialog.open(Some(&window), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        process_inner(path);
                    }
                }
            });
        }
    };

    let trigger_open_1 = trigger_open.clone();
    open_header_btn.connect_clicked(move |_| trigger_open_1());

    let trigger_open_2 = trigger_open;
    open_hero_btn.connect_clicked(move |_| trigger_open_2());

    window.present();
}

fn run_ocr(path: &Path, lang: &str) -> String {
    let mut lt = match LepTess::new(None, lang) {
        Ok(engine) => engine,
        Err(e) => return format!("Fehler beim Starten von Tesseract ({lang}): {e}"),
    };
    let _ = lt.set_variable(leptess::Variable::TesseditPagesegMode, "3");

    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "pdf" {
        let uri = format!("file://{}", path.to_string_lossy());
        let doc = match Document::from_file(&uri, None) {
            Ok(d) => d,
            Err(e) => return format!("PDF-Fehler: {e}"),
        };

        let mut full_text = String::new();
        let total = doc.n_pages();
        for i in 0..total {
            if let Some(page) = doc.page(i) {
                if let Some(direct_text) = page.text() {
                    if direct_text.trim().len() > 20 {
                        if total > 1 {
                            full_text.push_str(&format!(
                                "--- Seite {} ---\n{}\n\n",
                                i + 1,
                                direct_text.trim()
                            ));
                        } else {
                            full_text.push_str(direct_text.trim());
                        }
                        continue;
                    }
                }

                let (w, h) = page.size();
                let scale = 300.0 / 72.0;
                let surface = cairo::ImageSurface::create(
                    cairo::Format::ARgb32,
                    (w * scale) as i32,
                    (h * scale) as i32,
                )
                .unwrap();

                {
                    let ctx = cairo::Context::new(&surface).unwrap();
                    ctx.set_source_rgb(1.0, 1.0, 1.0);
                    ctx.paint().unwrap();
                    ctx.scale(scale, scale);
                    page.render(&ctx);
                }

                let mut png_buf = Vec::new();
                surface.write_to_png(&mut png_buf).unwrap();

                if lt.set_image_from_mem(&png_buf).is_ok() {
                    lt.set_source_resolution(300);
                    if let Ok(text) = lt.get_utf8_text() {
                        if total > 1 {
                            full_text.push_str(&format!(
                                "--- Seite {} ---\n{}\n\n",
                                i + 1,
                                text.trim()
                            ));
                        } else {
                            full_text.push_str(text.trim());
                        }
                    }
                }
            }
        }
        full_text
    } else {
        let loaded = if let Ok(img) = image::open(path) {
            use image::GenericImageView;
            let (w, h) = img.dimensions();
            let gray = img.grayscale();
            let processed = if w < 2500 {
                gray.resize(w * 2, h * 2, image::imageops::FilterType::Lanczos3)
            } else {
                gray
            };
            let mut png_buf = Vec::new();
            if processed
                .write_to(&mut std::io::Cursor::new(&mut png_buf), image::ImageFormat::Png)
                .is_ok()
            {
                lt.set_image_from_mem(&png_buf).is_ok()
            } else {
                lt.set_image(path).is_ok()
            }
        } else {
            lt.set_image(path).is_ok()
        };

        if !loaded {
            return "Bild konnte nicht geladen werden".to_string();
        }
        lt.set_source_resolution(300);
        lt.get_utf8_text()
            .map(|t| t.trim().to_string())
            .unwrap_or_else(|e| format!("OCR-Fehler: {e}"))
    }
}
