-- M3: Antivirus cache and Torrent tasks
-- Created: 2025-01-15

-- Antivirus scan cache (SHA256 -> result)
CREATE TABLE IF NOT EXISTS av_cache (
    sha256 TEXT PRIMARY KEY NOT NULL,
    result TEXT NOT NULL,              -- 'clean' | 'threat' | 'unavailable' | 'error'
    threat_name TEXT,                  -- name of detection if any
    engine TEXT NOT NULL,              -- 'defender' | 'clamav' | 'clamav-slow'
    scanned_at INTEGER NOT NULL,       -- unix timestamp
    file_size INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_av_cache_scanned_at ON av_cache(scanned_at);

-- Torrent tasks (separate from HTTP downloads)
CREATE TABLE IF NOT EXISTS torrent_tasks (
    id TEXT PRIMARY KEY NOT NULL,      -- UUID
    info_hash TEXT NOT NULL UNIQUE,    -- 40-char hex (v1) or 64-char hex (v2)
    magnet_url TEXT NOT NULL,
    name TEXT NOT NULL,                -- torrent name
    total_size INTEGER NOT NULL,       -- total bytes of selected files
    downloaded_bytes INTEGER NOT NULL DEFAULT 0,
    uploaded_bytes INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'queued', -- 'queued' | 'downloading' | 'seeding' | 'paused' | 'completed' | 'failed' | 'cancelled'
    error TEXT,
    save_dir TEXT NOT NULL,
    files_json TEXT NOT NULL,          -- JSON array of {index, path, length, priority, progress}
    trackers_json TEXT NOT NULL,       -- JSON array of tracker URLs
    selected_files_json TEXT NOT NULL, -- JSON array of selected file indices
    peers_connected INTEGER NOT NULL DEFAULT 0,
    peers_total INTEGER NOT NULL DEFAULT 0,
    download_speed INTEGER NOT NULL DEFAULT 0,
    upload_speed INTEGER NOT NULL DEFAULT 0,
    progress REAL NOT NULL DEFAULT 0.0,
    created_at INTEGER NOT NULL,
    started_at INTEGER,
    completed_at INTEGER,
    av_status TEXT DEFAULT 'pending',  -- 'pending' | 'scanning' | 'clean' | 'threat' | 'unavailable' | 'error'
    av_threat_name TEXT,
    av_scanned_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_torrent_tasks_status ON torrent_tasks(status);
CREATE INDEX IF NOT EXISTS idx_torrent_tasks_created_at ON torrent_tasks(created_at);