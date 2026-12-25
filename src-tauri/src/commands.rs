use std::os::windows::process::CommandExt;
use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::download::{self, Options, Queue, QueueItem};
use crate::info::{self, MediaInfo, Quality};
use crate::settings::{self, Settings};
use crate::tools::{self, ToolStatus};

#[tauri::command]
pub async fn item_qualities(url: String) -> Result<Vec<Quality>, String> {
    let tools = tools::require()?;
    info::item_qualities(&tools.ytdlp, url.trim()).await
}

#[tauri::command]
pub fn check_tools() -> ToolStatus {
    tools::detect()
}

#[tauri::command]
pub async fn fetch_info(url: String) -> Result<MediaInfo, String> {
    let tools = tools::require()?;
    info::fetch(&tools.ytdlp, url.trim()).await
}

#[tauri::command]
pub fn start_downloads(
    app: AppHandle,
    queue: State<'_, Arc<Queue>>,
    options: Options,
    items: Vec<QueueItem>,
) -> Result<Vec<u64>, String> {
    if items.is_empty() {
        return Err("Nothing selected.".to_string());
    }
    let tools = tools::require()?;
    std::fs::create_dir_all(&options.dest).map_err(|e| format!("Cannot use folder: {e}"))?;
    Ok(download::enqueue(app, queue.inner().clone(), tools, options, items))
}

#[tauri::command]
pub fn cancel_job(queue: State<'_, Arc<Queue>>, id: u64) {
    queue.cancel(id);
}

#[tauri::command]
pub fn cancel_all(queue: State<'_, Arc<Queue>>) {
    queue.cancel_all();
}

#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    std::process::Command::new("explorer")
        .raw_arg(format!("\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open file: {e}"))
}

#[tauri::command]
pub fn show_in_folder(path: String) -> Result<(), String> {
    let target = std::path::Path::new(&path);
    let mut command = std::process::Command::new("explorer");
    if target.exists() {
        command.raw_arg(format!("/select,\"{path}\""));
    } else {
        let folder = target
            .parent()
            .ok_or_else(|| "The file's folder is unknown.".to_string())?;
        command.raw_arg(format!("\"{}\"", folder.display()));
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open folder: {e}"))
}

#[tauri::command]
pub fn load_history(app: AppHandle) -> Vec<crate::history::HistoryRecord> {
    crate::history::load(&app)
}

#[tauri::command]
pub fn remove_history(app: AppHandle, id: u64) -> Result<(), String> {
    crate::history::remove(&app, id)
}

#[tauri::command]
pub fn load_settings(app: AppHandle) -> Settings {
    settings::load(&app)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    settings::save(&app, &settings)
}
