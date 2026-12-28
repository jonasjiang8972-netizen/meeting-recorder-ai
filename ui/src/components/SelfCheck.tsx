import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api, TrackKind } from "../api";
import { useTx } from "../strings";
import Meter from "./Meter";

type Verdict = "pass" | "too_quiet" | "no_signal" | "device_unavailable" | "permission_denied" | "pending" | "unsupported";
type Phase = "starting" | "tone" | "speak" | "listen" | "done";
type Page = "sound" | "mixer" | "mic_privacy" | "system_privacy";
type Event = { id: number } & (
  | { type: "phase"; phase: Phase }
  | { type: "level"; track: TrackKind; db: number }
  | { type: "device"; track: TrackKind; name: string }
  | { type: "result"; track: TrackKind; verdict: Verdict; detail: string }
  | { type: "restart" }
  | { type: "done" }
);
type Devices = Record<TrackKind, string | null>;
type Results = Partial<Record<TrackKind, { verdict: Verdict; detail: string }>>;

const audioDevices = () => invoke<Devices>("audio_devices");
const SEEN = "selfcheck_devices";
let lastId = 0;

/** "first" or "changed" when a check should be suggested (C1), else null. */
export async function checkAdvice(): Promise<"first" | "changed" | null> {
  const seen = await api.getSetting(SEEN);
  if (!seen) return "first";
  return seen === JSON.stringify(await audioDevices()) ? null : "changed";
}

/** Which advice to show, as string keys, and which settings page helps. */
function guide(platform: string, track: TrackKind, v: Verdict): { steps: string; page: Page | null } {
  const mac = platform === "macos";
  if (v === "unsupported") return { steps: "scUnsupported", page: null };
  if (track === "mic") {
    if (v === "permission_denied") return { steps: mac ? "scMicDeniedMac" : "scMicDeniedWin", page: "mic_privacy" };
    if (v === "pending") return { steps: "scMicPending", page: null };
    return { steps: mac ? "scMicMac" : "scMicWin", page: "sound" };
  }
  if (v === "permission_denied") return { steps: "scSysDeniedMac", page: "system_privacy" };
  if (v === "pending") return { steps: "scSysPending", page: "sound" };
  return { steps: mac ? "scSysMac" : "scSysWin", page: mac ? "sound" : "mixer" };
}

