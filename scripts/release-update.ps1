# Release RMusic with updater artifacts (run from repo root, sequentially).
# Prereqs: src-tauri/updater.key present, TAURI_SIGNING_PRIVATE_KEY_PATH set to it.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot/..
# TAURI_SIGNING_PRIVATE_KEY accepts a path for `tauri build` (the _PATH variant only works for `signer sign`).
$env:TAURI_SIGNING_PRIVATE_KEY = (Resolve-Path src-tauri/updater.key).Path

npm run build
npx tauri build

$latest = Get-ChildItem target/release/bundle -Recurse -Filter latest.json | Select-Object -First 1
if (-not $latest) { throw 'latest.json not generated - check bundle.createUpdaterArtifacts' }
$installer = Get-ChildItem target/release/bundle/nsis -Filter *.exe | Select-Object -First 1

npx tauri android build --apk --target aarch64
$apk = 'src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk'

$conf = Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json
$vc = (Select-String -Path src-tauri/gen/android/app/build.gradle.kts -Pattern 'versionCode\s*=\s*(\d+)').Matches[0].Groups[1].Value

New-Item -ItemType Directory -Force release-out | Out-Null
Copy-Item $installer.FullName release-out/RMusic-Setup.exe -Force
Copy-Item $apk release-out/RMusic.apk -Force

# Tauri generates latest.json (plugins.updater format); add the Android field
# our frontend reads (src/lib/updater.ts). Unknown fields are ignored by the plugin.
$json = Get-Content $latest.FullName -Raw | ConvertFrom-Json
$json | Add-Member -NotePropertyName android -NotePropertyValue ([pscustomobject]@{
  versionCode = [int]$vc
  url = 'https://github.com/rerektz/player/releases/latest/download/RMusic.apk'
}) -Force
$json | ConvertTo-Json -Depth 6 | Set-Content release-out/latest.json -Encoding utf8

Write-Host "Upload to GitHub Release v$($conf.version): release-out/RMusic-Setup.exe, release-out/RMusic.apk, release-out/latest.json"
Write-Host "gh release create v$($conf.version) release-out/* --title RMusic $($conf.version)"
