#!/usr/bin/env python3
"""Build latest.json for the Tauri updater from .sig files under a bundle dir.

The bundler only emits <bundle>.sig files, not latest.json, so the release
pipeline synthesizes it here. Usage:
  gen_latest.py <bundle-root> <out.json> <version> [build.gradle.kts]
"""
import json
import re
import sys
from pathlib import Path

root, out_path, version = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
gradle = Path(sys.argv[4]) if len(sys.argv) > 4 else None
BASE = "https://github.com/rerektz/player/releases/latest/download"

platforms = {}
for sig in sorted(root.rglob("*.sig")):
    asset = sig.name[: -len(".sig")]
    parent = str(sig.parent)
    if asset.endswith(".exe"):
        key, url_name = "windows-x86_64", "RMusic-Setup.exe"
    elif "aarch64" in parent or "macos-arm64" in parent:
        key, url_name = "darwin-aarch64", asset
    elif "x86_64-apple-darwin" in parent or "macos-x64" in parent:
        key, url_name = "darwin-x86_64", asset
    else:
        continue
    signature = "".join(sig.read_text(encoding="utf-8-sig").split())
    platforms[key] = {"signature": signature, "url": f"{BASE}/{url_name}"}

if not platforms:
    sys.exit(f"no updater signatures found under {root}")

vc = 0
if gradle and gradle.exists():
    m = re.search(r"versionCode\s*=\s*(\d+)", gradle.read_text(encoding="utf-8-sig"))
    vc = int(m.group(1)) if m else 0

data = {
    "version": version,
    "notes": "",
    "pub_date": __import__("datetime").datetime.now(__import__("datetime").timezone.utc).isoformat(),
    "platforms": platforms,
    "android": {"versionCode": vc, "url": f"{BASE}/RMusic.apk"},
}
out_path.write_text(json.dumps(data, indent=2), encoding="utf-8")
print(f"wrote {out_path} platforms={sorted(platforms)} android.versionCode={vc}")
