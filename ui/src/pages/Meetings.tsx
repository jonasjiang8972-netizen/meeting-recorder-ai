import { ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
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
  TrackKind,
} from "../api";
import { AiTemplate, fmtBytes, x } from "../api2";
import { Learnable, v } from "../api3";
import { Key, useT } from "../i18n";
import { useTx } from "../strings";
import AiPanel from "../components/AiPanel";
import LearnBar from "../components/LearnBar";
import PushDialog from "../components/PushDialog";
import SpeakersCard from "../components/SpeakersCard";
import { CaptionsPanel, TranslatePanel } from "../components/TranslatePanel";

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
  const tx = useTx();
  const [items, setItems] = useState<Meeting[]>([]);
  const [q, setQ] = useState("");
  const [tags, setTags] = useState<Record<string, string[]>>({});
  const [allTags, setAllTags] = useState<[string, number][]>([]);
  const [tag, setTag] = useState("");
  const [selecting, setSelecting] = useState(false);
  const [sel, setSel] = useState<string[]>([]);
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(() => {
    (q.trim() ? api.searchMeetings(q.trim()) : api.listMeetings()).then((ms) => {
      setItems(ms);
      x.tagsOfMany(ms.map((m) => m.id)).then(setTags);
    });
    x.tagsAll().then(setAllTags);
  }, [q]);

  const shown = tag ? items.filter((m) => tags[m.id]?.includes(tag)) : items;

  const exportZip = async () => {
    const path = await save({ defaultPath: "meetings.zip", filters: [{ name: "zip", extensions: ["zip"] }] });
    if (path) {
      const n = await x.exportZip(sel, path, null);
      setMsg(`${n} → ${path}`);
    }
  };

  const importMedia = async () => {
    const exts = await v.importExtensions();
    const picked = await open({ multiple: true, filters: [{ name: "audio / video", extensions: exts }] });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (!paths.length) return;
    try {
      const ids = await v.importMedia(paths);
      setMsg(tx("importStarted", { n: ids.length }));
    } catch (e) {
      setMsg(String(e));
    }
    load();
  };

  const addTag = async () => {
    const v = window.prompt(tx("tagPrompt"));
    if (!v?.trim()) return;
    for (const id of sel) await x.tagsSet(id, [...(tags[id] ?? []), v.trim()]);
    load();
  };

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
      <div className="row">
        <input aria-label={t("search")} placeholder={t("search")} value={q} onChange={(e) => setQ(e.target.value)} style={{ flex: 1 }} />
        <select aria-label={tx("tagFilter")} value={tag} onChange={(e) => setTag(e.target.value)}>
          <option value="">{tx("allTags")}</option>
          {allTags.map(([n, c]) => (
            <option key={n} value={n}>
              {n} ({c})
            </option>
          ))}
        </select>
        <button
          className={selecting ? "on" : ""}
          onClick={() => {
            setSelecting(!selecting);
            setSel([]);
          }}
        >
          {tx("selectMode")}
        </button>
        <button onClick={importMedia}>{tx("importMedia")}</button>
      </div>
      {msg && !selecting && (
        <div className="small muted" role="status">
          {msg}
        </div>
      )}
      {selecting && (
        <div className="card row">
          <span className="small">{tx("selected")}: {sel.length}</span>
          <button onClick={() => setSel(sel.length === shown.length ? [] : shown.map((m) => m.id))}>{tx("selectAll")}</button>
          <button disabled={!sel.length} onClick={exportZip}>
            {tx("exportZip")}
          </button>
          <button disabled={!sel.length} onClick={addTag}>
            {tx("addTag")}
          </button>
          {msg && <span className="small muted">{msg}</span>}
        </div>
      )}
      <div className="card" style={{ padding: 0 }}>
        {shown.length === 0 && <p className="muted" style={{ padding: 12 }}>{t("empty_meetings")}</p>}
        {shown.map((m) => (
          <div
            key={m.id}
            className="list-item"
            role="button"
            tabIndex={0}
            onClick={() => (selecting ? setSel((s) => (s.includes(m.id) ? s.filter((y) => y !== m.id) : [...s, m.id])) : onOpen(m.id))}
            onKeyDown={(e) => e.key === "Enter" && onOpen(m.id)}
          >
            <div className="row" style={{ gap: 10 }}>
              {selecting && <input type="checkbox" aria-label={m.title} checked={sel.includes(m.id)} readOnly />}
              <div className="col" style={{ gap: 2 }}>
                <strong>{m.title}</strong>
                <span className="small muted">
                  {new Date(m.started_at).toLocaleString()} · {fmtTs(m.duration_ms)} · {m.cloud_policy === "local_only" ? t("local_only") : t("allow_cloud")}
                </span>
                {(tags[m.id]?.length ?? 0) > 0 && (
                  <span className="row" style={{ gap: 4 }}>
                    {tags[m.id].map((g) => (
                      <span key={g} className="badge">
                        {g}
                      </span>
                    ))}
                  </span>
                )}
              </div>
            </div>
            <StatusBadge s={m.status} />
          </div>
        ))}
      </div>
    </div>
  );
}

