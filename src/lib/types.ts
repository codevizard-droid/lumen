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
}
