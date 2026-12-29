mod captures;
mod crashes;
mod database;
mod download;
pub mod harness;
mod images;
mod ipc;
mod journal;
mod library;
mod live;
mod loads;
mod logs;
mod menu;
mod notebook;
mod pipelines;
mod plugins;
mod project;
mod python;
mod recovery;
mod samples;
mod schedules;
mod settings;
mod shapes;
mod streams;
mod studio;
mod update;
mod versions;
mod windows;

pub use ipc::{Endpoint, Fault};
pub use samples::Sample;
pub use settings::Settings;
pub use studio::Studio;

use ipc::endpoints::shortcuts;
use std::sync::Arc;

use sera_desktop_core::{
    activity,
    cache::{Disk, DEFAULT_DISK_BUDGET},
};
use tauri::{Emitter, Manager};

const CONFIG: &str = "SERA_DESKTOP_CONFIG";
const TABLES: &str = "tables";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Studio::default())
        .setup(|app| {
            let folder = std::env::var_os(CONFIG)
                .map(std::path::PathBuf::from)
                .map_or_else(|| app.path().app_config_dir(), Ok)?;
            let file = folder.join("settings.json");
            let studio = app.state::<Studio>();
            studio.settings.attach(&file);
            studio.crashes.attach(&studio.settings);
            let cache = std::env::var_os(CONFIG)
                .map(|folder| std::path::PathBuf::from(folder).join("cache"))
                .map_or_else(|| app.path().app_cache_dir(), Ok)?;
            studio
                .session()
                .attach(Disk::new(cache.join(TABLES), DEFAULT_DISK_BUDGET));
            let launch = windows::Launch::parse(std::env::args());
            launch.quiet().then(|| studio.recovery.detach());
            if launch.export.is_some() {
                let _ = app.get_webview_window("main").map(|window| window.hide());
            }
            let _ = studio.launch.set(launch);
            studio.recovery.start(&studio.settings)?;
            studio.journal.attach(&studio.settings);
            logs::attach(&studio.settings);
            let handle = app.handle().clone();
            activity::sink::listen(move |entry| drop(handle.emit(logs::EVENT, entry.json())));
            sera_desktop_core::plugin::fetch_with(download::text);
            studio
                .library
                .attach(&studio.settings.directory().join(library::FOLDER));
            let handle = app.handle().clone();
            studio
                .library
                .listen(move || drop(handle.emit(library::EVENT, ())));
            studio.plugins.load(&studio.settings);
            let handle = app.handle().clone();
            studio.plugins.listen(move || {
                let studio = handle.state::<Studio>();
                let _ = studio
                    .menus
                    .build(&handle, &shortcuts::keymap(&studio))
                    .and_then(|menu| handle.set_menu(menu));
                let _ = handle.emit(plugins::EVENT, ());
            });
            plugins::develop::watch(app.handle().clone());
            let handle = app.handle().clone();
            studio
                .journal
                .listen(move |entry| drop(handle.emit(journal::EVENT, entry)));
            let handle = app.handle().clone();
            studio
                .live
                .bind(Arc::new(move |run| run(&handle.state::<Studio>())));
            studio.schedules.attach(&studio.settings);
            let handle = app.handle().clone();
            studio.schedules.listen(Box::new(move |runs| {
                drop(handle.emit(schedules::EVENT, runs))
            }));
            let handle = app.handle().clone();
            sera_desktop_core::schedule::desktop_with(Box::new(move |title, body| {
                drop(handle.emit(schedules::NOTICE, (title, body)))
            }));
            sera_desktop_core::schedule::post_with(Box::new(download::post));
            let (handle, told) = (app.handle().clone(), app.handle().clone());
            schedules::start(
                move || handle.state::<Studio>().schedules.tick(),
                move |cause| drop(told.emit(schedules::NOTICE, (schedules::PAUSED, cause))),
            )?;
            let handle = app.handle().clone();
            studio.updates.bind(Arc::new(move || handle.exit(0)));
            let handle = app.handle().clone();
            studio.exit.bind(Arc::new(move |code| handle.exit(code)));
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
                let _ = studio.updates.apply();
            }
        });
}
