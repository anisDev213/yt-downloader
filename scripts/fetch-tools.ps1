# Downloads the external tools bundled with the app into src-tauri\tools.
# They are git-ignored because of their size; run this before `npm run build`.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$root = Split-Path -Parent $PSScriptRoot
$tools = Join-Path $root "src-tauri\tools"
New-Item -ItemType Directory -Force -Path $tools | Out-Null
$tmp = Join-Path $env:TEMP "yt-downloader-tools"
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

function Get-File($name, $url) {
  $target = Join-Path $tools $name
  if (Test-Path $target) {
    Write-Host "already present: $name"
    return
  }
  Write-Host "downloading $name ..."
  Invoke-WebRequest -Uri $url -OutFile $target
}

Get-File "yt-dlp.exe" "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"

if (-not (Test-Path (Join-Path $tools "deno.exe"))) {
  Write-Host "downloading deno.exe ..."
  $zip = Join-Path $tmp "deno.zip"
  Invoke-WebRequest "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip" -OutFile $zip
  Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp "deno") -Force
  Copy-Item (Join-Path $tmp "deno\deno.exe") (Join-Path $tools "deno.exe")
} else {
  Write-Host "already present: deno.exe"
}

if (-not (Test-Path (Join-Path $tools "ffmpeg.exe"))) {
  Write-Host "downloading ffmpeg.exe (large) ..."
  $zip = Join-Path $tmp "ffmpeg.zip"
  Invoke-WebRequest "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip" -OutFile $zip
  $dest = Join-Path $tmp "ffmpeg"
  Expand-Archive -Path $zip -DestinationPath $dest -Force
  $exe = Get-ChildItem $dest -Recurse -Filter ffmpeg.exe | Where-Object { $_.Directory.Name -eq "bin" } | Select-Object -First 1
  Copy-Item $exe.FullName (Join-Path $tools "ffmpeg.exe")
} else {
  Write-Host "already present: ffmpeg.exe"
}

Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Tools ready in $tools"
