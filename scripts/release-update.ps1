# Release RMusic with updater artifacts (run from repo root, sequentially).
# Prereqs: src-tauri/updater.key present, TAURI_SIGNING_PRIVATE_KEY_PATH set to it.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot/..
# TAURI_SIGNING_PRIVATE_KEY accepts a path for `tauri build` (the _PATH variant only works for `signer sign`).
$env:TAURI_SIGNING_PRIVATE_KEY = (Resolve-Path src-tauri/updater.key).Path

npm run build
npx tauri build

$installer = Get-ChildItem target/release/bundle/nsis -Filter *-setup.exe | Select-Object -First 1

npx tauri android build --apk --target aarch64
$apk = 'src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk'

$conf = Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json

New-Item -ItemType Directory -Force release-out | Out-Null
Copy-Item $installer.FullName release-out/RMusic-Setup.exe -Force
Copy-Item $apk release-out/RMusic.apk -Force

# The bundler emits only .sig files; synthesize latest.json from them.
python scripts/gen_latest.py target/release/bundle release-out/latest.json $conf.version src-tauri/gen/android/app/build.gradle.kts

Write-Host "Upload to GitHub Release v$($conf.version): release-out/RMusic-Setup.exe, release-out/RMusic.apk, release-out/latest.json"
Write-Host "gh release create v$($conf.version) release-out/* --title RMusic $($conf.version)"
