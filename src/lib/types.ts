export type TrustLevel = "official" | "verified" | "community";

export type GroupKind = "product" | "similar" | "extensions" | "fork";

export interface SourceOption {
  id: string;
  title: string;
  url: string;
  source: string;
  trust: TrustLevel;
  rating: number;
  size: number | null;
  seeders: number | null;
  risk: string;
  description: string | null;
  thumbnail: string | null;
  score: number;
  av_status?: string;
  av_threat_name?: string | null;
}

export interface ProviderStatus {
  name: string;
  status: "ok" | "timeout" | "error";
  result_count: number;
  error: string | null;
}

export interface FileGroup {
  id: string;
  title: string;
  category: string;
  score: number;
  exact: boolean;
  kind: GroupKind;
  parent: string | null;
  has_official: boolean;
  sources: SourceOption[];
  provider_status?: ProviderStatus[];
}

export interface ResolvedArtifact {
  url: string;
  filename: string;
  content_type: string | null;
  size: number | null;
  risk: string;
}

export interface DownloadTask {
  id: string;
  title: string;
  url: string;
  total_bytes: number;
  downloaded_bytes: number;
  status: "queued" | "downloading" | "paused" | "completed" | "failed" | "cancelled";
  speed: number;
  path: string;
  error: string | null;
  progress: number;
  artifact: ResolvedArtifact | null;
  retry_count: number;
  driver_hardware_id: string | null;
  created_at: string | null;
  completed_at: string | null;
}

export interface DeviceItem {
  name: string;
  class: string;
  hardware_ids: string[];
  manufacturer: string;
  is_problem: boolean;
  status: string;
  driver_version: string;
}

export interface DriverDetail {
  id: string;
  title: string;
  products: string;
  classification: string;
  last_updated: string;
  version: string;
  size_str: string;
  size_bytes: number | null;
  download_urls: string[];
  hardware_id: string;
  score: number;
  source: string;
  trust: TrustLevel;
  risk: string;
  install_command: string;
}

export type Platform = "windows" | "linux" | "macos" | "other";
export type DistroFamily = "arch" | "debian" | "fedora" | "other";

export interface PlatformInfo {
  platform: Platform;
  platform_label: string;
  family: DistroFamily;
  driver_source: string;
  install_command: string;
  available: boolean;
}

export interface InstallPlan {
  hardware_id: string;
  title: string;
  version: string;
  source: string;
  url: string;
  file_name: string;
  family: DistroFamily;
  command: string;
  downloaded: boolean;
}

export interface InstallOutcome {
  status: "installed" | "failed" | "manual" | string;
  message: string;
}

export interface InstallStatusEvent {
  hardware_id: string;
  stage: string;
  message: string | null;
}

export interface InstallLogEvent {
  hardware_id: string;
  line: string;
}

export interface SoftwareUpdate {
  name: string;
  id: string;
  current_version: string;
  available_version: string;
  source: string;
  update_command: string | null;
}

export interface UpdateCheckResult {
  updates: SoftwareUpdate[];
  installed_count: number;
  sources_checked: string[];
  warnings: string[];
}

export interface LumenUpdateInfo {
  currentVersion: string;
  version: string;
  notes: string | null;
}

export type LumenUpdateEvent =
  | { event: "Started"; data: { contentLength: number | null } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

export interface InstalledApp {
  name: string;
  id: string;
  version: string;
  source: string;
  publisher: string | null;
  install_location: string | null;
}

export interface InventoryResult {
  apps: InstalledApp[];
  sources_checked: string[];
  warnings: string[];
}

export interface SearchResult {
  id: string;
  title: string;
  url: string;
  source: string;
  category: string;
  size: number | null;
  seeders: number | null;
  risk: string;
  description: string | null;
  thumbnail: string | null;
  score: number;
  trust: TrustLevel;
  fork: boolean;
  rating: number;
}

export type AvResult = "clean" | "threat" | "unavailable" | "error";
export type AvEngine = "defender" | "clamav" | "clamav-slow";

export interface AvCacheEntry {
  sha256: string;
  result: AvResult;
  threat_name: string | null;
  engine: AvEngine;
  scanned_at: number;
  file_size: number;
}

export interface TorrentFile {
  index: number;
  path: string;
  length: number;
  priority: number;
  progress: number;
}

export interface TorrentFileDetail extends TorrentFile {
  progress: number;
}

export interface PeerDetail {
  ip: string;
  client: string;
  progress: number;
  download_speed: number;
  upload_speed: number;
  flags: string;
}

export interface TorrentDetails {
  task_id: string;
  name: string;
  info_hash: string;
  total_size: number;
  downloaded: number;
  uploaded: number;
  progress: number;
  status: string;
  download_speed: number;
  upload_speed: number;
  peers_connected: number;
  peers_total: number;
  files: TorrentFileDetail[];
  peers: PeerDetail[];
  trackers: string[];
  av_status: string;
  av_threat_name: string | null;
}

export interface TorrentTask {
  id: string;
  info_hash: string;
  magnet_url: string;
  name: string;
  total_size: number;
  downloaded_bytes: number;
  uploaded_bytes: number;
  status: "queued" | "downloading" | "seeding" | "paused" | "completed" | "failed" | "cancelled";
  error: string | null;
  save_dir: string;
  files_json: string;
  trackers_json: string;
  selected_files_json: string;
  peers_connected: number;
  peers_total: number;
  download_speed: number;
  upload_speed: number;
  progress: number;
  created_at: string;
  started_at: string | null;
  completed_at: string | null;
  av_status: string;
  av_threat_name: string | null;
  av_scanned_at: number | null;
}

export interface SearchHistoryEntry {
  id: number;
  query: string;
  category: string | null;
  result_count: number;
  created_at: string;
}