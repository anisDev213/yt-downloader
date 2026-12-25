use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::{progress, tools};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub kind: &'static str,
    pub title: String,
    pub channel: Option<String>,
    pub thumbnail: Option<String>,
    pub duration: Option<f64>,
    pub items: Vec<ItemInfo>,
    pub qualities: Vec<Quality>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub value: String,
    pub label: String,
    pub estimated_bytes: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInfo {
    pub title: String,
    pub url: String,
    pub index: Option<u32>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
}

pub async fn fetch(ytdlp: &Path, url: &str) -> Result<MediaInfo, String> {
    let output = tools::command(ytdlp)
        .args([
            "--dump-single-json",
            "--flat-playlist",
            "--yes-playlist",
            "--no-warnings",
            url,
        ])
        .output()
        .await
        .map_err(|e| format!("Could not start yt-dlp: {e}"))?;

    if !output.status.success() {
        let raw = progress::last_error(&String::from_utf8_lossy(&output.stderr));
        return Err(progress::friendly_error(&raw));
    }

    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Unexpected yt-dlp output: {e}"))?;

    if json.get("_type").and_then(Value::as_str) == Some("playlist") {
        let items = json
            .get("entries")
            .and_then(Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .enumerate()
                    .filter_map(|(i, entry)| {
                        let id = entry.get("id")?.as_str()?;
                        Some(ItemInfo {
                            title: text(entry, "title", id),
                            url: format!("https://www.youtube.com/watch?v={id}"),
                            index: Some(i as u32 + 1),
                            duration: duration(entry),
                            thumbnail: thumbnail(entry),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(MediaInfo {
            kind: "playlist",
            title: text(&json, "title", "Playlist"),
            channel: channel(&json),
            thumbnail: thumbnail(&json),
            duration: None,
            items,
            qualities: presets(),
        })
    } else {
        let title = text(&json, "title", url);
        let item = ItemInfo {
            title: title.clone(),
            url: url.to_string(),
            index: None,
            duration: duration(&json),
            thumbnail: thumbnail(&json),
        };
        Ok(MediaInfo {
            kind: "video",
            title,
            channel: channel(&json),
            thumbnail: item.thumbnail.clone(),
            duration: item.duration,
            items: vec![item],
            qualities: video_qualities(&json),
        })
    }
}

pub async fn item_qualities(ytdlp: &Path, url: &str) -> Result<Vec<Quality>, String> {
    let output = tools::command(ytdlp)
        .args(["--dump-single-json", "--no-playlist", "--no-warnings", url])
        .output()
        .await
        .map_err(|e| format!("Could not start yt-dlp: {e}"))?;

    if !output.status.success() {
        let raw = progress::last_error(&String::from_utf8_lossy(&output.stderr));
        return Err(progress::friendly_error(&raw));
    }

    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Unexpected yt-dlp output: {e}"))?;
    Ok(video_qualities(&json))
}

fn presets() -> Vec<Quality> {
    [
        ("best", "Best available"),
        ("1080", "Up to 1080p"),
        ("720", "Up to 720p"),
        ("480", "Up to 480p"),
    ]
    .into_iter()
    .map(|(value, label)| Quality {
        value: value.to_string(),
        label: label.to_string(),
        estimated_bytes: None,
    })
    .collect()
}

fn video_qualities(json: &Value) -> Vec<Quality> {
    let formats: &[Value] = json
        .get("formats")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let audio = formats
        .iter()
        .filter(|f| has_audio(f) && !has_video(f))
        .max_by(|a, b| tbr(a).total_cmp(&tbr(b)));

    let mut best: BTreeMap<(u64, u64), &Value> = BTreeMap::new();
    for format in formats.iter().filter(|f| has_video(f)) {
        let Some(height) = format.get("height").and_then(Value::as_u64) else {
            continue;
        };
        let fps = format.get("fps").and_then(Value::as_f64).map_or(0, |f| f.round() as u64);
        let key = (height, fps);
        if best.get(&key).is_none_or(|current| tbr(format) > tbr(current)) {
            best.insert(key, format);
        }
    }

    let heights_with_fps: HashSet<u64> = best
        .keys()
        .filter(|(_, fps)| *fps > 0)
        .map(|(height, _)| *height)
        .collect();

    let mut qualities = vec![Quality {
        value: "best".to_string(),
        label: "Best available".to_string(),
        estimated_bytes: None,
    }];
    for ((height, fps), format) in best.iter().rev() {
        if *fps == 0 && heights_with_fps.contains(height) {
            continue;
        }
        let (value, label) = if *fps == 0 {
            (height.to_string(), format!("{height}p"))
        } else {
            (format!("{height}-{fps}"), format!("{height}p, {fps} fps"))
        };
        qualities.push(Quality {
            value,
            label,
            estimated_bytes: estimate(format, audio),
        });
    }
    qualities
}

fn estimate(format: &Value, audio: Option<&Value>) -> Option<u64> {
    let video = bytes(format)?;
    if has_audio(format) {
        return Some(video);
    }
    Some(video + bytes(audio?)?)
}

fn codec(format: &Value, key: &str) -> bool {
    format
        .get(key)
        .and_then(Value::as_str)
        .is_some_and(|codec| codec != "none")
}

fn has_video(format: &Value) -> bool {
    codec(format, "vcodec")
}

fn has_audio(format: &Value) -> bool {
    codec(format, "acodec")
}

fn tbr(format: &Value) -> f64 {
    format.get("tbr").and_then(Value::as_f64).unwrap_or(0.0)
}

fn bytes(format: &Value) -> Option<u64> {
    format
        .get("filesize")
        .and_then(Value::as_u64)
        .or_else(|| format.get("filesize_approx").and_then(Value::as_u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn offers_only_frame_rates_the_source_has() {
        let json = json!({"formats": [
            {"format_id": "137", "vcodec": "avc1", "acodec": "none", "height": 1080, "fps": 30, "tbr": 2500, "filesize": 100},
            {"format_id": "299", "vcodec": "avc1", "acodec": "none", "height": 1080, "fps": 60, "tbr": 4000, "filesize": 160},
            {"format_id": "136", "vcodec": "avc1", "acodec": "none", "height": 720, "fps": null, "tbr": 1500, "filesize_approx": 50},
            {"format_id": "140", "vcodec": "none", "acodec": "mp4a", "tbr": 128, "filesize": 20},
            {"format_id": "18", "vcodec": "avc1", "acodec": "mp4a", "height": 360, "tbr": 500}
        ]});
        let qualities = video_qualities(&json);
        let labels: Vec<&str> = qualities.iter().map(|q| q.label.as_str()).collect();
        assert_eq!(labels, ["Best available", "1080p, 60 fps", "1080p, 30 fps", "720p", "360p"]);
        assert!(!labels.iter().any(|l| l.contains("2160") || l.contains("50 fps")));
    }

    #[test]
    fn estimates_size_from_video_plus_best_audio() {
        let json = json!({"formats": [
            {"format_id": "299", "vcodec": "avc1", "acodec": "none", "height": 1080, "fps": 60, "tbr": 4000, "filesize": 160},
            {"format_id": "140", "vcodec": "none", "acodec": "mp4a", "tbr": 128, "filesize": 20},
            {"format_id": "18", "vcodec": "avc1", "acodec": "mp4a", "height": 360, "tbr": 500}
        ]});
        let qualities = video_qualities(&json);
        assert_eq!(qualities[1].estimated_bytes, Some(180));
        assert_eq!(qualities[2].estimated_bytes, None);
    }

    #[test]
    fn falls_back_to_best_when_no_formats_are_listed() {
        let qualities = video_qualities(&json!({}));
        assert_eq!(qualities.len(), 1);
        assert_eq!(qualities[0].value, "best");
    }
}

fn text_opt(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn text(value: &Value, key: &str, fallback: &str) -> String {
    text_opt(value, key).unwrap_or_else(|| fallback.to_string())
}

fn channel(value: &Value) -> Option<String> {
    text_opt(value, "channel").or_else(|| text_opt(value, "uploader"))
}

fn thumbnail(value: &Value) -> Option<String> {
    text_opt(value, "thumbnail").or_else(|| {
        value
            .get("thumbnails")?
            .as_array()?
            .last()?
            .get("url")?
            .as_str()
            .map(String::from)
    })
}

fn duration(value: &Value) -> Option<f64> {
    value.get("duration")?.as_f64()
}
