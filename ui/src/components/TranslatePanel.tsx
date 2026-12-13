// Translation and live-caption tabs of a meeting (PRD 5.8).
import { useCallback, useEffect, useState } from "react";
import { ask, save } from "@tauri-apps/plugin-dialog";
import { fmtTs, lineNo, Segment } from "../api";
import { Caption, errText, Progress, TlSummary, x } from "../api2";
import { useTx } from "../strings";

type View = "original" | "tlOnly" | "bilingual";

export function TranslatePanel({ id, segments, onJump }: { id: string; segments: Segment[]; onJump: (l: number) => void }) {
  const tx = useTx();
  const [ov, setOv] = useState<{ languages: TlSummary[]; progress: Progress | null; targets: { code: string; name: string }[]; local_only: boolean; has_key: boolean } | null>(null);
  const [lang, setLang] = useState("");
  const [view, setView] = useState<View>("bilingual");
  const [lines, setLines] = useState<Record<string, { text: string; stale: boolean }>>({});
  const [err, setErr] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(
    () =>
      x.tlOverview(id).then((o) => {
        setOv(o);
        setLang((l) => l || o.languages[0]?.lang || o.targets[0]?.code || "");
        return o;
      }),
    [id],
  );
  useEffect(() => {
    load();
  }, [load]);
  useEffect(() => {
    if (!lang) return;
    x.tlGet(id, lang).then((t) => setLines(t.lines), () => setLines({}));
  }, [id, lang, ov?.progress?.done, ov?.languages.length]);
  useEffect(() => {
    if (!ov?.progress?.running) return;
    const h = setInterval(load, 1500);
    return () => clearInterval(h);
  }, [ov?.progress?.running, load]);

  if (!ov) return <p className="muted">…</p>;
  if (ov.local_only) return <div className="warn">{tx("tlLocal")}</div>;
  const cur = ov.languages.find((l) => l.lang === lang);
  const running = ov.progress?.running;

  const start = async () => {
    setErr(null);
    try {
      await x.tlStart(id, lang);
      load();
    } catch (e) {
      setErr(errText(e, tx));
    }
  };
  const exportAs = async (mode: "only" | "both") => {
    const path = await save({ defaultPath: `translation-${lang}.txt`, filters: [{ name: "txt", extensions: ["txt"] }] });
    if (path) {
      await x.tlExport(id, lang, mode, path);
      setMsg(path);
    }
  };

  return (
    <div className="col">
      {!ov.has_key && <div className="warn">{tx("tlNoKey")}</div>}
      <div className="card row">
        <label className="field">
          {tx("targetLang")}
          <select value={lang} onChange={(e) => setLang(e.target.value)}>
            {ov.targets.map((t) => (
              <option key={t.code} value={t.code}>
                {t.name}
                {ov.languages.some((l) => l.lang === t.code) ? " ✓" : ""}
              </option>
            ))}
          </select>
        </label>
        <button className="primary" disabled={running || !ov.has_key} onClick={start}>
          {cur ? (cur.lines < cur.total || cur.stale ? tx("tlContinue") : tx("translate")) : tx("tlStart")}
        </button>
        <div className="row small">
          {(["original", "tlOnly", "bilingual"] as View[]).map((v) => (
            <label key={v}>
              <input type="radio" checked={view === v} onChange={() => setView(v)} /> {tx(v)}
            </label>
          ))}
        </div>
        {cur && (
          <>
            <button onClick={() => exportAs("only")}>
              {tx("tlExport")} · {tx("tlOnly")}
            </button>
            <button onClick={() => exportAs("both")}>
              {tx("tlExport")} · {tx("bilingual")}
            </button>
            <button
              className="danger"
              onClick={async () => {
                if (await ask(tx("tlDelete") + "?", { kind: "warning" })) {
                  await x.tlDelete(id, lang);
                  load();
                }
              }}
            >
              {tx("tlDelete")}
            </button>
          </>
        )}
      </div>
      {running && (
        <div className="col">
          <span className="small muted">
            {tx("translating")} {ov.progress!.done}/{ov.progress!.total}
          </span>
          <div className="bar">
            <div style={{ width: ov.progress!.total ? `${(ov.progress!.done / ov.progress!.total) * 100}%` : "10%" }} />
          </div>
        </div>
      )}
      {ov.progress?.error && <div className="err">{tx("tlFailed")}: {ov.progress.error}</div>}
      {cur && cur.stale > 0 && <div className="warn">{tx("tlStaleN", { n: cur.stale })}</div>}
      {err && <div className="err">{err}</div>}
      {msg && <div className="small muted">{msg}</div>}
      <div className="card transcript">
        {segments.map((s) => {
          const t = lines[String(s.line_no)];
          return (
            <div key={s.id} className="line" onClick={() => onJump(s.line_no)}>
              <span className="small muted">{lineNo(s.line_no)}</span>
              <span className="small muted">{fmtTs(s.start_ms)}</span>
              <span className={`who-${s.track_kind}`}>{s.speaker_id ?? ""}</span>
              <span className="col" style={{ gap: 2 }}>
                {view !== "tlOnly" && <span>{s.text_final}</span>}
                {view !== "original" &&
                  (t ? (
                    <span className={view === "bilingual" ? "muted" : ""} title={t.stale ? tx("tlStale") : ""}>
                      {t.stale ? "⚠ " : ""}
                      {t.text}
                    </span>
                  ) : (
                    view === "tlOnly" && <span className="muted small">{tx("tlMissing")}</span>
                  ))}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

export function CaptionsPanel({ id }: { id: string }) {
  const tx = useTx();
  const [d, setD] = useState<{ lang: string; captions: Caption[] } | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    x.captions(id).then(setD);
  }, [id]);
  if (!d) return <p className="muted">…</p>;
  if (!d.captions.length) return <p className="muted">{tx("liveNone")}</p>;
  return (
    <div className="col">
      <div className="row">
        <span className="small muted">{tx("liveSaved")}</span>
        <button
          onClick={async () => {
            const path = await save({ defaultPath: "captions.txt", filters: [{ name: "txt", extensions: ["txt"] }] });
            if (path) {
              await x.captionsExport(id, path);
              setMsg(path);
            }
          }}
        >
          {tx("tlExport")}
        </button>
        {msg && <span className="small muted">{msg}</span>}
      </div>
      <div className="card transcript">
        {d.captions.map((c, i) => (
          <div key={i} className="line" style={{ gridTemplateColumns: "74px 1fr" }}>
            <span className="small muted">{fmtTs(c.start_ms)}</span>
            <span className="col" style={{ gap: 2 }}>
              <span>{c.text}</span>
              {c.translation && <span className="muted">{c.translation}</span>}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}
