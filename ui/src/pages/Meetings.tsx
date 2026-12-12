import { ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ask, save } from "@tauri-apps/plugin-dialog";
import {
  api,
  Correction,
  EvidenceItem,
  fmtTs,
  lineNo,
  Meeting,
  MeetingDetail,
  MeetingStatus,
  Segment,
  Template,
  TrackKind,
} from "../api";
import { Key, useLang, useT } from "../i18n";

interface PipelineEvent {
  meeting_id: string;
  stage: string;
  done: number;
  total: number;
  status: MeetingStatus | null;
}

export default function MeetingsPage({ openId, onOpen }: { openId: string | null; onOpen: (id: string | null) => void }) {
  return openId ? <Detail id={openId} onBack={() => onOpen(null)} /> : <List onOpen={onOpen} />;
}

function StatusBadge({ s }: { s: MeetingStatus }) {
  const t = useT();
  return <span className={`badge ${s === "failed" || s === "queued" ? "warn" : ""}`}>{t(`status_${s}` as Key)}</span>;
}

function List({ onOpen }: { onOpen: (id: string) => void }) {
  const t = useT();
  const [items, setItems] = useState<Meeting[]>([]);
  const [q, setQ] = useState("");

  const load = useCallback(() => {
    (q.trim() ? api.searchMeetings(q.trim()) : api.listMeetings()).then(setItems);
  }, [q]);

  useEffect(() => {
    const h = setTimeout(load, 200);
    return () => clearTimeout(h);
  }, [load]);

  useEffect(() => {
    const un = listen<PipelineEvent>("pipeline", (e) => e.payload.status && load());
    return () => {
      un.then((f) => f());
    };
  }, [load]);

  return (
    <div className="col">
      <input aria-label={t("search")} placeholder={t("search")} value={q} onChange={(e) => setQ(e.target.value)} />
      <div className="card" style={{ padding: 0 }}>
        {items.length === 0 && <p className="muted" style={{ padding: 12 }}>{t("empty_meetings")}</p>}
        {items.map((m) => (
          <div
            key={m.id}
            className="list-item"
            role="button"
            tabIndex={0}
            onClick={() => onOpen(m.id)}
            onKeyDown={(e) => e.key === "Enter" && onOpen(m.id)}
          >
            <div className="col" style={{ gap: 2 }}>
              <strong>{m.title}</strong>
              <span className="small muted">
                {new Date(m.started_at).toLocaleString()} · {fmtTs(m.duration_ms)} · {m.cloud_policy === "local_only" ? t("local_only") : t("allow_cloud")}
              </span>
            </div>
            <StatusBadge s={m.status} />
          </div>
        ))}
      </div>
    </div>
  );
}

type Tab = "minutes" | "transcript" | "analysis";

