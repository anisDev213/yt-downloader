# YouTube Downloader Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Windows desktop app (Tauri 2 + Rust) that downloads single YouTube videos and whole playlists as MP4 or MP3 using `yt-dlp` and `ffmpeg`.

**Architecture:** Rust backend in `src-tauri/src/` spawns `yt-dlp` as a child process per item, with a semaphore limiting concurrency to 2. Progress is parsed from `yt-dlp --newline` output and emitted to a plain HTML/CSS/JS frontend in `src/` as `job-update` events.

**Tech Stack:** Rust 1.101, Tauri 2, tauri-plugin-dialog, tokio, serde/serde_json, regex. Frontend: vanilla HTML/CSS/JS with `withGlobalTauri`.

**Spec:** `docs/superpowers/specs/2026-12-25-youtube-downloader-design.md`

## Global Constraints

- Download engine is `yt-dlp` (external) and `ffmpeg` (external), never reimplemented extraction.
- MP4 video uses `--merge-output-format mp4`; MP3 uses `-x --audio-format mp3`.
- Concurrency limit: 2 simultaneous downloads.
- Playlist files are numbered by playlist order as `NNN - Title [id].ext`.
- Re-running a playlist skips downloaded items via `archive.txt` in the destination folder.
- Windows first; spawned processes must not open a console window.

## Review Focus

1. Link with `&list=` on a watch URL: user expects the playlist to load, not a single video. Pinned by `info` tests.
2. Playlist containing private or deleted entries: user expects the rest to still download. Pinned by Task 3 test.
3. Destination folder missing or not writable: user expects a clear error before queuing. Pinned by Task 6 test.
4. Filename containing characters Windows forbids: yt-dlp sanitizes it; app must not build paths itself. Pinned by Task 4 test.
5. Cancel during merge: no partial `.part` or `.ytdl` files left behind. Pinned by Task 6 test.

## File Structure

- `package.json`, `.gitignore`: project root (done).
- `src-tauri/Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`: Tauri config (done).
- `src-tauri/src/main.rs`, `lib.rs`: entry and command registration (done).
- `src-tauri/src/tools.rs`: locate `yt-dlp` and `ffmpeg` (done, untested).
- `src-tauri/src/info.rs`: `fetch_info` via `yt-dlp --dump-single-json` (done, untested).
- `src-tauri/src/args.rs`: build `yt-dlp` arguments, with tests (done, untested).
- `src-tauri/src/progress.rs`: parse output lines, with tests (done, untested).
- `src-tauri/src/download.rs`: queue, concurrency, cancel, partial cleanup (done, untested).
- `src-tauri/src/commands.rs`, `settings.rs`: Tauri commands and saved settings (done, untested).
- `src/index.html`, `src/main.js`, `src/style.css`: frontend (**not written**).
- `src-tauri/icons/`: app icons required by `tauri.conf.json` (**not created**).

## Tasks

### Task 1: Verify backend compiles and passes unit tests

**Files:** all of `src-tauri/src/`

**Interfaces:**
- Consumes: nothing.
- Produces: a compiling crate with `args::build`, `progress::parse`, `progress::last_error`.

- [ ] **Step 1: Run `cargo test` in `src-tauri/`.** Expected: all `args` and `progress` tests PASS. Fix any compile errors in `download.rs`, `tools.rs`, `commands.rs`.
- [ ] **Step 2: Run `cargo build`.** Expected: success.

### Task 2: Add app icons

**Files:** Create `src-tauri/icons/icon.ico`, `src-tauri/icons/icon.png`.

- [ ] **Step 1:** Generate a 1024x1024 PNG source and run `npx tauri icon <source.png>` to create the icon set.
- [ ] **Step 2:** Confirm `cargo build` still succeeds.

### Task 3: Frontend

**Files:** Create `src/index.html`, `src/main.js`, `src/style.css`.

**Interfaces:**
- Consumes: commands `check_tools`, `fetch_info(url)`, `start_downloads(options, items)`, `cancel_job(id)`, `cancel_all()`, `load_settings()`, `save_settings(settings)`; event `job-update` with `{id, title, status, progress, message}`.
- Produces: the UI described in the spec, including a playlist item list with checkboxes (all selected by default), a missing-tool banner, and per-job progress bars.

- [ ] **Step 1:** Write the page with URL input, Fetch button, MP4/MP3 and quality selectors, folder picker (dialog plugin), item list, queue list, cancel buttons.
- [ ] **Step 2:** Wire the commands and `job-update` listener. Save settings on change.
- [ ] **Step 3:** Run `npm run dev` and check a single video and a short playlist by hand.

### Task 4: Verification

- [ ] **Step 1:** `cargo test` passes.
- [ ] **Step 2:** Manual checklist: single video MP4, playlist of 3 items, MP3 mode, cancel mid-download, re-run playlist (skips), missing `yt-dlp` shows banner.

## Notes

- `yt-dlp` and `ffmpeg` are not installed on this machine yet. Installing them is needed before Task 4.
- Commits are skipped: the folder is not a git repo. Say so if you want one initialized.
