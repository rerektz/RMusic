#!/usr/bin/env python3
"""Merge per-platform tauri updater latest.json fragments into one release file
and add the Android block our frontend reads (src/lib/updater.ts)."""
import json
import re
import sys
from pathlib import Path

frag_dir = Path(sys.argv[1])
out_path = Path(sys.argv[2])
gradle = Path(sys.argv[3]) if len(sys.argv) > 3 else None

merged = None
for frag in sorted(frag_dir.rglob("latest.json")):
    data = json.loads(frag.read_text(encoding="utf-8-sig"))
    if merged is None:
        merged = {
            "version": data["version"],
            "notes": data.get("notes", ""),
            "pub_date": data.get("pub_date", ""),
            "platforms": {},
        }
    merged["platforms"].update(data.get("platforms", {}))

if merged is None:
    sys.exit(f"no latest.json fragments found under {frag_dir}")

vc = 0
if gradle and gradle.exists():
    m = re.search(r"versionCode\s*=\s*(\d+)", gradle.read_text(encoding="utf-8-sig"))
    vc = int(m.group(1)) if m else 0

merged["android"] = {
    "versionCode": vc,
    "url": "https://github.com/rerektz/player/releases/latest/download/RMusic.apk",
}
out_path.write_text(json.dumps(merged, indent=2), encoding="utf-8")
print(f"wrote {out_path} platforms={sorted(merged['platforms'])} android.versionCode={vc}")
