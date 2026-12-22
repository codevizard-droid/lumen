#!/usr/bin/env python3
"""Generate THIRD_PARTY_NOTICES.md from Cargo metadata.

Usage (from the repository root):
    python3 scripts/generate-third-party-notices.py

Collects every third-party crate reachable from the shipped binaries
(`crates/lumen-app` and `crates/lumen-sign`) and records its version, licence
expression, repository URL and copyright lines found in the crate's licence /
notice files. Standard licence texts live in `licenses/`.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "THIRD_PARTY_NOTICES.md"
MANIFESTS = [
    ROOT / "crates" / "lumen-app" / "Cargo.toml",
    ROOT / "crates" / "lumen-sign" / "Cargo.toml",
]
NOTICE_FILE_RE = re.compile(r"^(licen[cs]e|copying|notice|copyright|authors)", re.I)
COPYRIGHT_START_RE = re.compile(r"^(?:portions\s+)?(?:copyright\b|\(c\)\s*\d|©)", re.I)
COPYRIGHT_REJECT_RE = re.compile(
    r"\b(?:notice|holder|owner|law|permission|liable|claim|licen[cs]e|warranty|"
    r"authors or|above|must|provided|software|terms|unless|without|distributed|"
    r"redistribution|shall|granted|subject|except|this|the|you)\b",
    re.I,
)


def cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    fallback = Path.home() / ".cargo" / "bin" / "cargo"
    if fallback.exists():
        return str(fallback)
    sys.exit("cargo not found in PATH or ~/.cargo/bin")


def metadata(manifest: Path) -> dict:
    raw = subprocess.check_output(
        [cargo(), "metadata", "--format-version", "1", "--manifest-path", str(manifest)],
        cwd=ROOT,
    )
    return json.loads(raw)


def reachable_packages(meta: dict) -> set[str]:
    """Package ids reachable from the workspace members in this resolution."""
    resolve = meta.get("resolve") or {}
    nodes = {node["id"]: node for node in resolve.get("nodes", [])}
    roots = [node_id for node_id in nodes if nodes[node_id].get("deps") is not None]
    # Start from local workspace members (source is None).
    members = {
        pkg["id"]
        for pkg in meta.get("packages", [])
        if pkg.get("source") is None
    }
    seen: set[str] = set()
    stack = [root for root in roots if root in members]
    while stack:
        node_id = stack.pop()
        if node_id in seen:
            continue
        seen.add(node_id)
        for dep in nodes.get(node_id, {}).get("deps", []):
            stack.append(dep["pkg"])
    return seen


def copyright_lines(pkg: dict) -> list[str]:
    manifest = pkg.get("manifest_path")
    if not manifest:
        return []
    directory = Path(manifest).parent
    lines: list[str] = []
    try:
        entries = sorted(directory.iterdir(), key=lambda p: p.name.lower())
    except OSError:
        return []
    for entry in entries:
        if not entry.is_file() or not NOTICE_FILE_RE.match(entry.name):
            continue
        if entry.suffix.lower() in {".rs", ".toml", ".lock", ".json"}:
            continue
        try:
            text = entry.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for raw_line in text.splitlines():
            line = raw_line.strip().lstrip("/*#;").strip()
            line = re.sub(r"^//\s*", "", line).strip()
            if not line or len(line) > 180:
                continue
            if COPYRIGHT_START_RE.match(line) and not COPYRIGHT_REJECT_RE.search(line):
                if line not in lines:
                    lines.append(line)
            if len(lines) >= 4:
                break
        if len(lines) >= 4:
            break
    return lines


def md_escape(text: str) -> str:
    return text.replace("|", "\\|").replace("\n", " ").strip()


def main() -> None:
    packages: dict[tuple[str, str], dict] = {}
    for manifest in MANIFESTS:
        meta = metadata(manifest)
        by_id = {pkg["id"]: pkg for pkg in meta.get("packages", [])}
        for pkg_id in reachable_packages(meta):
            pkg = by_id.get(pkg_id)
            if not pkg or pkg.get("source") is None:
                continue
            packages[(pkg["name"], pkg["version"])] = pkg

    rows = []
    missing_license = []
    for (name, version), pkg in sorted(packages.items(), key=lambda item: (item[0][0].lower(), item[0][1])):
        licence = pkg.get("license") or ""
        if not licence:
            missing_license.append(f"{name} {version}")
            licence = "(see crate)"
        repo = pkg.get("repository") or pkg.get("homepage") or ""
        if repo:
            repo = repo.rstrip("/")
        copyrights = copyright_lines(pkg)
        if not copyrights and pkg.get("authors"):
            authors = pkg["authors"]
            if isinstance(authors, list):
                authors = ", ".join(authors)
            copyrights = [f"Authors: {authors}"]
        rows.append(
            "| {name} | {version} | {licence} | {copyright} | {repo} |".format(
                name=md_escape(name),
                version=md_escape(version),
                licence=md_escape(licence),
                copyright=md_escape("; ".join(copyrights)) if copyrights else "—",
                repo=md_escape(repo) if repo else "—",
            )
        )

    lines = [
        "# Third-party notices",
        "",
        "Lumen itself is licensed under **GNU AGPL-3.0-or-later** (see",
        "[`LICENSE`](LICENSE)). Lumen builds bundle the third-party components",
        "listed below. Each component remains under its own licence; the full",
        "standard licence texts are in [`licenses/`](licenses/) and the embedded",
        "Noto Sans fonts' copyright notice is in",
        "[`crates/lumen-app/fonts/OFL.txt`](crates/lumen-app/fonts/OFL.txt).",
        "",
        "This file is generated by `scripts/generate-third-party-notices.py`",
        "from `cargo metadata` for `crates/lumen-app` and `crates/lumen-sign`.",
        "Exact versions are pinned in `crates/lumen-app/Cargo.lock`.",
        "",
        "Notes:",
        "",
        "- **Slint** is licensed `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`; Lumen uses the GPL-3.0-only option, compatible with AGPL-3.0-or-later distribution (GPLv3 section 13). See [`licenses/GPL-3.0-only.txt`](licenses/GPL-3.0-only.txt) and <https://slint.dev/pricing>.",
        "- `MIT OR Apache-2.0 OR LGPL-2.1-or-later` entries can be used under MIT or Apache-2.0; the LGPL text is included for completeness.",
        "- The Lumen name and logo are not covered by third-party licences or the AGPL code licence; see [`TRADEMARK.md`](TRADEMARK.md).",
        "",
        f"Components: **{len(rows)}** third-party crates.",
        "",
        "| Crate | Version | Licence | Copyright | Repository |",
        "| --- | --- | --- | --- | --- |",
        *rows,
        "",
    ]
    if missing_license:
        lines += [
            "## Crates without an SPDX licence field",
            "",
            *[f"- {item}" for item in missing_license],
            "",
        ]
    OUT.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {OUT} ({len(rows)} crates, {OUT.stat().st_size} bytes)")
    if missing_license:
        print("Warning: missing licence fields:", ", ".join(missing_license))


if __name__ == "__main__":
    main()
