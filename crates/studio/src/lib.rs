mod ipc;
mod project;
mod samples;
mod settings;
mod shapes;
mod studio;

pub use ipc::{Endpoint, Fault};
pub use samples::Sample;
pub use settings::Settings;
pub use studio::Studio;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Studio::default())
        .setup(|app| {
            let file = app.path().app_config_dir()?.join("settings.json");
            app.state::<Studio>().settings.attach(&file);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![ipc::call])
        .run(tauri::generate_context!())
        .expect("the studio window failed to start");
}
