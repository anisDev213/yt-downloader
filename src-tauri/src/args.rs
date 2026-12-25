use std::path::Path;

use crate::download::Options;

pub fn build(opts: &Options, url: &str, index: Option<u32>, ffmpeg: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--newline".into(),
        "--no-playlist".into(),
        "--encoding".into(),
        "utf-8".into(),
        "--retries".into(),
        "10".into(),
        "--fragment-retries".into(),
        "10".into(),
        "--socket-timeout".into(),
        "30".into(),
        "--ffmpeg-location".into(),
        ffmpeg.to_string_lossy().into_owned(),
    ];

    if opts.format == "mp3" {
        args.extend(["-x", "--audio-format", "mp3", "--audio-quality"].map(String::from));
        args.push(format!("{}K", opts.quality));
    } else {
        args.extend([
            "-f".to_string(),
            video_format(&opts.quality),
            "--merge-output-format".into(),
            "mp4".into(),
        ]);
    }

    let name = match index {
        Some(n) => format!("{n:03} - %(title)s [%(id)s].%(ext)s"),
        None => "%(title)s [%(id)s].%(ext)s".to_string(),
    };
    let output = Path::new(&opts.dest).join(name);
    args.extend(["-o".to_string(), output.to_string_lossy().into_owned()]);

    if index.is_some() && opts.skip_downloaded {
        let archive = Path::new(&opts.dest).join("archive.txt");
        args.extend(["--download-archive".to_string(), archive.to_string_lossy().into_owned()]);
    }

    args.push(url.to_string());
    args
}

fn video_format(quality: &str) -> String {
    if quality == "best" {
        return "bv*+ba/b".to_string();
    }
    let (height, fps) = match quality.split_once('-') {
        Some((height, fps)) => (height, Some(fps)),
        None => (quality, None),
    };
    let exact = match fps {
        Some(fps) => format!("bv*[height<={height}][fps<={fps}]+ba/b[height<={height}][fps<={fps}]/"),
        None => String::new(),
    };
    format!("{exact}bv*[height<={height}]+ba/b[height<={height}]")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(format: &str, quality: &str, skip: bool) -> Options {
        Options {
            format: format.into(),
            quality: quality.into(),
            dest: r"C:\Videos".into(),
            skip_downloaded: skip,
        }
    }

    #[test]
    fn best_video_merges_to_mp4() {
        let args = build(&options("mp4", "best", true), "https://youtu.be/x", None, Path::new("ffmpeg"));
        assert!(args.contains(&"bv*+ba/b".to_string()));
        assert!(args.contains(&"--merge-output-format".to_string()));
        assert!(!args.contains(&"--download-archive".to_string()));
        assert_eq!(args.last().unwrap(), "https://youtu.be/x");
    }

    #[test]
    fn audio_uses_mp3_extraction_with_bitrate() {
        let args = build(&options("mp3", "192", true), "https://youtu.be/x", None, Path::new("ffmpeg"));
        assert!(args.contains(&"-x".to_string()));
        assert!(args.contains(&"192K".to_string()));
    }

    #[test]
    fn playlist_items_are_numbered_and_archived() {
        let args = build(&options("mp4", "720", true), "https://youtu.be/x", Some(3), Path::new("ffmpeg"));
        assert!(args.iter().any(|a| a.contains("003 - ")));
        assert!(args.contains(&"--download-archive".to_string()));
        assert!(args.contains(&"bv*[height<=720]+ba/b[height<=720]".to_string()));
    }

    #[test]
    fn forces_utf8_output_for_non_ascii_titles() {
        let args = build(&options("mp4", "best", true), "https://youtu.be/x", None, Path::new("ffmpeg"));
        assert!(args.windows(2).any(|w| w[0] == "--encoding" && w[1] == "utf-8"));
    }

    #[test]
    fn frame_rate_quality_requests_that_frame_rate_first() {
        let args = build(&options("mp4", "1080-60", true), "https://youtu.be/x", None, Path::new("ffmpeg"));
        assert!(args.contains(
            &"bv*[height<=1080][fps<=60]+ba/b[height<=1080][fps<=60]/bv*[height<=1080]+ba/b[height<=1080]".to_string()
        ));
    }
}
