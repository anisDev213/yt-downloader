use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Serialize)]
pub struct ToolStatus {
    pub ytdlp: Option<String>,
    pub ffmpeg: Option<String>,
}

#[derive(Clone)]
pub struct Tools {
    pub ytdlp: PathBuf,
    pub ffmpeg: PathBuf,
}

fn find(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let beside_app = std::env::current_exe().ok()?.parent()?.join(&file);
    if beside_app.is_file() {
        return Some(beside_app);
    }
    search_dirs()
        .into_iter()
        .map(|dir| dir.join(&file))
        .find(|path| path.is_file())
        .or_else(|| winget_package(&file))
}

fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    dirs.extend(registry_path());
    dirs.extend(winget_links());
    dirs
}

fn winget_links() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local).join("Microsoft").join("WinGet").join("Links"))
}

fn winget_package(file: &str) -> Option<PathBuf> {
    let packages = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("Microsoft")
        .join("WinGet")
        .join("Packages");
    find_in(&packages, file, 4)
}

fn find_in(dir: &Path, file: &str, depth: u32) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.file_name().is_some_and(|name| name == file) {
            return Some(path);
        }
        if path.is_dir() {
            subdirs.push(path);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs
        .into_iter()
        .find_map(|sub| find_in(&sub, file, depth - 1))
}

#[cfg(windows)]
fn registry_path() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    [
        r"HKCU\Environment",
        r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
    ]
    .into_iter()
    .filter_map(|key| {
        let output = std::process::Command::new("reg")
            .args(["query", key, "/v", "Path"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        parse_reg_value(&text).map(|value| value.split(';').map(|p| PathBuf::from(expand_env(p))).collect::<Vec<_>>())
    })
    .flatten()
    .collect()
}

#[cfg(not(windows))]
fn registry_path() -> Vec<PathBuf> {
    Vec::new()
}

fn parse_reg_value(text: &str) -> Option<String> {
    let line = text.lines().find(|l| l.trim_start().starts_with("Path"))?;
    let after_type = line.split("REG_").nth(1)?;
    let (_, value) = after_type.split_once(' ')?;
    Some(value.trim().to_string())
}

fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => out.push_str(&format!("%{name}%")),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn detect() -> ToolStatus {
    ToolStatus {
        ytdlp: find("yt-dlp").map(|p| p.to_string_lossy().into_owned()),
        ffmpeg: find("ffmpeg").map(|p| p.to_string_lossy().into_owned()),
    }
}

pub fn require() -> Result<Tools, String> {
    let ytdlp = find("yt-dlp").ok_or_else(|| {
        "yt-dlp was not found. Put it in the app's folder or add it to PATH.".to_string()
    })?;
    let ffmpeg = find("ffmpeg").ok_or_else(|| {
        "ffmpeg was not found. Put it in the app's folder or add it to PATH.".to_string()
    })?;
    Ok(Tools { ytdlp, ffmpeg })
}

pub fn command(program: &Path) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    if let Some(dir) = program.parent() {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![dir.to_path_buf()];
        dirs.extend(std::env::split_paths(&path));
        if let Ok(joined) = std::env::join_paths(dirs) {
            cmd.env("PATH", joined);
        }
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_path_from_reg_output() {
        let text = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    C:\\bin;%LOCALAPPDATA%\\x\r\n";
        assert_eq!(
            parse_reg_value(text).as_deref(),
            Some("C:\\bin;%LOCALAPPDATA%\\x")
        );
    }

    #[test]
    #[ignore = "depends on yt-dlp and ffmpeg being installed on this machine"]
    fn detects_installed_tools() {
        let status = detect();
        assert!(status.ytdlp.is_some(), "yt-dlp not detected");
        assert!(status.ffmpeg.is_some(), "ffmpeg not detected");
    }

    #[test]
    fn expands_environment_variables() {
        std::env::set_var("YTDL_TEST_DIR", "C:\\tools");
        assert_eq!(expand_env("%YTDL_TEST_DIR%\\yt"), "C:\\tools\\yt");
        assert_eq!(expand_env("%YTDL_MISSING_VAR%\\yt"), "%YTDL_MISSING_VAR%\\yt");
    }
}
