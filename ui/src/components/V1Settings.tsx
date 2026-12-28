// Settings cards of v0.3.0 (PRD 5.13): sending minutes, local model, known voices, audio cleanup.
import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { fmtBytes } from "../api2";
import { Channel, CHANNELS, LocalModels, Mail, PushTarget, v } from "../api3";
import { useTx } from "../strings";
import { pct, useDownloads } from "./useDownloads";

const EMPTY_MAIL: Mail = { host: "", port: 465, user: "", from: "", to: "", attach_pdf: false };

export function PushSettings() {
  const tx = useTx();
  const [targets, setTargets] = useState<Record<Channel, PushTarget | null> | null>(null);
  const [channel, setChannel] = useState<Channel>("feishu");
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [secret, setSecret] = useState("");
  const [mail, setMail] = useState<Mail>(EMPTY_MAIL);
  const [msg, setMsg] = useState<string | null>(null);
  const load = () => v.pushTargets().then(setTargets);
  useEffect(() => {
    load();
  }, []);
  const cur = targets?.[channel] ?? null;
  useEffect(() => {
    setName(cur?.name ?? "");
    setMail(cur?.mail ?? EMPTY_MAIL);
    setUrl("");
    setSecret("");
  }, [channel, cur]);
  if (!targets) return null;

  const done = (p: Promise<void>) =>
    p.then(
      () => {
        setMsg(tx("pushSet"));
        load();
      },
      (e) => setMsg(String(e)),
    );
  const text = (key: "host" | "user" | "from" | "to", label: string, width?: number) => (
    <label className="field" style={width ? { width } : { flex: 1 }}>
      {tx(label)}
      <input value={mail[key]} onChange={(e) => setMail({ ...mail, [key]: e.target.value })} />
    </label>
  );
  return (
    <div className="card col">
      <h3>{tx("pushSettings")}</h3>
      <span className="small muted">{tx("pushIntro")}</span>
      <div className="row">
        {CHANNELS.map((c) => (
          <button
            key={c}
            className={channel === c ? "primary" : ""}
            onClick={() => {
              setChannel(c);
              setMsg(null);
            }}
          >
            {tx(`ch_${c}`)}
            {targets[c] && " ✓"}
          </button>
        ))}
      </div>
      {channel === "email" ? (
        <>
          <div className="row">
            {text("host", "mailHost")}
            <label className="field" style={{ width: 90 }}>
              {tx("mailPort")}
              <input type="number" value={mail.port} onChange={(e) => setMail({ ...mail, port: Number(e.target.value) || 0 })} />
            </label>
            {text("user", "mailUser")}
            <label className="field" style={{ flex: 1 }}>
              {tx("mailPass")}
              <input type="password" autoComplete="off" value={secret} placeholder={cur ? tx("pushKeep") : ""} onChange={(e) => setSecret(e.target.value)} />
            </label>
          </div>
          <div className="row">
            {text("from", "mailFrom")}
            {text("to", "mailTo")}
          </div>
          <label className="small">
            <input type="checkbox" checked={mail.attach_pdf} onChange={(e) => setMail({ ...mail, attach_pdf: e.target.checked })} /> {tx("mailPdf")}
          </label>
        </>
      ) : (
        <div className="row">
          <label className="field" style={{ width: 180 }}>
            {tx("pushName")}
            <input value={name} onChange={(e) => setName(e.target.value)} />
          </label>
          <label className="field" style={{ flex: 2 }}>
            {tx("pushUrl")}
            <input type="password" autoComplete="off" value={url} placeholder={cur ? tx("pushKeep") : "https://"} onChange={(e) => setUrl(e.target.value)} />
          </label>
          {channel !== "slack" && (
            <label className="field" style={{ flex: 1 }}>
              {tx("pushSecret")}
              <input
                type="password"
                autoComplete="off"
                value={secret}
                placeholder={cur?.signed ? tx("pushKeep") : ""}
                disabled={!!cur && !url}
                onChange={(e) => setSecret(e.target.value)}
              />
            </label>
          )}
        </div>
      )}
      <div className="row">
        <button className="primary" onClick={() => done(channel === "email" ? v.pushSaveMail(mail, secret) : v.pushSaveWebhook(channel, name, url, secret))}>
          {tx("save")}
        </button>
        {cur && (
          <button className="danger" onClick={() => v.pushRemove(channel).then(load).then(() => setMsg(null))}>
            {tx("remove")}
          </button>
        )}
        {msg && (
          <span className="small" role="status">
            {msg}
          </span>
        )}
      </div>
    </div>
  );
}

