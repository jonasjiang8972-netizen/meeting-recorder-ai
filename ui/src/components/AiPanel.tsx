// AI processing tab of a meeting (PRD 5.9 / 5.10): the same features as the web version.
import { ReactNode, useCallback, useEffect, useState } from "react";
import { ask, save } from "@tauri-apps/plugin-dialog";
import { ActionItem, fmtTs, lineNo } from "../api";
import { AiState, errText, Estimate, estText, fmtCost, fmtTok, RunReq, x } from "../api2";
import { useTx } from "../strings";

export function Ev({ ev, onJump }: { ev: number[]; onJump: (l: number) => void }) {
  if (!ev?.length) return null;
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

export default function AiPanel({ id, onJump, onHighlight }: { id: string; onJump: (l: number) => void; onHighlight: (lines: number[]) => void }) {
  const tx = useTx();
  const [s, setS] = useState<AiState | null>(null);
  const [tpl, setTpl] = useState("");
  const [picked, setPicked] = useState<string[]>([]);
  const [tone, setTone] = useState("");
  const [emailLang, setEmailLang] = useState("");
  const [est, setEst] = useState<Estimate | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(
    () =>
      x.aiGet(id).then((st) => {
        setS(st);
        return st;
      }),
    [id],
  );

  useEffect(() => {
    load().then((st) => {
      setTpl(st.template_id);
      const t = st.templates.find((t) => t.id === st.template_id);
      setPicked(t?.sections ?? []);
      setTone(t?.email_tone ?? "formal");
    });
  }, [load]);

  // Poll while a run is in progress.
  useEffect(() => {
    if (!s?.progress?.running) return;
    const h = setInterval(load, 1500);
    return () => clearInterval(h);
  }, [s?.progress?.running, load]);

  const req = (extra?: Partial<RunReq>): RunReq => ({ template_id: tpl, sections: picked, tone, lang: emailLang, ...extra });

  useEffect(() => {
    if (!s || s.local_only || !picked.length) return setEst(null);
    x.aiEstimate(id, req()).then(setEst).catch(() => setEst(null));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, tpl, picked.join(","), tone, emailLang, !!s]);

  if (!s) return <p className="muted">…</p>;

  const run = async (sections = picked, extra: Partial<RunReq> = {}) => {
    setErr(null);
    try {
      let r = await x.aiRun(id, req({ sections, ...extra }));
      while (!r.ok) {
        const q = r.need === "confirm" ? tx("confirmRun", { v: r.estimate ? estText(r.estimate, tx) : "" }) : tx("overwriteQ");
        if (!(await ask(q, { kind: "warning" }))) return;
        extra = r.need === "confirm" ? { ...extra, confirm: true } : { ...extra, overwrite_edited: true };
        r = await x.aiRun(id, req({ sections, ...extra }));
      }
      load();
    } catch (e) {
      setErr(errText(e, tx));
    }
  };

  const pickTemplate = (tid: string) => {
    setTpl(tid);
    const t = s.templates.find((t) => t.id === tid);
    setPicked(t?.sections ?? []);
    setTone(t?.email_tone ?? "formal");
  };

  const sec = s.sections;
  const running = s.progress?.running;
  const header = (key: string, title: string, extra?: ReactNode) => {
    const st = sec[key];
    return (
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h3>{title}</h3>
        <div className="row small muted">
          {st?.stale && <span className="badge warn">{tx("aiStale")}</span>}
          {st?.edited && <span className="badge">{tx("aiEdited")}</span>}
          {extra}
          {st && (
            <button disabled={running || s.local_only} onClick={() => run([key])} title={tx("aiRegen")}>
              ↻
            </button>
          )}
        </div>
      </div>
    );
  };

  const saveText = async (name: string, ext: string, text: string) => {
    const path = await save({ defaultPath: `${name}.${ext}`, filters: [{ name: ext, extensions: [ext] }] });
    if (path) {
      await x.saveText(path, text);
      setMsg(path);
    }
  };

  return (
    <div className="col">
      {s.local_only && <div className="warn">{tx("aiLocal")}</div>}
      {!s.local_only && !s.has_key && <div className="warn">{tx("aiNoKey")}</div>}

      <div className="card col">
        <div className="row">
          <label className="field">
            {tx("meetingType")}
            <select value={tpl} onChange={(e) => pickTemplate(e.target.value)}>
              {s.templates.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </select>
          </label>
          {picked.includes("email") && (
            <>
              <label className="field">
                {tx("tone")}
                <select value={tone} onChange={(e) => setTone(e.target.value)}>
                  <option value="formal">{tx("tone_formal")}</option>
                  <option value="brief">{tx("tone_brief")}</option>
                </select>
              </label>
              <label className="field">
                {tx("emailLang")}
                <select value={emailLang} onChange={(e) => setEmailLang(e.target.value)}>
                  <option value="">{tx("sameLang")}</option>
                  {s.email_langs.map((l) => (
                    <option key={l.code} value={l.code}>
                      {l.name}
                    </option>
                  ))}
                </select>
              </label>
            </>
          )}
        </div>
        <div className="row small">
          {["topics", "decisions", "actions", "open_questions", "chapters", "speakers", "keywords", "signals", "email"].map((k) => (
            <label key={k}>
              <input
                type="checkbox"
                checked={picked.includes(k)}
                onChange={(e) => setPicked((p) => (e.target.checked ? [...p, k] : p.filter((y) => y !== k)))}
              />{" "}
              {tx(`sec_${k}`)}
            </label>
          ))}
        </div>
        <div className="row">
          <button className="primary" disabled={running || s.local_only || !s.has_key || !picked.length} onClick={() => run()}>
            {Object.keys(sec).length ? tx("aiRegen") : tx("aiGenerate")}
          </button>
          {est && (
            <span className="small muted" title={est.calibrated ? tx("estCal") : tx("estUncal")}>
              {tx("estTitle")}: {estText(est, tx)} · {s.model}
            </span>
          )}
        </div>
        {running && (
          <div className="col">
            <span className="small muted">
              {tx("aiRunning")} {s.progress!.total ? `${s.progress!.done}/${s.progress!.total}` : ""}
            </span>
            <div className="bar">
              <div style={{ width: s.progress!.total ? `${(s.progress!.done / s.progress!.total) * 100}%` : "15%" }} />
            </div>
          </div>
        )}
        {s.progress?.error && <div className="err">{tx("aiFailed")}: {s.progress.error}</div>}
        {err && <div className="err">{err}</div>}
        {msg && <div className="small muted">{msg}</div>}
      </div>

      {!Object.keys(sec).length && !running && <p className="muted">{tx("aiEmpty")}</p>}

      {sec.topics && (
        <div className="card">
          {header("topics", tx("sec_topics"))}
          {(sec.topics.data as unknown as { summary?: string }).summary && <p>{(sec.topics.data as unknown as { summary: string }).summary}</p>}
          {topicsOf(sec.topics.data).map((tp, i) => (
            <div key={i} className="col" style={{ marginBottom: 8 }}>
              <strong>
                {tp.title}{" "}
                <button className="small" onClick={() => onJump(tp.start_line)}>
                  {lineNo(tp.start_line)}–{lineNo(tp.end_line)}
                </button>
              </strong>
              <ul>
                {tp.conclusions.map((c, j) => (
                  <li key={`c${j}`}>
                    <strong>{tx("conclusion")}：</strong>
                    {c.text}
                    <Ev ev={c.evidence} onJump={onJump} />
                  </li>
                ))}
                {tp.points.map((c, j) => (
                  <li key={`p${j}`}>
                    {c.text}
                    <Ev ev={c.evidence} onJump={onJump} />
                  </li>
                ))}
              </ul>
            </div>
          ))}
          {risksOf(sec.topics.data).length > 0 && (
            <>
              <h4>{tx("risks")}</h4>
              <ul>
                {risksOf(sec.topics.data).map((r, i) => (
                  <li key={i}>
                    {r.text}
                    <Ev ev={r.evidence} onJump={onJump} />
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}

      {sec.decisions && sec.decisions.data.length > 0 && (
        <div className="card">
          {header("decisions", tx("sec_decisions"))}
          <ul>
            {sec.decisions.data.map((d, i) => (
              <li key={i}>
                {d.text}
                {d.reason && (
                  <span className="small muted">
                    {" "}
                    （{tx("reason")}：{d.reason}）
                  </span>
                )}
                <Ev ev={d.evidence} onJump={onJump} />
              </li>
            ))}
          </ul>
        </div>
      )}

      {sec.actions && (
        <Actions
          id={id}
          items={sec.actions.data}
          header={header(
            "actions",
            tx("sec_actions"),
            <>
              <button onClick={async () => saveText("actions", "csv", await x.aiActionsText(id, "csv"))}>{tx("exportCsv")}</button>
              <button
                onClick={async () => {
                  await navigator.clipboard.writeText(await x.aiActionsText(id, "md"));
                  setMsg(tx("copied"));
                }}
              >
                {tx("copyMd")}
              </button>
            </>,
          )}
          onJump={onJump}
          onSaved={load}
        />
      )}

      {sec.open_questions && sec.open_questions.data.length > 0 && (
        <div className="card">
          {header("open_questions", tx("sec_open_questions"))}
          <ul>
            {sec.open_questions.data.map((q, i) => (
              <li key={i}>
                {q.text}
                {q.owner && (
                  <span className="small muted">
                    {" "}
                    · {tx("followUp")}：{q.owner}
                  </span>
                )}
                <Ev ev={q.evidence} onJump={onJump} />
              </li>
            ))}
          </ul>
        </div>
      )}

      {sec.chapters && sec.chapters.data.length > 0 && (
        <div className="card">
          {header("chapters", tx("sec_chapters"))}
          {sec.chapters.data.map((c, i) => (
            <div key={i} className="row small" style={{ alignItems: "flex-start" }}>
              <button onClick={() => onJump(c.start_line)}>{lineNo(c.start_line)}</button>
              <div className="col" style={{ gap: 2, flex: 1 }}>
                <strong>{c.title}</strong>
                <span className="muted">{c.summary}</span>
              </div>
            </div>
          ))}
        </div>
      )}

      {s.extras.talk.length > 0 && (
        <div className="card">
          {header("speakers", tx("sec_speakers"))}
          {s.extras.talk.map((t) => {
            const pts = sec.speakers?.data.find((p) => p.speaker === t.speaker)?.points ?? [];
            return (
              <div key={t.speaker} className="col" style={{ marginBottom: 6 }}>
                <div className="row small">
                  <strong style={{ width: 90 }}>{t.speaker}</strong>
                  <div className="bar" style={{ width: 200 }}>
                    <div style={{ width: `${t.share * 100}%` }} />
                  </div>
                  <span className="muted">
                    {Math.round(t.share * 100)}% · {fmtTs(t.ms)} · {tx("turns")} {t.turns} · {tx("longest")} {fmtTs(t.longest_ms)}
                  </span>
                </div>
                {pts.length > 0 && (
                  <ul>
                    {pts.map((p, i) => (
                      <li key={i}>
                        {p.text}
                        <Ev ev={p.evidence} onJump={onJump} />
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            );
          })}
        </div>
      )}

      {(sec.keywords || s.extras.glossary_hits.length > 0) && (
        <div className="card">
          {header("keywords", tx("sec_keywords"))}
          <p className="small muted">{tx("kwHint")}</p>
          <div className="row">
            {(sec.keywords?.data ?? []).map((k) => {
              const known = s.extras.glossary_terms.some((g) => g.toLowerCase() === k.term.toLowerCase());
              return (
                <span key={k.term} className="badge" title={tx(`kw_${k.kind}`)}>
                  <button className="link" onClick={() => onHighlight(k.lines)}>
                    {k.term}
                  </button>
                  {known ? (
                    <span className="muted"> ✓</span>
                  ) : (
                    <button
                      className="link"
                      disabled={!s.extras.domain_id}
                      onClick={() => x.glossaryAdd(id, k.term).then(load, (e) => setErr(String(e)))}
                    >
                      {" "}
                      {tx("addGlossary")}
                    </button>
                  )}
                </span>
              );
            })}
          </div>
          {s.extras.glossary_hits.length > 0 && (
            <>
              <h4>{tx("glossaryHits")}</h4>
              <div className="row">
                {s.extras.glossary_hits.map((h) => (
                  <span key={h.term} className="badge">
                    <button className="link" onClick={() => onHighlight(h.lines)}>
                      ★ {h.term} ({h.lines.length})
                    </button>
                  </span>
                ))}
              </div>
            </>
          )}
        </div>
      )}

      {sec.signals && sec.signals.data.length > 0 && (
        <div className="card">
          {header("signals", tx("sec_signals"))}
          <ul>
            {sec.signals.data.map((g, i) => (
              <li key={i}>
                <span className={`badge ${g.level === "high" ? "warn" : ""}`}>
                  {tx(`sig_${g.kind}`)} · {tx(`lvl_${g.level}`)}
                </span>{" "}
                {g.text}
                <Ev ev={g.evidence} onJump={onJump} />
              </li>
            ))}
          </ul>
        </div>
      )}

      {sec.email && (
        <div className="card col">
          {header(
            "email",
            tx("sec_email"),
            <button
              onClick={async () => {
                const e = sec.email!.data;
                await navigator.clipboard.writeText(`${e.subject}\n\n${e.body}`);
                setMsg(tx("copied"));
              }}
            >
              {tx("copy")}
            </button>,
          )}
          <strong>
            {tx("subject")}：{sec.email.data.subject}
          </strong>
          <pre style={{ whiteSpace: "pre-wrap" }}>{sec.email.data.body}</pre>
          <span className="small muted">{tx("emailNote")}</span>
        </div>
      )}

      <Qa id={id} s={s} onJump={onJump} onChanged={load} />

      {s.usage.length > 0 && (
        <div className="card">
          <h3>{tx("meetingUsage")}</h3>
          <table>
            <tbody>
              {s.usage.map((u) => (
                <tr key={u.key}>
                  <td>{featureName(u.key, tx)}</td>
                  <td className="small">
                    {u.calls} {tx("calls")}
                  </td>
                  <td className="small">
                    {fmtTok(u.tokens_in)} / {fmtTok(u.tokens_out)}
                  </td>
                  <td className="small">{fmtCost(u.cost)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function topicsOf(data: unknown) {
  const d = data as { topics?: unknown } | unknown[];
  return ((Array.isArray(d) ? d : (d as { topics?: unknown[] }).topics) ?? []) as {
    title: string;
    start_line: number;
    end_line: number;
    conclusions: { text: string; evidence: number[] }[];
    points: { text: string; evidence: number[] }[];
  }[];
}

function risksOf(data: unknown) {
  return (((data as { risks?: unknown[] }) ?? {}).risks ?? []) as { text: string; evidence: number[] }[];
}

export function featureName(key: string, tx: (k: string) => string) {
  const m: Record<string, string> = {
    refine: "f_refine",
    translate: "f_translate",
    live: "f_live",
    pipeline: "f_legacy",
    "ai:generate": "aiTab",
    "ai:email": "sec_email",
    "ai:qa": "qaTitle",
    "ai:cross": "cross",
  };
  return m[key] ? tx(m[key]) : key;
}

function Actions({
  id,
  items,
  header,
  onJump,
  onSaved,
}: {
  id: string;
  items: ActionItem[];
  header: ReactNode;
  onJump: (l: number) => void;
  onSaved: () => void;
}) {
  const tx = useTx();
  const [rows, setRows] = useState(items);
  useEffect(() => setRows(items), [items]);
  const put = (next: ActionItem[]) => {
    setRows(next);
    x.aiPutActions(id, next).then(onSaved);
  };
  const edit = (i: number, k: keyof ActionItem, v: string | boolean) => setRows(rows.map((r, j) => (j === i ? { ...r, [k]: v } : r)));
  return (
    <div className="card">
      {header}
      <table>
        <tbody>
          {rows.map((a, i) => (
            <tr key={i}>
              <td style={{ width: 28 }}>
                <input type="checkbox" aria-label={a.task} checked={a.done} onChange={(e) => put(rows.map((r, j) => (j === i ? { ...r, done: e.target.checked } : r)))} />
              </td>
              <td>
                <input value={a.task} onChange={(e) => edit(i, "task", e.target.value)} onBlur={() => put(rows)} style={{ width: "100%" }} />
                <Ev ev={a.evidence} onJump={onJump} />
              </td>
              <td style={{ width: 110 }}>
                <input placeholder={tx("owner")} value={a.owner} onChange={(e) => edit(i, "owner", e.target.value)} onBlur={() => put(rows)} style={{ width: 100 }} />
              </td>
              <td style={{ width: 110 }}>
                <input placeholder={tx("due")} value={a.due} onChange={(e) => edit(i, "due", e.target.value)} onBlur={() => put(rows)} style={{ width: 100 }} />
              </td>
              <td style={{ width: 30 }}>
                <button onClick={() => put(rows.filter((_, j) => j !== i))}>×</button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <button onClick={() => put([...rows, { task: "", owner: "", due: "", evidence: [], done: false }])}>{tx("addRow")}</button>
    </div>
  );
}

function Qa({ id, s, onJump, onChanged }: { id: string; s: AiState; onJump: (l: number) => void; onChanged: () => void }) {
  const tx = useTx();
  const [q, setQ] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const askQ = async () => {
    if (!q.trim()) return;
    setBusy(true);
    setErr(null);
    try {
      let r = await x.qaAsk(id, q, false);
      if (!r.ok && r.need === "confirm") {
        if (!(await ask(tx("qaConfirm", { v: r.estimate ? estText(r.estimate, tx) : "" }), { kind: "warning" }))) return;
        r = await x.qaAsk(id, q, true);
      }
      setQ("");
      onChanged();
    } catch (e) {
      setErr(errText(e, tx));
    } finally {
      setBusy(false);
    }
  };
  if (s.local_only) return null;
  return (
    <div className="card col">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h3>{tx("qaTitle")}</h3>
        {s.extras.qa.length > 0 && (
          <button className="small" onClick={() => x.qaDelete(id, null).then(onChanged)}>
            {tx("qaClear")}
          </button>
        )}
      </div>
      {s.extras.qa.map((t) => (
        <div key={t.id} className="col" style={{ gap: 2, marginBottom: 6 }}>
          <strong>Q：{t.question}</strong>
          <span className={t.answer.not_found ? "muted" : ""}>
            {t.answer.not_found ? tx("qaNotFound") : t.answer.answer}
            <Ev ev={t.answer.evidence} onJump={onJump} />
            <button className="link small" onClick={() => x.qaDelete(id, t.id).then(onChanged)}>
              ×
            </button>
          </span>
        </div>
      ))}
      <div className="row">
        <input
          placeholder={tx("qaPh")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && askQ()}
          style={{ flex: 1 }}
          disabled={busy || !s.has_key}
        />
        <button className="primary" disabled={busy || !s.has_key || !q.trim()} onClick={askQ}>
          {tx("qaAsk")}
        </button>
      </div>
      <span className="small muted">
        {tx("qaEach", { v: estText(s.extras.qa_estimate, tx) })} · {tx("qaOnly")}
      </span>
      {err && <div className="err">{err}</div>}
    </div>
  );
}
