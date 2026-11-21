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
