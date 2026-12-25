use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, BufReader};
use tokio::sync::{oneshot, Semaphore};

use crate::tools::{self, Tools};
use crate::{args, history, progress};

const MAX_CONCURRENT: usize = 2;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub format: String,
    pub quality: String,
    pub dest: String,
    pub skip_downloaded: bool,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub title: String,
    pub url: String,
    pub index: Option<u32>,
    pub channel: Option<String>,
    pub thumbnail: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobUpdate {
    id: u64,
    title: String,
    status: &'static str,
    progress: f32,
    message: String,
    stage: Option<&'static str>,
    downloaded: Option<u64>,
    total: Option<u64>,
    speed: Option<String>,
    eta: Option<String>,
    path: Option<String>,
    detail: Option<String>,
    history_id: Option<u64>,
}

impl JobUpdate {
    fn new(id: u64, title: &str, status: &'static str) -> Self {
        Self {
            id,
            title: title.to_string(),
            status,
            progress: 0.0,
            message: String::new(),
            stage: None,
            downloaded: None,
            total: None,
            speed: None,
            eta: None,
            path: None,
            detail: None,
            history_id: None,
        }
    }
}

struct Failure {
    message: String,
    detail: String,
}

impl Failure {
    fn plain(message: String) -> Self {
        Self {
            detail: message.clone(),
            message,
        }
    }
}

fn emit(app: &AppHandle, update: JobUpdate) {
    let _ = app.emit("job-update", update);
}

pub struct Queue {
    next_id: AtomicU64,
    cancels: Mutex<HashMap<u64, oneshot::Sender<()>>>,
    slots: Semaphore,
}

impl Queue {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            cancels: Mutex::new(HashMap::new()),
            slots: Semaphore::new(MAX_CONCURRENT),
        }
    }

    pub fn cancel(&self, id: u64) {
        if let Some(tx) = self.cancels.lock().unwrap().remove(&id) {
            let _ = tx.send(());
        }
    }

    pub fn cancel_all(&self) {
        for (_, tx) in self.cancels.lock().unwrap().drain() {
            let _ = tx.send(());
        }
    }
}

pub fn enqueue(
    app: AppHandle,
    queue: Arc<Queue>,
    tools: Tools,
    options: Options,
    items: Vec<QueueItem>,
) -> Vec<u64> {
    items
        .into_iter()
        .map(|item| {
            let id = queue.next_id.fetch_add(1, Ordering::Relaxed);
            let (cancel_tx, cancel_rx) = oneshot::channel();
            queue.cancels.lock().unwrap().insert(id, cancel_tx);
            emit(&app, JobUpdate::new(id, &item.title, "queued"));
            tauri::async_runtime::spawn(run_job(
                app.clone(),
                queue.clone(),
                id,
                item,
                tools.clone(),
                options.clone(),
                cancel_rx,
            ));
            id
        })
        .collect()
}

async fn run_job(
    app: AppHandle,
    queue: Arc<Queue>,
    id: u64,
    item: QueueItem,
    tools: Tools,
    options: Options,
    cancel_rx: oneshot::Receiver<()>,
) {
    let files: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
    let outcome = tokio::select! {
        result = execute(&app, id, &item, &tools, &options, &queue.slots, files.clone()) => Some(result),
        _ = cancel_rx => None,
    };
    queue.cancels.lock().unwrap().remove(&id);

    match outcome {
        Some(Ok((path, already))) => {
            let message = if already { "Already downloaded".to_string() } else { String::new() };
            let history_id = save_record(&app, &item, &options, "done", &message, path.clone());
            let mut update = JobUpdate::new(id, &item.title, "done");
            update.progress = 100.0;
            update.path = path;
            update.message = message;
            update.history_id = history_id;
            emit(&app, update);
        }
        Some(Err(failure)) => {
            let history_id = save_record(&app, &item, &options, "failed", &failure.message, None);
            let mut update = JobUpdate::new(id, &item.title, "failed");
            update.message = failure.message;
            update.detail = Some(failure.detail);
            update.history_id = history_id;
            emit(&app, update);
        }
        None => {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let paths = files.lock().unwrap().clone();
            remove_partial_files(&paths);
            let history_id = save_record(&app, &item, &options, "cancelled", "Cancelled", None);
            let mut update = JobUpdate::new(id, &item.title, "cancelled");
            update.message = "Cancelled".to_string();
            update.history_id = history_id;
            emit(&app, update);
        }
    }
}

fn save_record(
    app: &AppHandle,
    item: &QueueItem,
    options: &Options,
    status: &str,
    message: &str,
    path: Option<String>,
) -> Option<u64> {
    let id = history::new_id();
    let record = history::Record {
        id,
        item: item.clone(),
        options: options.clone(),
        status: status.to_string(),
        message: message.to_string(),
        path,
        finished_at: history::now_secs(),
    };
    history::append(app, record).ok().map(|_| id)
}

