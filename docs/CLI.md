# Lumen CLI (design)

Status: planned, not implemented yet.

The CLI reuses `lumen-core` directly (the same search engine, resolver,
download engine, SQLite store and update checks), so it behaves like the
desktop app and needs no WebView or GUI. A sketch:

```
lumen-cli search <query> [--category apps|games|documents|media|archives]
                          [--provider <name>] [--json] [--limit N]
lumen-cli sources <query> [--json]          # grouped tiles + source URLs
lumen-cli resolve <url> [--source <name>]   # page -> direct file (JSON)
lumen-cli download <url> [--source <name>] [--dir PATH] [--name NAME]
                          [--connections N] [--json]
lumen-cli grab <page-url> [--include REGEX] [--json]   # page extractor
lumen-cli update [--check]                  # Lumen self-update (Minisign)
lumen-cli recipes [--refresh]               # list / refresh signed catalog
lumen-cli tools                             # yt-dlp/gallery-dl status
```

## Behaviour

- `search` prints a short table (title, category, best source, size); with
  `--json` it emits the same `FileGroup`/`SearchResult` structures the GUI
  consumes.
- `download` uses the existing `DownloadManager` without persistence or with
  the user's data directory (`--data-dir`), prints progress to stderr and a
  final JSON/plain line with the saved path. Ctrl+C maps to the same CANCEL
  control flag as the GUI.
- `grab` calls `lumen_core::page::extract_files` and prints the discovered
  files, optionally filtered by extension/regex.
- Commands return exit code 0 on success, 1 on an operation error, 2 on misuse,
  matching the desktop dialogs' error strings.
- Optional tools (`yt-dlp`, `gallery-dl`) are honoured exactly as in the GUI
  (`LUMEN_YTDLP`, `LUMEN_GALLERY_DL`, settings path, managed tools folder).

## Packaging

A separate small crate `crates/lumen-cli` with binary `lumen-cli`, shipped in
the Linux tar.gz and (optionally) the Windows installer. No new runtime
dependencies beyond `lumen-core` and `clap` (or a hand-rolled parser if keeping
the binary tiny matters).
