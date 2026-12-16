#!/usr/bin/env python3
"""Generate the static Tauri updater manifest for a GitHub release."""

import base64
import json
import os
import re
import sys
import urllib.parse
from datetime import datetime, timezone
from pathlib import Path


def main() -> int:
    version = os.environ.get("VERSION", "").strip().lstrip("v")
    tag = os.environ.get("RELEASE_TAG", "").strip()
    repo = os.environ.get("REPOSITORY", "").strip()
    artifacts_dir = Path(os.environ.get("ARTIFACTS_DIR", "artifacts"))

    if not version or not tag or not repo:
        print("VERSION, RELEASE_TAG and REPOSITORY are required", file=sys.stderr)
        return 1

    files = {
        path.name: path
        for path in sorted(artifacts_dir.rglob("*"))
        if path.is_file()
    }
    base_url = f"https://github.com/{repo}/releases/download/{tag}/"

    def require(name: str) -> Path:
        path = files.get(name)
        if path is None:
            raise SystemExit(f"Missing release artifact: {name}")
        return path

    def platform_entry(filename: str) -> dict[str, str]:
        artifact = require(filename)
        sig_file = require(f"{filename}.sig")
        signature = sig_file.read_text(encoding="utf-8").strip()
        if not signature:
            raise SystemExit(f"Empty updater signature: {sig_file.name}")
        try:
            decoded = base64.b64decode(signature, validate=True).decode("utf-8")
        except Exception as exc:
            raise SystemExit(f"Invalid updater signature {sig_file.name}: {exc}") from exc
        if "untrusted comment:" not in decoded or "trusted comment:" not in decoded:
            raise SystemExit(f"Unexpected updater signature format: {sig_file.name}")
        match = re.search(r"(?:^|\t)version:([^\t\n]+)", decoded)
        signed_version = match.group(1) if match else ""
        if signed_version.lstrip("v") != version:
            raise SystemExit(
                f"{sig_file.name} is signed for version {signed_version!r}, expected {version!r}"
            )
        return {
            "url": base_url + urllib.parse.quote(artifact.name),
            "signature": signature,
        }

    nsis = f"Lumen_{version}_x64-setup.exe"
    msi = f"Lumen_{version}_x64_en-US.msi"
    appimage = f"Lumen_{version}_amd64.AppImage"
    standalone = "lumen-linux-x86_64"

    nsiss_entry = platform_entry(nsis)
    platforms = {
        # Standalone Linux binary installed from the tar.gz archive.
        "linux-x86_64": platform_entry(standalone),
        # AppImage bundle (patched bundle type marker on Linux).
        "linux-x86_64-appimage": platform_entry(appimage),
        # Tauri does not patch a per-bundle marker into Windows binaries, so
        # the fallback target and the explicit NSIS target both point at the
        # NSIS installer.
        "windows-x86_64": nsiss_entry,
        "windows-x86_64-nsis": nsiss_entry,
        "windows-x86_64-msi": platform_entry(msi),
    }

    notes = os.environ.get("UPDATE_NOTES") or (
        f"Lumen {version} — оновлення застосунку. "
        f"Повний опис змін: https://github.com/{repo}/releases/tag/{tag}"
    )
    manifest = {
        "version": version,
        "notes": notes,
        "pub_date": datetime.now(timezone.utc)
        .replace(microsecond=0)
        .isoformat()
        .replace("+00:00", "Z"),
        "platforms": platforms,
    }

    out = artifacts_dir / "latest.json"
    out.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"Wrote {out} with platforms: {', '.join(platforms)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
