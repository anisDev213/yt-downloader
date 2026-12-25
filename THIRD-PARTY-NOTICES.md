# Third-party notices

The Windows installer bundles the following tools next to the app. License texts are in the `licenses/` folder.

| Tool | Version at the time of writing | License | Source |
| --- | --- | --- | --- |
| yt-dlp | 2026.12.12 | Unlicense | https://github.com/yt-dlp/yt-dlp |
| FFmpeg | N-129398 (win64 GPL build from yt-dlp/FFmpeg-Builds) | GPL v3.0 | https://github.com/yt-dlp/FFmpeg-Builds and https://ffmpeg.org |
| Deno | 2.9.10 | MIT | https://github.com/denoland/deno |

- yt-dlp: `licenses/yt-dlp-UNLICENSE.txt`
- FFmpeg: `licenses/GPL-3.0.txt`. FFmpeg is used under GPL v3; the corresponding source is available from the FFmpeg project and from https://github.com/yt-dlp/FFmpeg-Builds (the build used here).
- Deno: `licenses/deno-MIT.txt`

The app also uses Tauri, tauri-plugin-dialog, tokio, serde, serde_json, regex and other Rust crates under MIT / Apache-2.0 licenses. Their exact versions and repositories are listed in `src-tauri/Cargo.lock`; frontend build tooling is listed in `package-lock.json`.

The versions above are the ones currently fetched by `scripts/fetch-tools.ps1`; update this file when you refresh the bundled tools.
