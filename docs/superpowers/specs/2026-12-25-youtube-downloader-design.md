# YouTube Downloader Desktop App: Design

## Intent

A desktop app where a user pastes a YouTube video or playlist link, picks a format and quality, and downloads the files to a folder on their computer. The user wants a simple, reliable personal tool built in Rust.

## Goals

- Download a single video from a URL.
- Download a full playlist, with per-item progress and the option to skip items already downloaded.
- Choose output: MP4 (video) or MP3 (audio only), and a quality level.
- Choose the destination folder.
- Show progress, status, and clear errors.
- Run on Windows first. Keep the code portable to macOS and Linux.

## Non-goals

- Downloading live streams, private or members-only videos, or age-restricted videos that need a login.
- Built-in video conversion beyond what `yt-dlp` and `ffmpeg` provide.
- Accounts, cloud sync, or a built-in browser.
- Auto-updating `yt-dlp` in the first version (manual update is acceptable).

## Anti-goals

- The app must not fail silently. If a download breaks, the user sees why.
- The app must not reimplement YouTube's extraction logic. That logic changes often and belongs to `yt-dlp`.

## Constraints

- Language: Rust for the backend.
- Download engine: `yt-dlp` run as an external process, with `ffmpeg` for merging and audio extraction.
- The user is responsible for complying with YouTube's terms of service and copyright law. The app should say so in its About or first-run text.

## Approaches

1. **`yt-dlp` wrapper, Tauri UI (chosen).** Rust backend spawns `yt-dlp` and parses its progress output. Frontend is HTML/CSS/JS inside a native window. Small app, reliable downloads, and a polished UI.
2. **`yt-dlp` wrapper, egui UI.** Same backend, but the entire UI is Rust. No web code, but a plainer look and more work for layout details like playlist lists.
3. **Pure Rust extraction (rejected).** Uses a crate such as `rusty_ytdl` with no external tools. Rejected because it breaks whenever YouTube changes, and the user would maintain that fight.

Chosen: approach 1. The user picked the `yt-dlp` route. For the UI, the user did not choose, so I chose Tauri as the default. Approach 2 is a fair alternative if the user prefers an all-Rust codebase.

## Design

### Architecture

- **Frontend (Tauri webview):** a single window with:
  - A URL input and a "Fetch info" button.
  - A format selector (MP4 / MP3) and a quality selector (best, 1080p, 720p, 480p, or audio bitrate).
  - A destination folder picker.
  - A download queue list with a progress bar and status per item (queued, downloading, done, failed).
  - A cancel button per item and a "cancel all" button.
- **Backend (Rust, Tauri commands):**
  - `fetch_info(url)`: runs `yt-dlp --dump-single-json --flat-playlist` to detect whether the link is a video or playlist and returns titles and durations.
  - `start_download(items, options)`: spawns one `yt-dlp` process per item, with a configurable concurrency limit (default 2).
  - Progress is parsed from `yt-dlp --newline` output and sent to the frontend as events.
  - `cancel(id)`: kills the matching child process and removes partial files.
- **Tool management:** on startup, the app checks that `yt-dlp` and `ffmpeg` exist. It looks next to the app binary first, then on the system PATH. If either is missing, the UI shows a clear message with a link to install it.

### Download details

- Video: `-f "bv*[height<=H]+ba/b"` with `--merge-output-format mp4`.
- Audio: `-x --audio-format mp3 --audio-quality <bitrate>`.
- Playlists: `--yes-playlist`, output names as `%(playlist_index)s - %(title)s.%(ext)s`.
- "Skip already downloaded" uses `--download-archive archive.txt` in the destination folder.
- Filenames are sanitized by `yt-dlp`. The app does not build paths by itself.

### Error handling

- `yt-dlp` non-zero exit: the item is marked failed, and the last error line from `yt-dlp` is shown.
- Missing tools: blocking message at startup, with the install steps.
- Invalid URL: caught by `fetch_info` before anything is queued.

### Testing

- Unit tests for URL classification and the command-line argument builder.
- Unit tests for the progress-line parser, using saved `yt-dlp` output samples.
- A manual test checklist for: a single video, a short playlist, MP3 mode, cancel mid-download, and a missing-tool case.

## Left to the builder (my calls)

- Project layout: Tauri 2 with a Rust crate in `src-tauri/` and a plain HTML/CSS/JS frontend (no framework), to keep it simple.
- Bundling: the app looks for `yt-dlp.exe` and `ffmpeg.exe` in its own folder first. Bundling them is a packaging step for later.
- Progress parsing: regex on `yt-dlp --newline` output lines starting with `[download]`.
- Default concurrency: 2 simultaneous downloads.
- Settings (last folder, last format) saved as a small JSON file in the app's config directory.
