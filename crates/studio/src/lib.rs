mod ipc;
mod samples;
mod studio;

pub use ipc::{Endpoint, Fault};
pub use samples::Sample;
pub use studio::Studio;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Studio::default())
        .invoke_handler(tauri::generate_handler![ipc::call, ipc::column])
        .run(tauri::generate_context!())
        .expect("the studio window failed to start");
}
