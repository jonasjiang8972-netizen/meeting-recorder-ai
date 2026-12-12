import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

export interface DownloadProgress {
  pack: string;
  file: string;
  done: number;
  total: number;
  stage: "downloading" | "verifying" | "extracting" | "done" | "error";
  message: string | null;
}

/** Latest download progress per pack. */
export function useDownloads() {
  const [state, setState] = useState<Record<string, DownloadProgress>>({});
  useEffect(() => {
    const un = listen<DownloadProgress>("download", (e) => setState((s) => ({ ...s, [e.payload.pack]: e.payload })));
    return () => {
      un.then((f) => f());
    };
  }, []);
  return state;
}

export function pct(p?: DownloadProgress) {
  if (!p || !p.total) return 0;
  return Math.round((p.done / p.total) * 100);
}
