// Cross-meeting summary by tag or by picked meetings (PRD 5.10 B5).
import { useCallback, useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, Meeting } from "../api";
import { CrossState, errText, estText, Ref, x } from "../api2";
import { useTx } from "../strings";

export default function CrossPage({ onOpen }: { onOpen: (id: string) => void }) {
  const tx = useTx();
  const [mode, setMode] = useState<"tag" | "pick">("tag");
  const [tag, setTag] = useState("");
  const [ids, setIds] = useState<string[]>([]);
  const [meetings, setMeetings] = useState<Meeting[]>([]);
  const [s, setS] = useState<CrossState | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = useCallback(() => x.crossGet(mode === "tag" ? tag : "", mode === "pick" ? ids : []).then(setS), [mode, tag, ids]);
  useEffect(() => {
    load();
  }, [load]);
  useEffect(() => {
    api.listMeetings().then(setMeetings);
  }, []);
  useEffect(() => {
    if (!s?.progress?.running) return;
    const h = setInterval(load, 1500);
    return () => clearInterval(h);
  }, [s?.progress?.running, load]);

  const used = s?.members?.filter((m) => m.used).length ?? 0;
  const run = async () => {
    setErr(null);
    try {
      const t = mode === "tag" ? tag : "";
      const l = mode === "pick" ? ids : [];
      let r = await x.crossRun(t, l, false);
      if (!r.ok && r.need === "confirm") {
        if (!(await ask(tx("confirmRun", { v: r.estimate ? estText(r.estimate, tx) : "" }), { kind: "warning" }))) return;
        r = await x.crossRun(t, l, true);
      }
      load();
    } catch (e) {
      setErr(errText(e, tx));
    }
  };

  const title = (id: string) => s?.members?.find((m) => m.id === id)?.title ?? id;
  const refs = (rs: Ref[]) => (
    <span className="ev">
      {rs.map((r, i) => (
        <button key={i} onClick={() => onOpen(r.meeting_id)} title={title(r.meeting_id)}>
          {title(r.meeting_id).slice(0, 12)} L{r.line}
        </button>
      ))}
    </span>
  );
  const res = s?.stored?.result;

  return (
    <div className="col">
      <h2>{tx("cross")}</h2>
      <p className="small muted">{tx("crossIntro")}</p>
      <div className="card col">
        <div className="row small">
          <label>
            <input type="radio" checked={mode === "tag"} onChange={() => setMode("tag")} /> {tx("byTag")}
          </label>
          <label>
            <input type="radio" checked={mode === "pick"} onChange={() => setMode("pick")} /> {tx("sumSel")}
          </label>
        </div>
        {mode === "tag" ? (
          <select value={tag} onChange={(e) => setTag(e.target.value)}>
            <option value="">{tx("pickTag")}</option>
            {(s?.tags ?? []).map((g) => (
              <option key={g}>{g}</option>
            ))}
          </select>
        ) : (
          <div className="col" style={{ maxHeight: 200, overflow: "auto" }}>
            {meetings.map((m) => (
              <label key={m.id} className="small">
                <input
                  type="checkbox"
                  checked={ids.includes(m.id)}
                  onChange={(e) => setIds(e.target.checked ? [...ids, m.id] : ids.filter((y) => y !== m.id))}
                />{" "}
                {m.title} <span className="muted">{new Date(m.started_at).toLocaleDateString()}</span>
              </label>
            ))}
          </div>
        )}
        {s?.members && (
          <div className="small">
            <strong>{tx("members")}:</strong>{" "}
            {s.members.map((m) => (
              <span key={m.id} className={m.used ? "" : "muted"} title={m.used ? "" : tx("noAi")}>
                {m.title}
                {m.used ? "" : ` (${tx("noAi")})`}；
              </span>
            ))}
          </div>
        )}
        <div className="row">
          <button className="primary" disabled={used < 2 || !s?.has_key || s?.progress?.running} onClick={run}>
            {tx("runCross")}
          </button>
          {s?.estimate && <span className="small muted">{estText(s.estimate, tx)}</span>}
          {s?.members && used < 2 && <span className="small muted">{tx("needTwo")}</span>}
          {s?.members && !s.has_key && <span className="small muted">{tx("aiNoKey")}</span>}
        </div>
        {s?.progress?.running && <span className="small muted">{tx("aiRunning")}</span>}
        {s?.progress?.error && <div className="err">{s.progress.error}</div>}
        {err && <div className="err">{err}</div>}
      </div>

      {res && (
        <>
          {s?.stale && <div className="warn">{tx("crossStale")}</div>}
          <div className="card">
            <h3>{tx("overview")}</h3>
            <p>{res.overview}</p>
          </div>
          {res.timeline.length > 0 && (
            <div className="card">
              <h3>{tx("timeline")}</h3>
              {res.timeline.map((t, i) => (
                <div key={i} className="col" style={{ marginBottom: 6 }}>
                  <strong>
                    {t.date} ·{" "}
                    <button className="link" onClick={() => onOpen(t.meeting_id)}>
                      {t.title}
                    </button>
                  </strong>
                  <ul>
                    {t.progress.map((p, j) => (
                      <li key={j}>{p}</li>
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          )}
          {res.decisions.length > 0 && (
            <div className="card">
              <h3>{tx("sec_decisions")}</h3>
              <ul>
                {res.decisions.map((d, i) => (
                  <li key={i}>
                    {d.text}
                    {refs(d.refs)}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {res.actions.length > 0 && (
            <div className="card">
              <h3>{tx("actionTrack")}</h3>
              <table>
                <tbody>
                  {res.actions.map((a, i) => (
                    <tr key={i}>
                      <td>
                        <span className={`badge ${a.status === "open" ? "warn" : ""}`}>{tx(`st_${a.status || "open"}`)}</span>
                      </td>
                      <td>
                        {a.task}
                        {refs([...a.refs, ...a.done_refs])}
                      </td>
                      <td className="small">{a.owner}</td>
                      <td className="small">{a.due}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {res.open_questions.length > 0 && (
            <div className="card">
              <h3>{tx("sec_open_questions")}</h3>
              <ul>
                {res.open_questions.map((q, i) => (
                  <li key={i}>
                    {q.text}
                    {refs(q.refs)}
                  </li>
                ))}
              </ul>
            </div>
          )}
          <span className="small muted">
            {s?.stored?.model} · {new Date(s!.stored!.created_at).toLocaleString()}
          </span>
        </>
      )}
    </div>
  );
}
