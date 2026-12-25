use std::sync::OnceLock;

use regex::Regex;

#[derive(Default)]
pub struct Parsed {
    pub percent: Option<f32>,
    pub total_bytes: Option<u64>,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub path: Option<String>,
    pub stream: bool,
    pub merging: bool,
    pub extracting: bool,
    pub already_downloaded: bool,
}

pub fn parse(line: &str) -> Parsed {
    let mut parsed = Parsed::default();
    if let Some(caps) = progress_re().captures(line) {
        parsed.percent = caps[1].parse().ok();
        parsed.total_bytes = parse_size(&caps[2]);
        parsed.speed = caps
            .get(3)
            .map(|m| m.as_str().to_string())
            .filter(|s| s.starts_with(|c: char| c.is_ascii_digit()));
        parsed.eta = caps
            .get(4)
            .map(|m| m.as_str().to_string())
            .filter(|s| s.contains(':'));
    }
    if let Some(rest) = line.strip_prefix("[download] Destination: ") {
        parsed.stream = true;
        parsed.path = Some(rest.trim().to_string());
    } else if let Some(caps) = merger_re().captures(line) {
        parsed.merging = true;
        parsed.path = Some(caps[1].trim().to_string());
    } else if let Some(rest) = line.strip_prefix("[ExtractAudio] Destination: ") {
        parsed.extracting = true;
        parsed.path = Some(rest.trim().to_string());
    }
    if let Some(caps) = already_re().captures(line) {
        parsed.already_downloaded = true;
        parsed.path = Some(caps[1].trim().to_string());
    }
    parsed
}

pub fn parse_size(text: &str) -> Option<u64> {
    let split = text.find(|c: char| c.is_ascii_alphabetic())?;
    let number: f64 = text[..split].trim().parse().ok()?;
    let factor = match text[split..].trim() {
        "B" => 1.0,
        "KiB" => 1024.0,
        "MiB" => 1024.0_f64.powi(2),
        "GiB" => 1024.0_f64.powi(3),
        "TiB" => 1024.0_f64.powi(4),
        _ => return None,
    };
    Some((number * factor) as u64)
}

pub fn last_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines
        .iter()
        .rev()
        .find(|l| l.contains("ERROR"))
        .or(lines.last())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "yt-dlp failed.".to_string())
}

pub fn friendly_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let message = if lower.contains("private video") {
        "This video is private."
    } else if lower.contains("members only") || lower.contains("join this channel") {
        "This video is for channel members only."
    } else if lower.contains("confirm your age") || lower.contains("age-restricted") {
        "This video is age-restricted and needs a signed-in account."
    } else if lower.contains("video unavailable") || lower.contains("this video is not available") {
        "This video is unavailable."
    } else if lower.contains("unsupported url") || lower.contains("not a valid url") {
        "This link isn't supported."
    } else if lower.contains("requested format is not available") || lower.contains("no video formats") {
        "No matching quality is available for this video. Try another quality."
    } else if lower.contains("http error 429") {
        "YouTube is limiting requests. Wait a few minutes and try again."
    } else if lower.contains("no space left") {
        "The disk is full."
    } else if lower.contains("permission denied") || lower.contains("access is denied") {
        "The app cannot write to this folder. Choose another folder."
    } else if lower.contains("http error 403") {
        "YouTube refused this file. Retry usually fixes it."
    } else if lower.contains("network")
        || lower.contains("timed out")
        || lower.contains("getaddrinfo")
        || lower.contains("connection reset")
        || lower.contains("connection refused")
    {
        "A network problem stopped the download. Check your connection and try again."
    } else {
        return raw.to_string();
    };
    message.to_string()
}

fn progress_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\[download\]\s+(\d+(?:\.\d+)?)%\s+of\s+~?\s*(\d+(?:\.\d+)?\s*[KMGT]?i?B)(?:\s+at\s+(\S+/s))?(?:\s+ETA\s+(\S+))?",
        )
        .unwrap()
    })
}

fn merger_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"\[Merger\] Merging formats into "(.+)"$"#).unwrap())
}

fn already_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\[download\] (.+) has already been downloaded").unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_percent_size_speed_and_eta() {
        let p = parse("[download]  45.3% of   10.00MiB at  1.20MiB/s ETA 00:05");
        assert_eq!(p.percent, Some(45.3));
        assert_eq!(p.total_bytes, Some(10 * 1024 * 1024));
        assert_eq!(p.speed.as_deref(), Some("1.20MiB/s"));
        assert_eq!(p.eta.as_deref(), Some("00:05"));
    }

    #[test]
    fn unknown_speed_and_eta_are_dropped() {
        let p = parse("[download]  10.0% of ~  5.00MiB at Unknown B/s ETA Unknown");
        assert_eq!(p.percent, Some(10.0));
        assert!(p.speed.is_none());
        assert!(p.eta.is_none());
    }

    #[test]
    fn parses_size_units() {
        assert_eq!(parse_size("246.27KiB"), Some(252180));
        assert_eq!(parse_size("512B"), Some(512));
        assert_eq!(parse_size("bogus"), None);
    }

    #[test]
    fn detects_stream_destination() {
        let p = parse(r"[download] Destination: C:\Videos\clip.f137.mp4");
        assert!(p.stream);
        assert_eq!(p.path.as_deref(), Some(r"C:\Videos\clip.f137.mp4"));
    }

    #[test]
    fn detects_merge_output() {
        let p = parse(r#"[Merger] Merging formats into "C:\Videos\clip.mp4""#);
        assert!(p.merging);
        assert_eq!(p.path.as_deref(), Some(r"C:\Videos\clip.mp4"));
    }

    #[test]
    fn detects_audio_extraction() {
        let p = parse(r"[ExtractAudio] Destination: C:\Videos\clip.mp3");
        assert!(p.extracting);
        assert_eq!(p.path.as_deref(), Some(r"C:\Videos\clip.mp3"));
    }

    #[test]
    fn detects_existing_file() {
        let p = parse(r"[download] C:\Videos\clip.mp4 has already been downloaded");
        assert!(p.already_downloaded);
        assert_eq!(p.path.as_deref(), Some(r"C:\Videos\clip.mp4"));
    }

    #[test]
    fn ignores_other_lines() {
        let p = parse("[youtube] abc: Downloading webpage");
        assert!(p.percent.is_none() && p.path.is_none() && !p.already_downloaded);
    }

    #[test]
    fn last_error_prefers_error_lines() {
        let stderr = "WARNING: something\nERROR: Video unavailable\nextra\n";
        assert_eq!(last_error(stderr), "ERROR: Video unavailable");
    }

    #[test]
    fn friendly_error_explains_known_failures() {
        assert_eq!(
            friendly_error("ERROR: Private video. Sign in"),
            "This video is private."
        );
        assert_eq!(
            friendly_error("ERROR: HTTP Error 429: Too Many Requests"),
            "YouTube is limiting requests. Wait a few minutes and try again."
        );
    }

    #[test]
    fn stream_errors_are_not_reported_as_network_problems() {
        let raw = "ERROR: unable to download video data: HTTP Error 403: Forbidden";
        assert_eq!(
            friendly_error(raw),
            "YouTube refused this file. Retry usually fixes it."
        );
        assert_eq!(
            friendly_error("ERROR: unable to download video data: <urlopen error timed out>"),
            "A network problem stopped the download. Check your connection and try again."
        );
    }

    #[test]
    fn friendly_error_keeps_unknown_messages() {
        assert_eq!(friendly_error("ERROR: something odd"), "ERROR: something odd");
    }
}
