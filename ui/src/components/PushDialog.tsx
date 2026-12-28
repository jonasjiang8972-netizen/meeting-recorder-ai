// Send minutes to a group bot or mailbox: preview, confirm, history (PRD 5.13 V4).
import { useCallback, useEffect, useState } from "react";
import { Channel, CHANNELS, PushLog, PushTarget, v } from "../api3";
import { useTx } from "../strings";

export default function PushDialog({ id, localOnly, onClose }: { id: string; localOnly: boolean; onClose: () => void }) {
  const tx = useTx();
  const [targets, setTargets] = useState<Record<Channel, PushTarget | null> | null>(null);
  const [channel, setChannel] = useState<Channel | null>(null);
  const [preview, setPreview] = useState<{ title: string; parts: string[]; text: string } | null>(null);
  const [log, setLog] = useState<PushLog[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const loadLog = useCallback(() => v.pushHistory(id).then(setLog, () => {}), [id]);
  useEffect(() => {
    v.pushTargets().then((r) => {
      setTargets(r);
      setChannel(CHANNELS.find((c) => r[c]) ?? null);
    });
    if (!localOnly) v.pushPreview(id).then(setPreview, (e) => setMsg({ ok: false, text: String(e) }));
    loadLog();
  }, [id, localOnly, loadLog]);

  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    setMsg(null);
    try {
      await f();
      setMsg({ ok: true, text: tx("pushOk") });
    } catch (e) {
      const s = String(e);
      if (s.startsWith("changed:")) {
        v.pushPreview(id).then(setPreview);
        setMsg({ ok: false, text: tx("pushChanged") });
      } else {
        setMsg({ ok: false, text: s.startsWith("local_only") ? tx("pushLocal") : `${tx("pushFailed")}: ${s}` });
      }
    } finally {
      setBusy(false);
      loadLog();
    }
  };

  const ready = CHANNELS.filter((c) => targets?.[c]);
  const label = (c: Channel) => tx(`ch_${c}`) + (targets?.[c]?.name ? ` · ${targets[c]!.name}` : "");
  return (
    <div className="modal-bg" role="dialog" aria-modal="true" aria-labelledby="push-title">
      <div className="modal col">
        <h3 id="push-title">{tx("pushTitle")}</h3>
        {localOnly ? (
          <div className="warn">{tx("pushLocal")}</div>
        ) : targets && !ready.length ? (
          <div className="warn">{tx("pushNoTarget")}</div>
        ) : (
          preview &&
          channel && (
            <>
              <label className="field">
                {tx("pushTo")}
                <select value={channel} disabled={busy} onChange={(e) => setChannel(e.target.value as Channel)}>
                  {ready.map((c) => (
                    <option key={c} value={c}>
                      {label(c)}
                    </option>
                  ))}
                </select>
              </label>
              <span className="small muted">{tx("pushWarn")}</span>
              <div className="card" style={{ maxHeight: 280, overflow: "auto", margin: 0 }}>
                <strong>{preview.title}</strong>
                <pre style={{ whiteSpace: "pre-wrap" }}>{preview.text}</pre>
              </div>
              {preview.parts.length > 1 && channel !== "email" && <span className="small">{tx("pushParts", { n: preview.parts.length })}</span>}
              {channel === "email" && targets?.email?.mail?.attach_pdf && <span className="small">{tx("mailPdf")}</span>}
            </>
          )
        )}
        {msg && (
          <div className={msg.ok ? "small" : "err"} role="status">
            {msg.text}
          </div>
        )}
        <div className="row">
          {!localOnly && preview && channel && (
            <button className="primary" disabled={busy} onClick={() => run(() => v.pushSend(id, channel, preview.parts))}>
              {busy ? tx("pushSending") : tx("pushSend")}
            </button>
          )}
          <button onClick={onClose}>{tx("overlayClose")}</button>
        </div>
        {log.length > 0 && (
          <div className="col small">
            <strong>{tx("pushHistory")}</strong>
            {log.map((l) => (
              <div key={l.id} className="row">
                <span className="muted">{new Date(l.created_at).toLocaleString()}</span>
                <span>{tx(`ch_${l.channel}`)}</span>
                <span className={l.status === "failed" ? "err" : ""} title={l.error}>
                  {l.status === "sent" ? tx("pushOk") : l.status === "failed" ? tx("pushFailed") : tx("pushSending")}
                </span>
                {l.attempts > 1 && <span className="muted">{tx("pushAttempts", { n: l.attempts })}</span>}
                {l.status === "failed" && !localOnly && (
                  <button disabled={busy} onClick={() => run(() => v.pushRetry(l.id))}>
                    {tx("pushRetry")}
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
