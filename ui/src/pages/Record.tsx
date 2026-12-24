import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, AppInfo, CloudPolicy, Domain, fmtTs, Segment, TrackKind } from "../api";
import { AiTemplate, x } from "../api2";
import { v } from "../api3";
import { useLang, useT } from "../i18n";
import { useTx } from "../strings";
import Meter from "../components/Meter";
import SelfCheck, { checkAdvice } from "../components/SelfCheck";

type RecEvent =
  | { type: "level"; track: TrackKind; db: number }
  | { type: "segment"; segment: Segment; experimental: boolean; suggest_pack: string | null }
  | { type: "capture"; event: { kind: string; track: string; device?: string; message?: string } }
  | { type: "track_silent"; track: TrackKind; silent: boolean }
  | { type: "echo_warning" }
  | { type: "asr_error"; message: string }
  | { type: "asr_backlog"; track: TrackKind; pending: number };

const LOCK_LANGS = ["", "zh", "ja", "en", "ko", "yue", "hi", "id", "vi", "fil", "th", "ms", "ur", "bn", "ta", "te", "mr", "gu", "kn"];

export default function RecordPage({
  info,
  onInfoChange,
  onFinished,
}: {
  info: AppInfo | null;
  onInfoChange: () => void;
  onFinished: (meetingId: string) => void;
}) {
  const t = useT();
  const tx = useTx();
  const lang = useLang();
  const [title, setTitle] = useState("");
  const [domains, setDomains] = useState<Domain[]>([]);
  const [templates, setTemplates] = useState<AiTemplate[]>([]);
  const [liveCaps, setLiveCaps] = useState(false);
  const [liveLang, setLiveLang] = useState("");
  const [targets, setTargets] = useState<{ code: string; name: string }[]>([]);
  const [tl, setTl] = useState<Record<number, { text: string; error: string | null }>>({});
  const [domain, setDomain] = useState<string>("");
  const [template, setTemplate] = useState<string>("");
  const [policy, setPolicy] = useState<CloudPolicy>("local_only");
  const [locked, setLocked] = useState("");
  const [recording, setRecording] = useState<AppInfo["recording"]>(null);
  const [levels, setLevels] = useState<Record<TrackKind, number>>({ mic: -90, system: -90 });
  const [lines, setLines] = useState<(Segment & { experimental?: boolean })[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [silent, setSilent] = useState<Record<TrackKind, boolean>>({ mic: false, system: false });
  const [checkOpen, setCheckOpen] = useState(false);
  const [advice, setAdvice] = useState<"first" | "changed" | null>(null);
  const [consentOpen, setConsentOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const bottom = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.listDomains().then(setDomains);
    x.aiTemplates().then((r) => setTemplates(r.templates));
    x.tlTargets().then(setTargets, () => {});
    api.getSetting("live_lang").then((l) => l && setLiveLang(l));
    api.getSetting("default_cloud_policy").then((p) => p && setPolicy(p as CloudPolicy));
    api.getSetting("default_domain").then((d) => d && setDomain(d));
    api.getSetting("default_template").then((d) => d && setTemplate(d));
  }, []);

  useEffect(() => setRecording(info?.recording ?? null), [info]);

  // T6: translations of live captions arrive after the sentence itself.
  useEffect(() => {
    const un = listen<{ meeting_id: string; segment_id: number; text: string; error: string | null }>("caption", (e) =>
      setTl((m) => ({ ...m, [e.payload.segment_id]: { text: e.payload.text, error: e.payload.error } })),
    );
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Timer.
  useEffect(() => {
    if (!recording) return;
    const h = setInterval(() => api.recordingStatus().then(setRecording), 500);
    return () => clearInterval(h);
  }, [recording?.meeting_id]);

  useEffect(() => {
    const un = listen<RecEvent>("rec", (e) => {
      const ev = e.payload;
      switch (ev.type) {
        case "level":
          setLevels((l) => ({ ...l, [ev.track]: ev.db }));
          break;
        case "segment":
          setLines((ls) => [...ls, { ...ev.segment, experimental: ev.experimental }].slice(-500));
          if (ev.suggest_pack) addWarning(`${t("suggest_pack")}${ev.suggest_pack}`);
          break;
        case "track_silent":
          setSilent((s) => ({ ...s, [ev.track]: ev.silent }));
          break;
        case "echo_warning":
          addWarning(t("echo_warning"));
          break;
        case "capture":
          addWarning(`${ev.event.track}: ${ev.event.device ?? ev.event.message ?? ev.event.kind}`);
          break;
        case "asr_error":
          addWarning(ev.message);
          break;
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [lang]);

  // C1: suggest the audio check on first use and after a device change.
  const idle = !recording && !checkOpen;
  useEffect(() => {
    if (!idle) return;
    const look = () => checkAdvice().then(setAdvice, () => {});
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [idle]);

  // Global shortcut / tray.
  useEffect(() => {
    const un = listen("toggle-recording", () => {
      if (recording) stop();
      else requestStart();
    });
    return () => {
      un.then((f) => f());
    };
  }, [recording, title, domain, template, policy, locked]);

  // Braces matter: newer Chromium returns a Promise from scrollIntoView, and
  // React would call a returned value as the cleanup function and crash.
  useEffect(() => {
    bottom.current?.scrollIntoView({ block: "end" });
  }, [lines.length]);

  const addWarning = (w: string) => setWarnings((ws) => (ws.includes(w) ? ws : [...ws, w]));

  const requestStart = async () => {
    setCheckOpen(false);
    // F-04: consent reminder, mandatory on first use.
    const hide = await api.getSetting("hide_consent_notice");
    if (hide === "1") start();
    else setConsentOpen(true);
  };

  const start = async () => {
    setConsentOpen(false);
    setError(null);
    setWarnings([]);
    setLines([]);
    setSilent({ mic: false, system: false });
    setTl({});
    setBusy(true);
    try {
      const r = await api.startRecording({
        title,
        domain_id: domain || null,
        template_id: template || null,
        cloud_policy: policy,
        locked_lang: locked || null,
        live_captions: liveCaps,
        live_lang: liveCaps && policy === "allow_cloud" && liveLang ? liveLang : null,
      });
      if (liveLang) api.setSetting("live_lang", liveLang);
      if (r.system_error) addWarning(`${t("system_error")}${r.system_error}`);
      if (r.mic_error) addWarning(`${t("mic")}: ${r.mic_error}`);
      setRecording(await api.recordingStatus());
      onInfoChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    setBusy(true);
    try {
      const id = await api.stopRecording();
      setRecording(null);
      onInfoChange();
      onFinished(id);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const domainName = (d: Domain) => (lang === "ja" ? d.name_ja : d.name_zh);

  return (
    <div className="col">
      {info && !info.asr_ready && <div className="warn">{t("no_model")}</div>}
      {info && !info.os_supported && info.platform === "macos" && <div className="warn">{t("unsupported_os")}</div>}

      <div className="card col">
        <div className="row">
          <input
            aria-label={t("title")}
            placeholder={t("title")}
            value={title}
            disabled={!!recording}
            onChange={(e) => setTitle(e.target.value)}
            style={{ flex: 1, minWidth: 240 }}
          />
        </div>
        <div className="row">
          <label className="field">
            {t("domain")}
            <select value={domain} disabled={!!recording} onChange={(e) => setDomain(e.target.value)}>
              <option value="">{t("none")}</option>
              {domains.map((d) => (
                <option key={d.id} value={d.id}>
                  {domainName(d)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            {t("template")}
            <select value={template} disabled={!!recording} onChange={(e) => setTemplate(e.target.value)}>
              <option value="">{t("none")}</option>
              {templates.map((tp) => (
                <option key={tp.id} value={tp.id}>
                  {tp.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            {t("lock_lang")}
            <select value={locked} disabled={!!recording} onChange={(e) => setLocked(e.target.value)}>
              {LOCK_LANGS.map((l) => (
                <option key={l} value={l}>
                  {l || t("auto")}
                </option>
              ))}
            </select>
          </label>
          <fieldset className="row" style={{ border: "none", padding: 0 }} disabled={!!recording}>
            <legend className="small muted">{t("cloud_hint")}</legend>
            <label>
              <input type="radio" checked={policy === "local_only"} onChange={() => setPolicy("local_only")} /> {t("local_only")}
            </label>
            <label>
              <input type="radio" checked={policy === "allow_cloud"} onChange={() => setPolicy("allow_cloud")} /> {t("allow_cloud")}
            </label>
          </fieldset>
        </div>
        <fieldset className="row small" style={{ border: "none", padding: 0 }} disabled={!!recording}>
          <label>
            <input type="checkbox" checked={liveCaps} onChange={(e) => setLiveCaps(e.target.checked)} /> {tx("liveCapsDesk")}
          </label>
          {liveCaps && (
            <label className="row">
              {tx("liveTlTo")}
              <select value={policy === "allow_cloud" ? liveLang : ""} disabled={policy !== "allow_cloud"} onChange={(e) => setLiveLang(e.target.value)}>
                <option value="">{tx("liveTlNone")}</option>
                {targets.map((g) => (
                  <option key={g.code} value={g.code}>
                    {g.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          {liveCaps && policy !== "allow_cloud" && <span className="muted">{tx("liveLocalDesk")}</span>}
        </fieldset>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <div className="row">
            {!recording ? (
              <button className="primary" disabled={busy || !info?.asr_ready} onClick={requestStart}>
                ● {t("start")}
              </button>
            ) : (
              <>
                {recording.paused ? (
                  <button onClick={() => api.resumeRecording().then(() => api.recordingStatus().then(setRecording))}>
                    {t("resume")}
                  </button>
                ) : (
                  <button onClick={() => api.pauseRecording().then(() => api.recordingStatus().then(setRecording))}>
                    {t("pause")}
                  </button>
                )}
                <button className="danger" disabled={busy} onClick={stop}>
                  ■ {t("stop")}
                </button>
              </>
            )}
            {!recording && (
              <button disabled={busy} onClick={() => setCheckOpen(true)}>
                {tx("scOpen")}
              </button>
            )}
            {recording && <button onClick={() => v.overlayOpen().catch((e) => setError(String(e)))}>{tx("overlayOpen")}</button>}
            <span className="small muted">⌘/Ctrl + Shift + R</span>
          </div>
          <div className="row">
            <span className="timer" aria-live="off">{fmtTs(recording?.elapsed_ms ?? 0)}</span>
          </div>
        </div>
        <div className="row">
          <Meter label={t("mic")} db={recording ? levels.mic : -90} />
          <Meter label={t("system")} db={recording ? levels.system : -90} />
        </div>
        {idle && advice && <div className="small muted">{tx(`scAdvice_${advice}`)}</div>}
        {recording?.missing.map((k) => (
          <div key={k} className="warn" role="status">
            {tx(`scMissing_${k}`)}
          </div>
        ))}
        {recording &&
          (["mic", "system"] as const).map(
            (k) =>
              silent[k] && (
                <div key={k} className="warn" role="status">
                  {tx(`scSilent_${k}`)}
                </div>
              ),
          )}
        {error && <div className="err">{error}</div>}
        {warnings.map((w) => (
          <div key={w} className="warn" role="status">
            {w}
          </div>
        ))}
      </div>

      <div className="card">
        <div className="transcript" aria-live="polite">
          {lines.map((s) => (
            <div key={s.id} className="line">
              <span className="muted small">{fmtTs(s.start_ms)}</span>
              <span className={`who-${s.track_kind}`}>{s.track_kind === "mic" ? t("me") : t("them")}</span>
              <span className="small muted" title={s.experimental ? t("experimental_lang") : s.asr_engine}>
                {s.lang}
                {s.experimental ? "*" : ""}
              </span>
              <span className="col" style={{ gap: 2 }}>
                <span>{s.text_final}</span>
                {tl[s.id] && <span className={tl[s.id].error ? "err small" : "muted"}>{tl[s.id].error ?? tl[s.id].text}</span>}
              </span>
            </div>
          ))}
          <div ref={bottom} />
        </div>
      </div>

      {checkOpen && <SelfCheck platform={info?.platform ?? ""} canStart={!!info?.asr_ready} onStart={requestStart} onClose={() => setCheckOpen(false)} />}
      {consentOpen && <ConsentModal onCancel={() => setConsentOpen(false)} onContinue={start} />}
    </div>
  );
}

function ConsentModal({ onCancel, onContinue }: { onCancel: () => void; onContinue: () => void }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const [hide, setHide] = useState(false);
  return (
    <div className="modal-bg" role="dialog" aria-modal="true" aria-labelledby="consent-title">
      <div className="modal col">
        <h3 id="consent-title">{t("consent_title")}</h3>
        <p>{t("consent_body")}</p>
        <pre>{t("consent_script")}</pre>
        <div className="row">
          <button
            onClick={() =>
              navigator.clipboard.writeText(t("consent_script")).then(() => {
                setCopied(true);
              })
            }
          >
            {copied ? t("copied") : t("copy")}
          </button>
          <label className="small">
            <input type="checkbox" checked={hide} onChange={(e) => setHide(e.target.checked)} /> {t("dont_show")}
          </label>
        </div>
        <div className="row">
          <button
            className="primary"
            autoFocus
            onClick={async () => {
              if (hide) await api.setSetting("hide_consent_notice", "1");
              onContinue();
            }}
          >
            {t("continue")}
          </button>
          <button onClick={onCancel}>{t("cancel")}</button>
        </div>
      </div>
    </div>
  );
}
