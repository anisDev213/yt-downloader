<p align="center">
  <img src="src/assets/logo.png" alt="YT Downloader logo" width="96" />
</p>

<h1 align="center">YT Downloader</h1>

<p align="center">
  A simple Windows desktop app for downloading YouTube videos and playlists as MP4 or MP3.<br />
  Built with Rust, Tauri and <a href="https://github.com/yt-dlp/yt-dlp">yt-dlp</a>.
</p>

## Screenshots

| Ready | Video preview |
| --- | --- |
| <img src="docs/screenshots/01-ready.png" alt="Ready to paste a link" width="440" /> | <img src="docs/screenshots/02-video.png" alt="Video preview with quality options" width="440" /> |

<img src="docs/screenshots/03-downloads.png" alt="Finished download with Open and Show in folder" width="700" />

## Features

- **Videos and playlists:** paste a link and it loads automatically, with thumbnail, title, channel and duration.
- **Real quality choices:** options come from the video's actual formats, including frame rate (for example "1080p, 60 fps") and an estimated size when known.
- **Playlist tools:** pick which videos to download, see the estimated total size, collapse the list, and skip files already downloaded on later runs.
- **Live progress and filters:** stage, percent, size, speed and time left; filters for All, Active, Done and Failed.
- **History across restarts:** finished downloads are kept with Open and Show in folder. Retry failed ones, or remove any record from the list, including records of files that were moved or deleted. The app never deletes your files.
- **Two themes:** dark charcoal with crimson accents (default), plus a light theme, via the switch in the header.

## Install

Download the latest installer from the [Releases](../../releases) page. Windows 10/11, 64-bit.

`yt-dlp`, `ffmpeg` and `Deno` are bundled, so nothing else needs installing. The installer is unsigned: if Windows shows "Windows protected your PC", click **More info**, then **Run anyway**.

## How to use

1. Paste a YouTube video or playlist link. It loads automatically (or click **Fetch**).
2. Pick **Video (MP4)** or **Audio only (MP3)**, choose a quality, and select a folder.
3. For playlists, untick anything you don't want. Optionally turn off "Skip files already downloaded".
4. Click **Download**. When it finishes, use **Open** or **Show in folder**. If it failed, read the reason and click **Retry**.

Settings and history are stored in `%APPDATA%\com.anis.ytdownloader`. Downloaded files go to the folder you pick.

## Build from source

Requires Rust (with the MSVC toolchain) and Node.js 20+.

```powershell
npm install
powershell -ExecutionPolicy Bypass -File scripts\fetch-tools.ps1
npm run dev          # run the app
npm run build        # create installers in src-tauri\target\release\bundle\
cd src-tauri; cargo test
```

`fetch-tools.ps1` downloads `yt-dlp.exe`, `ffmpeg.exe` and `deno.exe` into `src-tauri\tools\` (git-ignored because of their size). The build bundles them into the installer.

Project layout: `src/` is the plain HTML/CSS/JS frontend (`src/theme.css` holds all colours), and `src-tauri/src/` is the Rust backend. See `docs/superpowers/` for the design notes.

## Credits

The bundled tools have their own licenses; see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) and `licenses/`.

- [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense)
- [FFmpeg](https://ffmpeg.org/) (GPL v3, build from [yt-dlp/FFmpeg-Builds](https://github.com/yt-dlp/FFmpeg-Builds))
- [Deno](https://github.com/denoland/deno) (MIT)

## Disclaimer

Download only content you own or have permission to save, and follow YouTube's Terms of Service and the copyright laws that apply to you.
