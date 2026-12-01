//! Host of the ShapePilot interface (`shapepilot_ui`): the default window since version 0.2. It
//! keeps the interface language, display settings (ribbon, Quick Access Toolbar, mouse wheel) and
//! the default page settings in eframe's storage and acts on the interface's requests: Exit
//! closes the window, "Open CAD Interface" starts this program again with `--cad` and closes.

use std::path::PathBuf;

use shapepilot_ui::docfile::FileAsk;
use shapepilot_ui::{FILES_KEY, FRAMES_KEY, LANG_KEY, Lang, PAGE_KEY, STYLE_KEY, ShapeApp, UI_KEY};

pub(crate) struct ShapeHost {
    app: ShapeApp,
}

impl ShapeHost {
    /// `file`: a drawing or template to open; `data_dir`: folder for recovery files and backups.
    pub(crate) fn new(cc: &eframe::CreationContext<'_>, file: Option<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        ShapeApp::setup(&cc.egui_ctx);
        let lang = cc.storage.and_then(|s| s.get_string(LANG_KEY)).map(|c| Lang::from_code(&c)).unwrap_or_default();
        let mut app = ShapeApp::new(cadcraft_engine::build_version(), lang);
        if let Some(settings) = cc.storage.and_then(|s| s.get_string(UI_KEY)) {
            app.apply_settings(&settings);
        }
        if let Some(page) = cc.storage.and_then(|s| s.get_string(PAGE_KEY)) {
            app.apply_default_page(&page);
        }
        if let Some(lib) = cc.storage.and_then(|s| s.get_string(FRAMES_KEY)) {
            app.apply_library(&lib);
        }
        if let Some(style) = cc.storage.and_then(|s| s.get_string(STYLE_KEY)) {
            app.apply_style_json(&style);
        }
        if let Some(files) = cc.storage.and_then(|s| s.get_string(FILES_KEY)) {
            app.apply_files_json(&files);
        }
        app.file_dialog = Some(Box::new(file_dialog));
        app.set_data_dir(data_dir);
        app.find_recovery();
        if let Some(f) = file {
            app.open_file(&f);
        }
        app.start_fonts();
        Self { app }
    }
}

impl eframe::App for ShapeHost {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.app.ui(ui);
        let requests = std::mem::take(&mut self.app.requests);
        if requests.open_cad {
            match open_cad() {
                Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => {
                    log::warn!("could not start the CAD interface: {e}");
                    self.app.set_status(format!("CAD: {e}"));
                }
            }
        }
        if requests.quit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(LANG_KEY, self.app.lang.code().to_string());
        storage.set_string(UI_KEY, self.app.settings());
        storage.set_string(PAGE_KEY, self.app.default_page_json());
        storage.set_string(FRAMES_KEY, self.app.library_json());
        storage.set_string(STYLE_KEY, self.app.style_json());
        storage.set_string(FILES_KEY, self.app.files_json());
    }
}

/// The system's file dialog.
fn file_dialog(ask: &FileAsk) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title(&ask.title);
    for (label, exts) in &ask.filters {
        d = d.add_filter(label, exts.as_slice());
    }
    if let Some(dir) = &ask.dir {
        d = d.set_directory(dir);
    }
    if ask.save {
        d.set_file_name(&ask.name).save_file()
    } else {
        d.pick_file()
    }
}

/// Start this program again with `--cad`. Inside an AppImage the AppImage file is started (the
/// mounted copy disappears when this process ends); its runtime sets its own variables again.
fn open_cad() -> std::io::Result<()> {
    let exe = match std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) {
        Some(appimage) => appimage,
        None => std::env::current_exe()?,
    };
    std::process::Command::new(exe)
        .arg("--cad")
        .env_remove("APPIMAGE")
        .env_remove("APPDIR")
        .env_remove("ARGV0")
        .env_remove("OWD")
        .spawn()
        .map(|_| ())
}
