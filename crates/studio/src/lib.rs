mod download;
mod ipc;
mod journal;
mod menu;
mod project;
mod recovery;
mod samples;
mod settings;
mod shapes;
mod studio;

pub use ipc::{Endpoint, Fault};
pub use samples::Sample;
pub use settings::Settings;
pub use studio::Studio;

use ipc::endpoints::shortcuts;
use tauri::{Emitter, Manager};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Studio::default())
        .setup(|app| {
            let file = app.path().app_config_dir()?.join("settings.json");
            let studio = app.state::<Studio>();
            studio.settings.attach(&file);
            studio.recovery.start(&studio.settings)?;
            studio.journal.attach(&studio.settings);
            let handle = app.handle().clone();
            studio
                .journal
                .listen(move |entry| drop(handle.emit(journal::EVENT, entry)));
            app.set_menu(
                studio
                    .menus
                    .build(app.handle(), &shortcuts::keymap(&studio))?,
            )?;
            Ok(())
        })
        .on_menu_event(|app, event| {
            let _ = app.emit(menu::EVENT, event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![ipc::call])
        .build(tauri::generate_context!())
        .expect("the studio window failed to start")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let studio = app.state::<Studio>();
                studio.recovery.finish(&studio.settings);
            }
        });
}
