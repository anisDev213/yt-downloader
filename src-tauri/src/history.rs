use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::download::{Options, QueueItem};

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: u64,
    pub item: QueueItem,
    pub options: Options,
    pub status: String,
    pub message: String,
    pub path: Option<String>,
    pub finished_at: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    #[serde(flatten)]
    pub record: Record,
    pub missing: bool,
}

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn new_id() -> u64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    millis * 1000 + SEQUENCE.fetch_add(1, Ordering::Relaxed) % 1000
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn missing_for(path: Option<&str>) -> bool {
    path.is_some_and(|p| !Path::new(p).exists())
}

pub fn read_file(path: &Path) -> Vec<Record> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write_file(path: &Path, records: &[Record]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(records).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("history.json"))
}

pub fn append(app: &AppHandle, record: Record) -> Result<(), String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = file(app)?;
    let mut records = read_file(&path);
    records.push(record);
    write_file(&path, &records)
}

pub fn load(app: &AppHandle) -> Vec<HistoryRecord> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(path) = file(app) else {
        return Vec::new();
    };
    let mut records = read_file(&path);
    records.sort_by(|a, b| b.finished_at.cmp(&a.finished_at));
    records
        .into_iter()
        .map(|record| {
            let missing = record.status == "done" && missing_for(record.path.as_deref());
            HistoryRecord { record, missing }
        })
        .collect()
}

pub fn remove(app: &AppHandle, id: u64) -> Result<(), String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = file(app)?;
    let mut records = read_file(&path);
    records.retain(|r| r.id != id);
    write_file(&path, &records)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u64, path: Option<&str>) -> Record {
        Record {
            id,
            item: QueueItem {
                title: format!("video {id}"),
                url: "https://youtu.be/x".into(),
                index: None,
                channel: None,
                thumbnail: None,
            },
            options: Options {
                format: "mp4".into(),
                quality: "best".into(),
                dest: r"C:\Videos".into(),
                skip_downloaded: true,
            },
            status: "done".into(),
            message: String::new(),
            path: path.map(String::from),
            finished_at: id,
        }
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("yt-downloader-tests");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn bad_json_loads_as_empty() {
        let path = temp_file("bad.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(read_file(&path).is_empty());
    }

    #[test]
    fn two_appends_keep_both_records() {
        let path = temp_file("two.json");
        let mut records = read_file(&path);
        records.push(sample(1, None));
        write_file(&path, &records).unwrap();
        let mut records = read_file(&path);
        records.push(sample(2, None));
        write_file(&path, &records).unwrap();
        assert_eq!(read_file(&path).len(), 2);
    }

    #[test]
    fn ids_survive_a_round_trip_through_javascript() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert!(a < 9_007_199_254_740_991 && b < 9_007_199_254_740_991);
    }

    #[test]
    fn record_without_path_is_not_missing() {
        assert!(!missing_for(None));
    }

    #[test]
    fn record_with_deleted_file_is_missing() {
        let path = temp_file("gone.mp4");
        assert!(missing_for(path.to_str()));
    }
}