/** Audio self-check (PRD 5.14). `onStart` starts recording with whatever works. */
export default function SelfCheck({ platform, canStart, onStart, onClose }: { platform: string; canStart: boolean; onStart: () => void; onClose: () => void }) {
  const tx = useTx();
  const [devices, setDevices] = useState<Devices>({ mic: null, system: null });
  const [phase, setPhase] = useState<Phase>("starting");
  const [levels, setLevels] = useState<Record<TrackKind, number>>({ mic: -90, system: -90 });
  const [results, setResults] = useState<Results>({});
  /** C6: undefined = not tried, null = listening. */
  const [meeting, setMeeting] = useState<Verdict | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const id = useRef(0);
  const inMeetingMode = useRef(false);

  const run = async (mode: "full" | "meeting_app") => {
    id.current = ++lastId;
    inMeetingMode.current = mode === "meeting_app";
    setError(null);
    setPhase("starting");
    setLevels({ mic: -90, system: -90 });
    setMeeting(mode === "full" ? undefined : null);
    if (mode === "full") setResults({});
    try {
      audioDevices().then(setDevices, () => {});
      await invoke("selfcheck_start", { id: id.current, mode });
    } catch (e) {
      setError(String(e));
      setPhase("done");
    }
  };

  useEffect(() => {
    const un = listen<Event>("selfcheck", ({ payload: e }) => {
      if (e.id !== id.current) return;
      if (e.type === "phase") setPhase(e.phase);
      else if (e.type === "level") setLevels((l) => ({ ...l, [e.track]: e.db }));
      else if (e.type === "device") setDevices((d) => ({ ...d, [e.track]: e.name }));
      else if (e.type === "result") {
        if (inMeetingMode.current) setMeeting(e.verdict);
        else setResults((r) => ({ ...r, [e.track]: { verdict: e.verdict, detail: e.detail } }));
      } else if (e.type === "restart") {
        // Another device: nothing measured so far applies to it.
        if (inMeetingMode.current) setMeeting(null);
        else setResults({});
      } else if (e.type === "done") {
        setPhase("done");
        // The devices in use now have been checked: no need to suggest it again.
        audioDevices().then((d) => {
          setDevices(d);
          api.setSetting(SEEN, JSON.stringify(d));
        }, () => {});
      }
    });
    // Only once the listener is on, or the first events would be lost.
    let open = true;
    un.then(() => {
      if (open) run("full");
    });
    return () => {
      open = false;
      un.then((f) => f());
      invoke("selfcheck_cancel");
    };
  }, []);

  const open = (page: Page) => invoke("open_sound_settings", { page }).catch((e) => setError(String(e)));
  const done = phase === "done";
  const usable = (k: TrackKind) => ["pass", "too_quiet", "pending"].includes(results[k]?.verdict ?? "");
  const allPass = results.mic?.verdict === "pass" && results.system?.verdict === "pass";
  const only = usable("mic") !== usable("system") ? (usable("mic") ? "scOnlyMic" : "scOnlySystem") : null;

  const track = (k: TrackKind) => {
    const r = results[k];
    const g = r && r.verdict !== "pass" ? guide(platform, k, r.verdict) : null;
    return (
      <section className="col check-track" key={k}>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <strong>{tx(k === "mic" ? "scMe" : "scThem")}</strong>
          <span className={`badge ${!r ? "" : r.verdict === "pass" ? "ok" : "warn"}`} role="status">
            {tx(r ? `scV_${r.verdict}` : "scChecking")}
          </span>
        </div>
        <span className="small muted">{devices[k] ?? tx("scNoDevice")}</span>
        <Meter label={tx("scLevel")} db={levels[k]} />
        {g && (
          <>
            <p className="small check-steps">{tx(g.steps)}</p>
            {r!.detail && <span className="small muted">{r!.detail}</span>}
            {g.page && platform !== "linux" && (
              <div className="row">
                <button onClick={() => open(g.page!)}>{tx(g.page.endsWith("privacy") ? "scOpenPrivacy" : "scOpenSound")}</button>
              </div>
            )}
          </>
        )}
      </section>
    );
  };

  return (
    <div className="modal-bg" role="dialog" aria-modal="true" aria-labelledby="sc-title" onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="modal col">
        <h3 id="sc-title">{tx("scTitle")}</h3>
        <p className="small muted" style={{ margin: 0 }}>{tx("scPrivacy")}</p>
        <p className="check-now" aria-live="polite">{tx(done ? (allPass ? "scAllPass" : "scSomeFail") : `scPhase_${phase}`)}</p>
        {track("mic")}
        {track("system")}

        {results.system?.verdict === "pass" && (done || inMeetingMode.current) && (
          <section className="col check-track">
            <strong>{tx("scMeetTitle")}</strong>
            <p className="small check-steps">{tx("scMeetHow")}</p>
            {meeting && (
              <p className={`small check-steps ${meeting === "pass" ? "" : "warn"}`} role="status">
                {tx(meeting === "pass" ? "scMeetOk" : "scMeetBad")}
              </p>
            )}
            <div className="row">
              <button disabled={!done} onClick={() => run("meeting_app")}>{tx(meeting === undefined ? "scMeetGo" : "scMeetAgain")}</button>
              {meeting && meeting !== "pass" && platform === "windows" && <button onClick={() => open("mixer")}>{tx("scOpenSound")}</button>}
            </div>
          </section>
        )}

        {error && <div className="err">{error}</div>}
        {done && only && <div className="warn">{tx(only)}</div>}
        <div className="row">
          <button className={allPass ? "" : "primary"} disabled={!done} onClick={() => run("full")}>{tx("scAgain")}</button>
          {done && canStart && (usable("mic") || usable("system")) && (
            <button className={allPass ? "primary" : ""} onClick={onStart}>{tx(only ? "scStartAnyway" : "scStart")}</button>
          )}
          <button autoFocus onClick={onClose}>{tx("scClose")}</button>
        </div>
      </div>
    </div>
  );
}