export function LocalModelCard() {
  const tx = useTx();
  const [st, setSt] = useState<LocalModels | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const dl = useDownloads();
  const load = () => v.localModels().then(setSt);
  useEffect(() => {
    load();
  }, []);
  if (!st) return null;
  const install = async (id: string) => {
    setBusy(id);
    setError(null);
    try {
      await v.localInstall(id);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
      load();
    }
  };
  return (
    <div className="card col">
      <h3>{tx("localTitle")}</h3>
      <span className="small muted">{tx("localIntro")}</span>
      {!st.supported && <div className="warn">{tx("localUnsupported")}</div>}
      {error && <div className="err">{error}</div>}
      {st.supported &&
        st.models.map((m, i) => {
          const prog = dl[m.id];
          return (
            <div key={m.id} className="row small">
              <strong style={{ width: 110 }}>{m.id}</strong>
              <span className="muted" style={{ flex: 1 }}>
                {i === 0 ? tx("localBest") : tx("localSmall")}
              </span>
              {m.installed ? (
                <>
                  <span className="badge">{tx("installed")}</span>
                  <button className="danger" onClick={() => v.localRemove(m.id).then(load, (e) => setError(String(e)))}>
                    {tx("remove")}
                  </button>
                </>
              ) : busy === m.id ? (
                <div className="row" style={{ width: 200 }}>
                  <div className="bar" style={{ flex: 1 }}>
                    <div style={{ width: `${pct(prog)}%` }} />
                  </div>
                  <span className="muted">{pct(prog)}%</span>
                </div>
              ) : (
                <button disabled={!!busy} onClick={() => install(m.id)}>
                  {tx("install")} ({m.size_mb >= 1000 ? `${(m.size_mb / 1000).toFixed(1)} GB` : `${m.size_mb} MB`})
                </button>
              )}
            </div>
          );
        })}
      {st.supported && (
        <>
          <span className="small muted">{tx("localFree", { n: (st.free_mb / 1024).toFixed(1) })}</span>
          <label className="small">
            <input type="checkbox" checked={st.enabled} onChange={(e) => api.setSetting("local_llm", e.target.checked ? "1" : "0").then(load)} />{" "}
            {tx("localEnabled")}
          </label>
        </>
      )}
    </div>
  );
}

export function VoicesCard() {
  const tx = useTx();
  const [d, setD] = useState<Awaited<ReturnType<typeof v.voices>> | null>(null);
  const load = () => v.voices().then(setD);
  useEffect(() => {
    load();
  }, []);
  if (!d) return null;
  const del = async (id: string | null) => {
    if (await ask(tx("voicesDelConfirm"), { kind: "warning" })) v.voicesDelete(id).then(load);
  };
  return (
    <div className="card col">
      <h3>{tx("voicesTitle")}</h3>
      <span className="small muted">{tx("voicesIntro")}</span>
      {!d.models && <div className="warn">{tx("voicesNeedModels")}</div>}
      <label className="small">
        <input type="checkbox" checked={d.enabled} onChange={(e) => api.setSetting("voice_id", e.target.checked ? "1" : "0").then(load)} /> {tx("voicesOn")}
      </label>
      {d.voices.length === 0 && <span className="small muted">{tx("voicesNone")}</span>}
      {d.voices.map((p) => (
        <div key={p.id} className="row small">
          <strong style={{ width: 160 }}>{p.name}</strong>
          <span className="muted" style={{ flex: 1 }}>
            {new Date(p.created_at).toLocaleDateString()}
          </span>
          <button className="danger" aria-label={`${tx("remove")} ${p.name}`} onClick={() => del(p.id)}>
            {tx("remove")}
          </button>
        </div>
      ))}
      {d.voices.length > 0 && (
        <div className="row">
          <button className="danger" onClick={() => del(null)}>
            {tx("voicesDelAll")}
          </button>
        </div>
      )}
    </div>
  );
}

export function CleanupCard() {
  const tx = useTx();
  const [on, setOn] = useState<number | null>(null);
  const [days, setDays] = useState(90);
  const [log, setLog] = useState<Awaited<ReturnType<typeof v.cleanupLog>> | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = () =>
    api.getSetting("audio_keep_days").then((s) => {
      const n = Number(s) || null;
      setOn(n);
      if (n) setDays(n);
    });
  useEffect(() => {
    load();
  }, []);
  const apply = async () => {
    setError(null);
    try {
      const p = await v.cleanupPreview(days);
      const q = p.meetings ? tx("cleanConfirm", { n: p.meetings, d: days, s: fmtBytes(p.bytes) }) : tx("cleanConfirm0", { d: days });
      if (!(await ask(q, { kind: "warning" }))) return;
      await v.cleanupSet(days);
      await load();
      if (log) setLog(await v.cleanupLog());
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <div className="card col">
      <h3>{tx("cleanTitle")}</h3>
      <span className="small muted">{tx("cleanIntro")}</span>
      {on && <span className="badge" style={{ alignSelf: "flex-start" }}>{tx("cleanActive", { d: on })}</span>}
      <div className="row">
        <label className="row small">
          {tx("cleanKeep")}
          <input type="number" min={1} max={3650} value={days} style={{ width: 80 }} onChange={(e) => setDays(Number(e.target.value))} />
        </label>
        <button disabled={!days || days < 1 || days === on} onClick={apply}>
          {on ? tx("cleanApply") : tx("cleanOn")}
        </button>
        {on && <button onClick={() => v.cleanupSet(null).then(load)}>{tx("cleanOff")}</button>}
        <button onClick={() => (log ? setLog(null) : v.cleanupLog().then(setLog))}>{tx("cleanLog")}</button>
      </div>
      {error && <div className="err">{error}</div>}
      {log && (
        <div className="col small">
          {log.length === 0 && <span className="muted">{tx("cleanLogNone")}</span>}
          {log.map((l, i) => (
            <div key={i} className="row">
              <span className="muted">{new Date(l.created_at).toLocaleString()}</span>
              <span style={{ flex: 1 }}>{l.title}</span>
              <span>{fmtBytes(l.bytes)}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
