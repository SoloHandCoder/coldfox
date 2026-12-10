import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, type DownloadItem } from "./api";

/** Downloads this window may list: normal ones, plus its own private ones. */
export const downloads: { items: DownloadItem[] } = $state({ items: [] });

const me = getCurrentWindow().label;

export async function startDownloads() {
  downloads.items = await api.downloadsList();
  await listen<DownloadItem>("downloads:changed", (e) => {
    const d = e.payload;
    if (d.window && d.window !== me) return;
    const i = downloads.items.findIndex((x) => x.id === d.id);
    if (i >= 0) downloads.items[i] = d;
    else downloads.items = [d, ...downloads.items];
  });
  await listen("downloads:cleared", () => {
    downloads.items = downloads.items.filter((d) => d.state === "in_progress");
  });
}

export function inProgress() {
  return downloads.items.filter((d) => d.state === "in_progress");
}

/** Overall progress 0..1 of running downloads with a known size, or null. */
export function overallProgress(): number | null {
  const running = inProgress().filter((d) => d.total);
  if (!running.length) return null;
  const total = running.reduce((a, d) => a + (d.total ?? 0), 0);
  return running.reduce((a, d) => a + d.received, 0) / total;
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) {
    v /= 1024;
    u++;
  }
  return `${v < 10 ? v.toFixed(1) : Math.round(v)} ${units[u]}`;
}
