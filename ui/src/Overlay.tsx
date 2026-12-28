// Floating caption window (F-16): the last sentences and translations from
// events the recorder already emits. Runs in its own always-on-top window.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Segment } from "./api";
import { v } from "./api3";
import { useTx } from "./strings";

const KEEP = 3;
const load = (k: string, d: number) => Number(localStorage.getItem(k)) || d;

export default function Overlay() {
  const tx = useTx();
  const [lines, setLines] = useState<Segment[]>([]);
  const [tl, setTl] = useState<Record<number, string>>({});
  const [size, setSize] = useState(() => load("overlay_font", 20));
  const [bg, setBg] = useState(() => load("overlay_bg", 70));

  useEffect(() => {
    const un = [
      listen<{ type: string; segment?: Segment }>("rec", (e) => {
        const s = e.payload.segment;
        if (e.payload.type === "segment" && s) setLines((l) => [...l, s].slice(-KEEP));
      }),
      listen<{ segment_id: number; text: string; error: string | null }>("caption", (e) => {
        if (!e.payload.error) setTl((m) => Object.fromEntries([...Object.entries(m), [e.payload.segment_id, e.payload.text]].slice(-KEEP * 2)));
      }),
    ];
    return () => {
      un.forEach((u) => u.then((f) => f()));
    };
  }, []);

  const put = (k: string, n: number, set: (n: number) => void) => {
    set(n);
    localStorage.setItem(k, String(n));
  };
  return (
    <div className="overlay" data-tauri-drag-region style={{ background: `rgba(16, 18, 22, ${bg / 100})` }}>
      <div className="overlay-bar">
        <label title={tx("overlayFont")}>
          A
          <input aria-label={tx("overlayFont")} type="range" min={14} max={40} value={size} onChange={(e) => put("overlay_font", Number(e.target.value), setSize)} />
        </label>
        <label title={tx("overlayOpacity")}>
          ◐
          <input aria-label={tx("overlayOpacity")} type="range" min={10} max={100} value={bg} onChange={(e) => put("overlay_bg", Number(e.target.value), setBg)} />
        </label>
        <button aria-label={tx("overlayClose")} onClick={() => v.overlayClose()}>
          ×
        </button>
      </div>
      <div className="overlay-lines" data-tauri-drag-region style={{ fontSize: size }} aria-live="polite">
        {lines.length === 0 && <div data-tauri-drag-region className="overlay-wait">{tx("overlayWait")}</div>}
        {lines.map((s) => (
          <div key={s.id} data-tauri-drag-region>
            {s.text_final}
            {tl[s.id] && (
              <div data-tauri-drag-region className="overlay-tl">
                {tl[s.id]}
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