async fn execute(
    app: &AppHandle,
    id: u64,
    item: &QueueItem,
    tools: &Tools,
    options: &Options,
    slots: &Semaphore,
    files: Arc<Mutex<Vec<PathBuf>>>,
) -> Result<(Option<String>, bool), Failure> {
    let _slot = slots
        .acquire()
        .await
        .map_err(|e| Failure::plain(e.to_string()))?;
    emit(app, JobUpdate::new(id, &item.title, "downloading"));

    let final_path_file = final_path_file(id);
    let mut argv = args::build(options, &item.url, item.index, &tools.ffmpeg);
    argv.extend([
        "--print-to-file".to_string(),
        "after_move:%(filepath)s".to_string(),
        final_path_file.to_string_lossy().into_owned(),
    ]);
    let mut child = tools::command(&tools.ytdlp)
        .args(&argv)
        .env("PYTHONIOENCODING", "utf-8")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| Failure::plain(format!("Could not start yt-dlp: {e}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| Failure::plain("No output from yt-dlp".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| Failure::plain("No error output from yt-dlp".to_string()))?;
    let stderr_task = tokio::spawn(async move {
        let mut reader = BufReader::new(stderr);
        let mut buf = Vec::new();
        let mut text = String::new();
        while let Ok(Some(line)) = next_line_lossy(&mut reader, &mut buf).await {
            text.push_str(&line);
            text.push('\n');
        }
        text
    });

    let mut reader = BufReader::new(stdout);
    let mut buf = Vec::new();
    let mut stage: Option<&'static str> = None;
    let mut streams = 0u32;
    let mut last_path: Option<String> = None;
    let mut already = false;
    while let Some(line) = next_line_lossy(&mut reader, &mut buf)
        .await
        .map_err(|e| Failure::plain(e.to_string()))?
    {
        let parsed = progress::parse(&line);
        if let Some(path) = parsed.path {
            files.lock().unwrap().push(PathBuf::from(&path));
            last_path = Some(path);
        }
        already |= parsed.already_downloaded;
        if parsed.stream {
            streams += 1;
            stage = Some(if options.format == "mp3" || streams > 1 {
                "Downloading audio"
            } else {
                "Downloading video"
            });
        }
        if parsed.merging {
            stage = Some("Merging video and audio");
        } else if parsed.extracting {
            stage = Some("Converting to MP3");
        }
        let changed = parsed.stream || parsed.merging || parsed.extracting;
        if parsed.percent.is_some() || changed {
            let mut update = JobUpdate::new(id, &item.title, "downloading");
            update.stage = stage;
            if parsed.merging || parsed.extracting {
                update.progress = 100.0;
            } else if let Some(percent) = parsed.percent {
                update.progress = percent;
                update.total = parsed.total_bytes;
                update.downloaded = parsed
                    .total_bytes
                    .map(|total| (total as f64 * percent as f64 / 100.0) as u64);
                update.speed = parsed.speed;
                update.eta = parsed.eta;
            }
            emit(app, update);
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| Failure::plain(e.to_string()))?;
    let stderr_text = stderr_task.await.unwrap_or_default();
    let final_path = read_final_path(&final_path_file).or(last_path);
    let _ = std::fs::remove_file(&final_path_file);
    if status.success() {
        Ok((final_path, already))
    } else {
        let raw = progress::last_error(&stderr_text);
        Err(Failure {
            message: progress::friendly_error(&raw),
            detail: last_lines(&stderr_text, 12),
        })
    }
}

fn final_path_file(id: u64) -> PathBuf {
    let dir = std::env::temp_dir().join("yt-downloader");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("job-{id}.txt"))
}

fn read_final_path(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .last()
        .map(String::from)
}

async fn next_line_lossy<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &mut Vec<u8>,
) -> std::io::Result<Option<String>> {
    buf.clear();
    if reader.read_until(b'\n', buf).await? == 0 {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(buf);
    Ok(Some(
        text.trim_end_matches(|c| c == '\r' || c == '\n').to_string(),
    ))
}

fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_final_path_with_non_ascii_name() {
        let path = std::env::temp_dir().join("yt-downloader-tests-final.txt");
        let name = "D:\\25- كيف غيرت شكلي [kyMxFG-99hk].mp4";
        std::fs::write(&path, format!("{name}\n")).unwrap();
        assert_eq!(read_final_path(&path).as_deref(), Some(name));
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn decodes_non_utf8_output_without_failing() {
        let bytes: &[u8] =
            b"[download] Destination: D:\\out - D\xe9claration.mp4\r\n[download] 50.0% of 1.00MiB\n";
        let mut reader = BufReader::new(bytes);
        let mut buf = Vec::new();
        let first = next_line_lossy(&mut reader, &mut buf).await.unwrap().unwrap();
        assert!(first.contains("D\u{fffd}claration"));
        let second = next_line_lossy(&mut reader, &mut buf).await.unwrap().unwrap();
        assert_eq!(second, "[download] 50.0% of 1.00MiB");
        assert!(next_line_lossy(&mut reader, &mut buf).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn decodes_utf8_output_unchanged() {
        let line = "[download] Destination: D:\\المجلد\\فيديو.mp4\n";
        let mut reader = BufReader::new(line.as_bytes());
        let mut buf = Vec::new();
        let got = next_line_lossy(&mut reader, &mut buf).await.unwrap().unwrap();
        assert_eq!(got, "[download] Destination: D:\\المجلد\\فيديو.mp4");
    }
}

fn remove_partial_files(paths: &[PathBuf]) {
    for path in paths {
        for candidate in [path.clone(), with_suffix(path, ".part"), with_suffix(path, ".ytdl")] {
            let _ = std::fs::remove_file(candidate);
        }
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}