type Tab = "minutes" | "ai" | "transcript" | "translate" | "captions" | "analysis";

function Detail({ id, onBack }: { id: string; onBack: () => void }) {
  const t = useT();
  const tx = useTx();
  const [d, setD] = useState<MeetingDetail | null>(null);
  const [tab, setTab] = useState<Tab>("minutes");
  const [progress, setProgress] = useState<PipelineEvent | null>(null);
  const [highlight, setHighlight] = useState<number[]>([]);
  const [templates, setTemplates] = useState<AiTemplate[]>([]);
  const [version, setVersion] = useState(0);
  const [preview, setPreview] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [pushing, setPushing] = useState(false);
  const [localReady, setLocalReady] = useState(false);
  const audios = useRef<Partial<Record<TrackKind, HTMLAudioElement>>>({});

  const load = useCallback(
    () =>
      api.getMeeting(id).then((m) => {
        setD(m);
        setVersion((v) => v + 1);
      }),
    [id],
  );

  useEffect(() => {
    load();
    x.aiTemplates().then((r) => setTemplates(r.templates));
    v.localModels().then((s) => setLocalReady(s.supported && s.models.some((m) => m.installed)));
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
    setHighlight([line]);
    const s = byLine.get(line);
    if (s) play(s);
    setTimeout(() => document.getElementById(`line-${line}`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 50);
  };

  if (!d) return <p className="muted">…</p>;
  const m = d.meeting;
  const mins = d.minutes?.minutes;
  const busy = ["transcribing", "refining", "summarizing"].includes(m.status) || !!progress;

  const exportAs = async (format: "md" | "docx" | "pdf" | "txt") => {
    const { name } = await api.defaultExportName(id);
    const path = await save({ defaultPath: `${name}.${format}`, filters: [{ name: format, extensions: [format] }] });
    if (path) {
      await api.exportMeeting(id, format, path);
      setMsg(path);
    }
  };

  const highlightLines = (lines: number[]) => {
    setTab("transcript");
    setHighlight(lines);
    if (lines[0]) setTimeout(() => document.getElementById(`line-${lines[0]}`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 50);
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
            {t("processing")}: {stageName(progress.stage, tx)} {progress.total ? `${progress.done}/${progress.total}` : ""}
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
          <option value="">
            {tx("aiTemplate")}: {t("none")}
          </option>
          {templates.map((tp) => (
            <option key={tp.id} value={tp.id}>
              {tx("aiTemplate")}: {tp.name}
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
        <button onClick={() => exportAs("pdf")}>{t("export")} .pdf</button>
        <button onClick={() => exportAs("txt")}>{t("export")} .txt</button>
        <button disabled={!mins} onClick={() => setPushing(true)}>
          {tx("pushBtn")}
        </button>
        {localReady && mins && mins.source !== "cloud" && d.segments.length > 0 && (
          <button
            disabled={busy}
            onClick={() => {
              setMsg(null);
              v.localMinutes(id).catch((e) => setMsg(String(e) === "recording" ? tx("localRunning") : String(e)));
            }}
          >
            {tx("localRun")}
          </button>
        )}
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
      {pushing && <PushDialog id={id} localOnly={m.cloud_policy === "local_only"} onClose={() => setPushing(false)} />}
      <TagsAndStorage id={id} version={version} onChanged={load} />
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
        {(["minutes", "ai", "transcript", "translate", "captions", "analysis"] as Tab[]).map((k) => (
          <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>
            {k === "ai" ? tx("tabAiDesk") : k === "translate" ? tx("tabTranslate") : k === "captions" ? tx("tabCaptions") : t(`tab_${k}` as Key)}
          </button>
        ))}
      </div>

      {tab === "minutes" && mins && (
        <MinutesView
          minutes={mins}
          source={mins.source}
          model={d.minutes!.model}
          onJump={jump}
          onToggleAction={(i, done) => api.setActionDone(id, i, done).then(load)}
        />
      )}
      {tab === "ai" && <AiPanel id={id} onJump={jump} onHighlight={highlightLines} />}
      {tab === "transcript" && (
        <>
          <SpeakersCard id={id} version={version} onChanged={load} />
          <Transcript d={d} highlight={highlight} onPlay={play} onChanged={load} />
        </>
      )}
      {tab === "translate" && <TranslatePanel id={id} segments={d.segments} onJump={jump} />}
      {tab === "captions" && <CaptionsPanel id={id} />}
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
  model,
  onJump,
  onToggleAction,
}: {
  minutes: NonNullable<MeetingDetail["minutes"]>["minutes"];
  source: string;
  model: string;
  onJump: (l: number) => void;
  onToggleAction: (i: number, done: boolean) => void;
}) {
  const t = useT();
  const tx = useTx();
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
        {source !== "local" ? t("cloud_result") : model === "rules" ? t("local_result") : tx("localByModel", { m: model })}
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

/** Stage names from the string table; unknown stages show as they are. */
function stageName(stage: string, tx: (k: string) => string) {
  const s = tx(`stage_${stage}`);
  return s.startsWith("stage_") ? stage : s;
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
  highlight: number[];
  onPlay: (s: Segment) => void;
  onChanged: () => void;
}) {
  const t = useT();
  const [editing, setEditing] = useState<number | null>(null);
  const [learn, setLearn] = useState<Learnable | null>(null);
  const bySeg = useMemo(() => {
    const m = new Map<number, Correction[]>();
    d.corrections.forEach((c) => m.set(c.segment_id, [...(m.get(c.segment_id) ?? []), c]));
    return m;
  }, [d]);

  return (
    <div className="card transcript">
      {learn && <LearnBar meetingId={d.meeting.id} item={learn} onClose={() => setLearn(null)} />}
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
            className={`line ${highlight.includes(s.line_no) ? "hl" : ""}`}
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
                  const l = await api.editSegment(s.id, e.target.value);
                  if (l) setLearn(l);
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

/** Tags of a meeting, its disk use and "delete audio only" (PRD 5.11 D6). */
function TagsAndStorage({ id, version, onChanged }: { id: string; version: number; onChanged: () => void }) {
  const tx = useTx();
  const [tags, setTags] = useState<string[]>([]);
  const [st, setSt] = useState<Awaited<ReturnType<typeof x.storageMeeting>> | null>(null);
  const [input, setInput] = useState("");
  useEffect(() => {
    x.tagsOfMany([id]).then((m) => setTags(m[id] ?? []));
    x.storageMeeting(id).then(setSt, () => setSt(null));
  }, [id, version]);
  const put = (next: string[]) => x.tagsSet(id, next).then(setTags);
  return (
    <div className="card row" style={{ justifyContent: "space-between" }}>
      <div className="row">
        <span className="small muted">{tx("tags")}:</span>
        {tags.map((g) => (
          <span key={g} className="badge">
            {g}{" "}
            <button className="link" aria-label={tx("removeTag")} onClick={() => put(tags.filter((y) => y !== g))}>
              ×
            </button>
          </span>
        ))}
        <input
          placeholder={tx("tagsPh")}
          value={input}
          style={{ width: 140 }}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && input.trim()) {
              put([...tags, input.trim()]);
              setInput("");
            }
          }}
        />
      </div>
      {st && (
        <div className="row small muted">
          <span>
            {tx("storageCard")}: {fmtBytes(st.folder_bytes)} ({tx("audio")} {fmtBytes(st.detail.audio_total)})
          </span>
          {st.detail.audio_total > 0 && (
            <button
              onClick={async () => {
                if (await ask(tx("confirmDelAudio"), { kind: "warning" })) {
                  await x.deleteAudio(id);
                  onChanged();
                }
              }}
            >
              {tx("deleteAudioOnly")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