function Detail({ id, onBack }: { id: string; onBack: () => void }) {
  const t = useT();
  const lang = useLang();
  const [d, setD] = useState<MeetingDetail | null>(null);
  const [tab, setTab] = useState<Tab>("minutes");
  const [progress, setProgress] = useState<PipelineEvent | null>(null);
  const [highlight, setHighlight] = useState<number | null>(null);
  const [templates, setTemplates] = useState<Template[]>([]);
  const [preview, setPreview] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const audios = useRef<Partial<Record<TrackKind, HTMLAudioElement>>>({});

  const load = useCallback(() => api.getMeeting(id).then(setD), [id]);

  useEffect(() => {
    load();
    api.listTemplates().then(setTemplates);
  }, [load]);

  useEffect(() => {
    const un = listen<PipelineEvent>("pipeline", (e) => {
      if (e.payload.meeting_id !== id) return;
      setProgress(e.payload.status ? null : e.payload);
      if (e.payload.status) load();
    });
    return () => {
      un.then((f) => f());
    };
  }, [id, load]);

  const byLine = useMemo(() => new Map(d?.segments.map((s) => [s.line_no, s]) ?? []), [d]);

  // F-12: play the original audio of a line (±0.5 s).
  const play = (s: Segment) => {
    Object.values(audios.current).forEach((a) => a?.pause());
    const a = audios.current[s.track_kind];
    if (!a) return;
    a.currentTime = Math.max(0, s.start_ms / 1000 - 0.2);
    a.play();
    const stopAt = s.end_ms / 1000 + 0.3;
    const h = () => {
      if (a.currentTime >= stopAt) {
        a.pause();
        a.removeEventListener("timeupdate", h);
      }
    };
    a.addEventListener("timeupdate", h);
  };

  const jump = (line: number) => {
    setTab("transcript");
    setHighlight(line);
    const s = byLine.get(line);
    if (s) play(s);
    setTimeout(() => document.getElementById(`line-${line}`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 50);
  };

  if (!d) return <p className="muted">…</p>;
  const m = d.meeting;
  const mins = d.minutes?.minutes;
  const busy = ["transcribing", "refining", "summarizing"].includes(m.status) || !!progress;

  const exportAs = async (format: "md" | "docx" | "txt") => {
    const { name } = await api.defaultExportName(id);
    const path = await save({ defaultPath: `${name}.${format}`, filters: [{ name: format, extensions: [format] }] });
    if (path) {
      await api.exportMeeting(id, format, path);
      setMsg(path);
    }
  };

  const updatePolicy = async (allow: boolean) => {
    await api.updateMeeting(id, { cloud_policy: allow ? "allow_cloud" : "local_only" });
    load();
  };

  return (
    <div className="col">
      {d.tracks.map(([kind, path]) => (
        <audio
          key={kind}
          ref={(el) => {
            if (el) audios.current[kind] = el;
          }}
          src={convertFileSrc(path)}
          preload="none"
        />
      ))}
      <div className="row" style={{ justifyContent: "space-between" }}>
        <div className="row">
          <button onClick={onBack}>←</button>
          <input
            aria-label={t("title")}
            defaultValue={m.title}
            onBlur={(e) => e.target.value !== m.title && api.updateMeeting(id, { title: e.target.value }).then(load)}
            style={{ fontSize: 18, fontWeight: 600, minWidth: 320 }}
          />
          <StatusBadge s={m.status} />
        </div>
        <span className="small muted">
          {new Date(m.started_at).toLocaleString()} · {fmtTs(m.duration_ms)}
        </span>
      </div>

      {progress && (
        <div className="col">
          <span className="small muted">
            {t("processing")}: {progress.stage} {progress.total ? `${progress.done}/${progress.total}` : ""}
          </span>
          <div className="bar">
            <div style={{ width: progress.total ? `${(progress.done / progress.total) * 100}%` : "15%" }} />
          </div>
        </div>
      )}

      <div className="card row">
        <label className="row small">
          <input type="checkbox" checked={m.cloud_policy === "allow_cloud"} onChange={(e) => updatePolicy(e.target.checked)} />
          {t("allow_cloud")}
        </label>
        <select
          aria-label={t("template")}
          value={m.template_id ?? ""}
          onChange={(e) => api.updateMeeting(id, { template_id: e.target.value }).then(load)}
        >
          <option value="">{t("template")}: {t("none")}</option>
          {templates.map((tp) => (
            <option key={tp.id} value={tp.id}>
              {tp.name[lang] ?? tp.name.zh}
            </option>
          ))}
        </select>
        <button disabled={busy || m.cloud_policy !== "allow_cloud"} onClick={() => api.processMeeting(id, !!mins && mins.source === "cloud")}>
          {mins?.source === "cloud" ? t("regenerate") : t("run_cloud")}
        </button>
        <button disabled={m.cloud_policy !== "allow_cloud"} onClick={() => api.previewCloudPayload(id).then(setPreview)}>
          {t("preview")}
        </button>
        <button onClick={() => api.rejectAllAi(id).then(load)}>{t("undo_all_ai")}</button>
        <button
          onClick={async () => {
            await navigator.clipboard.writeText(await api.minutesMarkdown(id));
            setMsg(t("copied"));
          }}
        >
          {t("copy_minutes")}
        </button>
        <button onClick={() => exportAs("md")}>{t("export")} .md</button>
        <button onClick={() => exportAs("docx")}>{t("export")} .docx</button>
        <button onClick={() => exportAs("txt")}>{t("export")} .txt</button>
        <button
          className="danger"
          onClick={async () => {
            if (await ask(t("delete_confirm"), { kind: "warning" })) {
              await api.deleteMeeting(id);
              onBack();
            }
          }}
        >
          {t("delete")}
        </button>
        {d.usage[0] > 0 && (
          <span className="small muted">
            {t("usage")}: {d.usage[0] + d.usage[1]} tokens ≈ ${d.usage[2].toFixed(3)}
          </span>
        )}
      </div>
      {msg && <div className="small muted">{msg}</div>}
      {preview !== null && (
        <div className="card">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <h3>{t("preview")}</h3>
            <button onClick={() => setPreview(null)}>×</button>
          </div>
          <pre>{preview}</pre>
        </div>
      )}

      <div className="tabs" role="tablist">
        {(["minutes", "transcript", "analysis"] as Tab[]).map((k) => (
          <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>
            {t(`tab_${k}` as Key)}
          </button>
        ))}
      </div>

      {tab === "minutes" && mins && (
        <MinutesView
          minutes={mins}
          source={mins.source}
          onJump={jump}
          onToggleAction={(i, done) => api.setActionDone(id, i, done).then(load)}
        />
      )}
      {tab === "transcript" && (
        <Transcript d={d} highlight={highlight} onPlay={play} onChanged={load} />
      )}
      {tab === "analysis" && d.analysis && (
        <div className="col">
          <div className="card">
            <h3>{t("keywords")}</h3>
            <div className="row">
              {d.analysis.keywords.map((k) => (
                <span key={k.text} className="badge" title={String(k.count)}>
                  {k.in_glossary ? "★ " : ""}
                  {k.text}
                </span>
              ))}
            </div>
          </div>
          <div className="card">
            <h3>{t("talk_time")}</h3>
            {d.analysis.talk_time.map((s) => (
              <div key={s.speaker} className="row small">
                <span style={{ width: 80 }}>{s.speaker}</span>
                <div className="bar" style={{ width: 240 }}>
                  <div style={{ width: `${s.share * 100}%` }} />
                </div>
                <span>
                  {Math.round(s.share * 100)}% · {fmtTs(s.ms)}
                </span>
              </div>
            ))}
          </div>
          <div className="card">
            <h3>{t("chapters")}</h3>
            {d.analysis.chapters.map((c) => (
              <div key={c.start_line} className="row small">
                <button onClick={() => jump(c.start_line)}>{fmtTs(c.start_ms)}</button>
                <span>{c.title}</span>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

function Evidence({ ev, onJump }: { ev: number[]; onJump: (l: number) => void }) {
  return (
    <span className="ev">
      {ev.map((n) => (
        <button key={n} onClick={() => onJump(n)}>
          {lineNo(n)}
        </button>
      ))}
    </span>
  );
}

function MinutesView({
  minutes,
  source,
  onJump,
  onToggleAction,
}: {
  minutes: NonNullable<MeetingDetail["minutes"]>["minutes"];
  source: string;
  onJump: (l: number) => void;
  onToggleAction: (i: number, done: boolean) => void;
}) {
  const t = useT();
  const section = (title: string, items: EvidenceItem[]): ReactNode =>
    items.length > 0 && (
      <div className="card">
        <h3>{title}</h3>
        <ul>
          {items.map((x, i) => (
            <li key={i}>
              {x.text}
              <Evidence ev={x.evidence} onJump={onJump} />
            </li>
          ))}
        </ul>
      </div>
    );
  return (
    <div className="col">
      <span className="badge" style={{ alignSelf: "flex-start" }}>
        {source === "local" ? t("local_result") : t("cloud_result")}
      </span>
      <div className="card">
        <h3>{t("summary")}</h3>
        <p>{minutes.summary}</p>
      </div>
      {section(t("decisions"), minutes.decisions)}
      {minutes.action_items.length > 0 && (
        <div className="card">
          <h3>{t("actions")}</h3>
          <table>
            <tbody>
              {minutes.action_items.map((a, i) => (
                <tr key={i}>
                  <td style={{ width: 28 }}>
                    <input type="checkbox" aria-label={a.task} checked={a.done} onChange={(e) => onToggleAction(i, e.target.checked)} />
                  </td>
                  <td>
                    {a.task}
                    <Evidence ev={a.evidence} onJump={onJump} />
                  </td>
                  <td className="small">
                    {t("owner")}: {a.owner}
                  </td>
                  <td className="small">{a.due && `${t("due")}: ${a.due}`}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {section(t("risks"), minutes.risks)}
      {section(t("questions"), minutes.open_questions)}
    </div>
  );
}

/** Renders text with applied corrections highlighted by source (F-31). */
function highlightText(text: string, cs: Correction[], onClick: (c: Correction) => void) {
  const applied = cs.filter((c) => c.status === "applied" && c.to_text && text.includes(c.to_text));
  if (applied.length === 0) return text;
  const parts: ReactNode[] = [];
  let rest = text;
  let key = 0;
  while (rest.length) {
    let best: { idx: number; c: Correction } | null = null;
    for (const c of applied) {
      const idx = rest.indexOf(c.to_text);
      if (idx >= 0 && (!best || idx < best.idx)) best = { idx, c };
    }
    if (!best) {
      parts.push(rest);
      break;
    }
    const { idx, c } = best;
    parts.push(rest.slice(0, idx));
    parts.push(
      <mark
        key={key++}
        className={c.source}
        title={`${c.from_text} → ${c.to_text}`}
        onClick={(e) => {
          e.stopPropagation();
          onClick(c);
        }}
      >
        {c.to_text}
      </mark>,
    );
    rest = rest.slice(idx + c.to_text.length);
  }
  return parts;
}

function Transcript({
  d,
  highlight,
  onPlay,
  onChanged,
}: {
  d: MeetingDetail;
  highlight: number | null;
  onPlay: (s: Segment) => void;
  onChanged: () => void;
}) {
  const t = useT();
  const [editing, setEditing] = useState<number | null>(null);
  const bySeg = useMemo(() => {
    const m = new Map<number, Correction[]>();
    d.corrections.forEach((c) => m.set(c.segment_id, [...(m.get(c.segment_id) ?? []), c]));
    return m;
  }, [d]);

  return (
    <div className="card transcript">
      <div className="row small muted">
        <mark className="dict">{t("dict_fix")}</mark>
        <mark className="llm">{t("ai_fix")}</mark>
        <mark className="user">{t("user_fix")}</mark>
      </div>
      {d.segments.map((s) => {
        const cs = bySeg.get(s.id) ?? [];
        const rejected = cs.filter((c) => c.status === "rejected" && c.source !== "user");
        return (
          <div
            key={s.id}
            id={`line-${s.line_no}`}
            className={`line ${highlight === s.line_no ? "hl" : ""}`}
            onClick={() => onPlay(s)}
            onDoubleClick={() => setEditing(s.id)}
          >
            <span className="small muted">{lineNo(s.line_no)}</span>
            <span className="small muted">{fmtTs(s.start_ms)}</span>
            <span className={`who-${s.track_kind}`}>{s.speaker_id ?? (s.track_kind === "mic" ? t("me") : t("them"))}</span>
            {editing === s.id ? (
              <input
                autoFocus
                defaultValue={s.text_final}
                onClick={(e) => e.stopPropagation()}
                onKeyDown={(e) => e.key === "Escape" && setEditing(null)}
                onBlur={async (e) => {
                  await api.editSegment(s.id, e.target.value);
                  setEditing(null);
                  onChanged();
                }}
              />
            ) : (
              <span>
                {highlightText(s.text_final, cs, (c) => api.rejectCorrection(d.meeting.id, c.id).then(onChanged))}
                {rejected.map((c) => (
                  <button
                    key={c.id}
                    className="small"
                    style={{ marginLeft: 6, padding: "0 6px" }}
                    title={t("accept")}
                    onClick={(e) => {
                      e.stopPropagation();
                      api.acceptCorrection(d.meeting.id, c.id).then(onChanged);
                    }}
                  >
                    ↺ {c.from_text}→{c.to_text}
                  </button>
                ))}
              </span>
            )}
          </div>
        );
      })}
    </div>
  );
}
