import { clsx, type ClassValue } from "clsx";

export function cn(...inputs: ClassValue[]) {
  return clsx(inputs);
}

export function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = Math.floor(Math.log(bytes) / Math.log(1024));
  i = Math.min(i, units.length - 1);
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

export function formatSpeed(bps: number): string {
  if (!bps || bps <= 0) return "";
  return `${formatBytes(bps)}/s`;
}

export async function copyToClipboard(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.focus();
      ta.select();
      const ok = document.execCommand("copy");
      document.body.removeChild(ta);
      return ok;
    } catch {
      return false;
    }
  }
}

export const sourceStyles: Record<string, string> = {
  Official: "bg-green/10 text-green border-green/20",
  GitHub: "bg-blue/10 text-blue border-blue/20",
  "Archive.org": "bg-green/10 text-green border-green/20",
  Torrent: "bg-yellow/10 text-yellow border-yellow/20",
  Web: "bg-purple/10 text-purple border-purple/20",
};

export const sourceLabels: Record<string, string> = {
  Official: "Official site",
  GitHub: "GitHub",
  "Archive.org": "Archive.org",
  Torrent: "Torrent",
  Web: "Web file",
};

export const trustLabels: Record<string, string> = {
  official: "Official",
  verified: "Verified",
  community: "Community",
};

export const trustStyles: Record<string, string> = {
  official: "bg-green/10 text-green border-green/20",
  verified: "bg-blue/10 text-blue border-blue/20",
  community: "bg-yellow/10 text-yellow border-yellow/20",
};

export function ratingStars(rating: number): string {
  const full = Math.max(0, Math.min(5, Math.round(rating)));
  return "★".repeat(full) + "☆".repeat(5 - full);
}

export const riskStyles: Record<string, string> = {
  safe: "bg-green/10 text-green border-green/20",
  caution: "bg-yellow/10 text-yellow border-yellow/20",
  danger: "bg-red/10 text-red border-red/20",
};

export const riskLabels: Record<string, string> = {
  safe: "No known warnings",
  caution: "Use caution",
  danger: "Potentially unsafe",
};
