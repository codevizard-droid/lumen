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
  Winget: "bg-blue/10 text-blue border-blue/20",
  Flathub: "bg-green/10 text-green border-green/20",
  Softpedia: "bg-blue/10 text-blue border-blue/20",
  SourceForge: "bg-blue/10 text-blue border-blue/20",
  FossHub: "bg-green/10 text-green border-green/20",
  FileHippo: "bg-blue/10 text-blue border-blue/20",
  PyPI: "bg-yellow/10 text-yellow border-yellow/20",
  npm: "bg-red/10 text-red border-red/20",
  "crates.io": "bg-yellow/10 text-yellow border-yellow/20",
  Snapcraft: "bg-red/10 text-red border-red/20",
  "Microsoft Store": "bg-blue/10 text-blue border-blue/20",
};

export const sourceLabels: Record<string, Record<string, string>> = {
  Official: { en: "Official site", uk: "Офіційний сайт", ru: "Официальный сайт" },
  GitHub: { en: "GitHub", uk: "GitHub", ru: "GitHub" },
  "Archive.org": { en: "Archive.org", uk: "Archive.org", ru: "Archive.org" },
  Torrent: { en: "Torrent", uk: "Торрент", ru: "Торрент" },
  Web: { en: "Web file", uk: "Файл з мережі", ru: "Файл из сети" },
  Winget: { en: "Winget", uk: "Winget", ru: "Winget" },
  Flathub: { en: "Flathub", uk: "Flathub", ru: "Flathub" },
  Softpedia: { en: "Softpedia", uk: "Softpedia", ru: "Softpedia" },
  SourceForge: { en: "SourceForge", uk: "SourceForge", ru: "SourceForge" },
  FossHub: { en: "FossHub", uk: "FossHub", ru: "FossHub" },
  FileHippo: { en: "FileHippo", uk: "FileHippo", ru: "FileHippo" },
  PyPI: { en: "PyPI", uk: "PyPI", ru: "PyPI" },
  npm: { en: "npm", uk: "npm", ru: "npm" },
  "crates.io": { en: "crates.io", uk: "crates.io", ru: "crates.io" },
  Snapcraft: { en: "Snapcraft", uk: "Snapcraft", ru: "Snapcraft" },
  "Microsoft Store": { en: "Microsoft Store", uk: "Microsoft Store", ru: "Microsoft Store" },
  "Package Managers": { en: "Package managers", uk: "Менеджери пакетів", ru: "Менеджеры пакетов" },
  Scoop: { en: "Scoop", uk: "Scoop", ru: "Scoop" },
  Chocolatey: { en: "Chocolatey", uk: "Chocolatey", ru: "Chocolatey" },
};

export const trustLabels: Record<string, Record<string, string>> = {
  official: { en: "Official", uk: "Офіційне", ru: "Официальное" },
  verified: { en: "Verified", uk: "Перевірене", ru: "Проверенное" },
  community: { en: "Community", uk: "Спільнота", ru: "Сообщество" },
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

export const riskLabels: Record<string, Record<string, string>> = {
  safe: { en: "No known warnings", uk: "Немає відомих попереджень", ru: "Нет известных предупреждений" },
  caution: { en: "Use caution", uk: "Будьте обережні", ru: "Будьте осторожны" },
  danger: { en: "Potentially unsafe", uk: "Потенційно небезпечно", ru: "Потенциально небезопасно" },
};

export function sourceLabel(source: string, lang: string): string {
  return sourceLabels[source]?.[lang] ?? sourceLabels[source]?.en ?? source;
}

export function trustLabel(trust: string, lang: string): string {
  return trustLabels[trust]?.[lang] ?? trustLabels[trust]?.en ?? trust;
}

export function riskLabel(risk: string, lang: string): string {
  return riskLabels[risk]?.[lang] ?? riskLabels[risk]?.en ?? risk;
}
