mod args;
mod commands;
mod download;
mod history;
mod info;
mod progress;
mod settings;
mod tools;

use std::sync::Arc;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(download::Queue::new()))
        .invoke_handler(tauri::generate_handler![
            commands::check_tools,
            commands::fetch_info,
            commands::item_qualities,
            commands::start_downloads,
            commands::cancel_job,
            commands::cancel_all,
            commands::open_file,
            commands::show_in_folder,
            commands::load_history,
            commands::remove_history,
            commands::load_settings,
            commands::save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running YT Downloader");
}
