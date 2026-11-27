# Lumen — Universal Search & Download

Lumen is a fast, cross-platform desktop app that searches for apps, documents, and
media across multiple sources and downloads the file directly inside the app. It
is **file-first**: search results are a few file tiles, not a list of websites.

Built with **Rust + Tauri 2** and a custom **React + Tailwind CSS** interface with
a dark pastel theme and smooth animations.

## Features

- **File-first results** — results are grouped into about six tiles by file name.
  Opening a tile shows every available source for that file.
- **Multiple downloads per tile** — GitHub release assets are listed
  individually (Windows, macOS, Linux), and vendor entries include 64-bit and
  32-bit installers. Drivers, symbols and checksums are filtered out.
- **Trust-ranked sources** — sources are ordered as `Official`, `Verified`, then
  `Community`, with a star rating for display. If no official source exists, the
  tile says so and lists the available alternatives.
- **No browser handoff** — Lumen never opens a search result in a browser. Web
  search is used only to discover direct file links; HTML pages are discarded.
- **Multi-source search** — GitHub (Official), Archive.org (Verified), a torrent
  index (Community), and direct file links from the open web (Community).
- **Relevance ranking** — fuzzy title matching and keyword coverage, no external
  AI required.
- **Built-in download manager** — HTTP/HTTPS downloads with live progress, speed,
  pause/resume, and cancel.
- **Smart resolution** — GitHub results resolve to the latest platform-appropriate
  release asset; Archive.org results resolve to the largest file in the item.
- **Risk labels** — highlights potentially unsafe executables and unofficial
  sources. Risk is separate from source trust.
- **Direct downloads** — files are saved to the OS Downloads folder
  (`Downloads/Lumen` on Windows and Linux) by default, without leaving the app.

## Tech stack

| Layer | Technology |
| --- | --- |
| Backend | Rust, Tauri 2, Tokio, Reqwest |
| Search | GitHub API, Archive.org API, apibay, DuckDuckGo HTML (direct files only) |
| Frontend | React 19, TypeScript, Tailwind CSS 4, Framer Motion, Lucide |
| Packaging | Tauri bundler (deb, AppImage, msi, etc.) |

## Development

### Prerequisites

- Rust (install via [rustup](https://rustup.rs)) — on Windows use the
  `stable-x86_64-pc-windows-msvc` toolchain
- Node.js 20+
- Linux: `webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator3` (Tauri prerequisites)
- Windows: **Microsoft C++ Build Tools** (“Desktop development with C++”) and
  **WebView2** (preinstalled on Windows 10/11)

### Run

```bash
npm install
npm run tauri dev
```

On Windows PowerShell, if `npm.ps1` is blocked by the execution policy, use
`npm.cmd run tauri dev` instead.

### Test

```bash
cd src-tauri
cargo test --lib              # offline unit tests
cargo test --lib -- --ignored # live search + download smoke tests (network)
```

### Build

```bash
npm run tauri build
```

Installers are produced in `src-tauri/target/release/bundle/`.
On Windows you can also run `Installers/windows/build-windows.ps1`, which
checks the toolchain, runs the tests and builds the NSIS + MSI installers.
If the system drive is tight on space, set `CARGO_TARGET_DIR` to another disk.

## Project structure

```
lumen/
├── src/                     # React frontend
│   ├── components/          # Logo, SearchBar, FileTile, SourceDialog, DownloadDrawer…
│   ├── lib/                 # types, formatting helpers, trust labels, clipboard
│   └── App.tsx              # main screen & state
├── src-tauri/
│   ├── src/
│   │   ├── search/          # SearchProvider trait + providers
│   │   │   ├── github.rs
│   │   │   ├── archive.rs
│   │   │   ├── torrent.rs
│   │   │   └── web.rs       # direct file links only; pages are dropped
│   │   ├── downloader.rs    # download engine + Tauri commands
│   │   ├── resolver.rs      # resolves source items to direct file URLs
│   │   ├── ranking.rs       # fuzzy relevance scoring
│   │   ├── security.rs      # risk heuristics
│   │   ├── models.rs        # SearchResult, FileGroup, TrustLevel
│   │   └── lib.rs           # Tauri setup & command registration
│   └── Cargo.toml
├── docs/                    # vision, roadmap, ADRs
├── Installers/
│   ├── linux/               # tar.gz + install.sh (user-level install)
│   └── windows/             # NSIS/MSI built by CI + signing scripts
├── .github/workflows/       # multi-platform build & release
└── package.json
```

## Roadmap

- [ ] In-app BitTorrent client for magnet links
- [ ] VirusTotal API integration for downloaded files
- [ ] Media previews (image thumbnails, video frames, archive contents)
- [ ] SourceForge provider (`Verified`) — next in queue
- [ ] Softpedia provider (`Verified`) — next in queue
- [ ] Winget and Flathub providers (`Official`)
- [ ] Download queue, bandwidth limits, and history persistence
- [ ] Custom app icon & signed installers

## Notes

- Search providers are pluggable: implement the `SearchProvider` trait and register
  it in `search/mod.rs`.
- GitHub's unauthenticated API is rate-limited to 60 requests/hour. Add a token
  later for heavier use.
- Torrent results expose a magnet link (copy button); an embedded torrent client is
  on the roadmap.
- The Web provider is a discovery source for direct files only. It never emits an
  HTML page and never opens a browser.
- The architecture decisions live in [`docs/adr/INDEX.md`](docs/adr/INDEX.md).
