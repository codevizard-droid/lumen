# Lumen — Universal Search & Download

Lumen is a fast, cross-platform desktop app that searches for apps, documents, media, and torrents across multiple sources at once — and downloads files directly inside the app.

Built with **Rust + Tauri 2** and a custom **React + Tailwind CSS** interface with a dark pastel theme and smooth animations.

## Features

- **Multi-source search** — GitHub (open-source software), Archive.org (documents, audio, video, software), Torrent index, and web results.
- **Relevance ranking** — fuzzy title matching and keyword coverage, no external AI required.
- **Built-in download manager** — HTTP/HTTPS downloads with live progress, speed, pause/resume, and cancel.
- **Smart resolution** — GitHub results resolve to the latest platform-appropriate release asset; Archive.org results resolve to the largest file in the item.
- **Risk labels** — highlights potentially unsafe executables and unofficial sources.
- **Direct downloads** - files are saved to the OS Downloads folder (`Downloads/Lumen` on Windows and Linux) by default, without leaving the app.

## Tech stack

| Layer | Technology |
| --- | --- |
| Backend | Rust, Tauri 2, Tokio, Reqwest |
| Search | GitHub API, Archive.org API, apibay, DuckDuckGo HTML |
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
│   ├── components/          # Logo, SearchBar, ResultCard, DownloadDrawer…
│   ├── lib/                 # types, formatting helpers, clipboard
│   └── App.tsx              # main screen & state
├── src-tauri/
│   ├── src/
│   │   ├── search/          # SearchProvider trait + providers
│   │   │   ├── github.rs
│   │   │   ├── archive.rs
│   │   │   ├── torrent.rs
│   │   │   └── web.rs
│   │   ├── downloader.rs    # download engine + Tauri commands
│   │   ├── resolver.rs      # resolves result pages to direct file URLs
│   │   ├── ranking.rs       # fuzzy relevance scoring
│   │   ├── security.rs      # risk heuristics
│   │   └── lib.rs           # Tauri setup & command registration
│   └── Cargo.toml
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
- [ ] More providers (Chocolatey, Flathub, Snapcraft, Internet Archive collections)
- [ ] Download queue, bandwidth limits, and history persistence
- [ ] Custom app icon & signed installers

## Notes

- Search providers are pluggable: implement the `SearchProvider` trait and register it in `search/mod.rs`.
- GitHub's unauthenticated API is rate-limited to 60 requests/hour. Add a token later for heavier use.
- Torrent results currently expose a magnet link (copy button); an embedded torrent client is on the roadmap.
