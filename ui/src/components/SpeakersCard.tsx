// Speakers of a meeting: rename, voice label, merge (F-15) and remember the
// person for later meetings (F-19).
import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { fmtTs } from "../api";
import { Speaker, x } from "../api2";
import { v } from "../api3";
import { useTx } from "../strings";

export default function SpeakersCard({ id, version, onChanged }: { id: string; version: number; onChanged: () => void }) {
  const tx = useTx();
  const [list, setList] = useState<Speaker[]>([]);
  const [auto, setAuto] = useState<Record<string, number>>({});
  const [remember, setRemember] = useState<Speaker | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    x.speakers(id).then(setList, () => setList([]));
    v.voiceMatches(id).then(setAuto, () => setAuto({}));
  }, [id, version]);
  if (!list.length) return null;
  const merge = async (from: string, into: string) => {
    if (!(await ask(tx("mergeConfirm", { a: from, b: into }), { kind: "warning" }))) return;
    setErr(null);
    v.speakerMerge(id, from, into).then(onChanged, (e) => setErr(String(e)));
  };
  return (
    <div className="card col">
      <h3>{tx("speakersCard")}</h3>
      {list.map((s) => (
        <div key={s.name} className="row small">
          <input
            aria-label={tx("rename")}
            defaultValue={s.name}
            style={{ width: 140 }}
            onBlur={(e) => {
              const n = e.target.value.trim();
              if (n && n !== s.name)
                x.speakerRename(id, s.name, n).then(onChanged, (er) => {
                  setErr(String(er));
                  e.target.value = s.name;
                });
            }}
          />
          <select value={s.gender} onChange={(e) => x.speakerGender(id, s.name, e.target.value).then(onChanged)}>
            <option value="">{tx("genderUnknown")}</option>
            <option value="male">{tx("male")}</option>
            <option value="female">{tx("female")}</option>
          </select>
          <span className="muted">{fmtTs(s.talk_ms)}</span>
          {auto[s.name] !== undefined && (
            <span className="badge" title={tx("voiceAutoTip")}>
              {tx("voiceAuto")}
            </span>
          )}
          {list.length > 1 && (
            <select aria-label={`${s.name}: ${tx("mergeInto")}`} value="" onChange={(e) => e.target.value && merge(s.name, e.target.value)}>
              <option value="">{tx("mergeInto")}</option>
              {list
                .filter((o) => o.name !== s.name)
                .map((o) => (
                  <option key={o.name} value={o.name}>
                    {o.name}
                  </option>
                ))}
            </select>
          )}
          <button onClick={() => setRemember(s)}>{tx("voiceRemember")}</button>
        </div>
      ))}
      <span className="small muted">{tx("genderNote")}</span>
      {err && <div className="err">{err}</div>}
      {msg && (
        <div className="small" role="status">
          {msg}
        </div>
      )}
      {remember && (
        <Remember
          id={id}
          speaker={remember.name}
          onClose={() => setRemember(null)}
          onSaved={(n) => {
            setRemember(null);
            setMsg(tx("voiceSaved", { n }));
            onChanged();
          }}
        />
      )}
    </div>
  );
}

function Remember({ id, speaker, onClose, onSaved }: { id: string; speaker: string; onClose: () => void; onSaved: (name: string) => void }) {
  const tx = useTx();
  // "对方1" and the like are placeholders, not names.
  const [name, setName] = useState(/\d$|^(对方|相手|Them|我|自分|Me)$/.test(speaker) ? "" : speaker);
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const save = () => {
    setBusy(true);
    setErr(null);
    v.voiceRemember(id, speaker, name.trim(), consent).then(
      () => onSaved(name.trim()),
      (e) => {
        const s = String(e);
        setErr(s.startsWith("no_audio") ? tx("voiceNoAudio") : s.startsWith("too_short") ? tx("voiceTooShort") : s);
        setBusy(false);
      },
    );
  };
  return (
    <div className="modal-bg" role="dialog" aria-modal="true" aria-labelledby="remember-title">
      <div className="modal col">
        <h3 id="remember-title">
          {tx("voiceRemember")} · {speaker}
        </h3>
        <label className="field">
          {tx("voiceName")}
          <input autoFocus value={name} maxLength={40} onChange={(e) => setName(e.target.value)} />
        </label>
        <p className="small">{tx("voiceConsentNote")}</p>
        <label>
          <input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} /> {tx("voiceConsent")}
        </label>
        {err && <div className="err">{err}</div>}
        <div className="row">
          <button className="primary" disabled={!consent || !name.trim() || busy} onClick={save}>
            {tx("save")}
          </button>
          <button onClick={onClose}>{tx("cancel")}</button>
        </div>
      </div>
    </div>
  );
}
