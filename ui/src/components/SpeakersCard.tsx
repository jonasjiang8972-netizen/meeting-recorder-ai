// Speakers of a meeting: rename and correct the male/female label (PRD 5.11 D1).
import { useEffect, useState } from "react";
import { fmtTs } from "../api";
import { Speaker, x } from "../api2";
import { useTx } from "../strings";

export default function SpeakersCard({ id, version, onChanged }: { id: string; version: number; onChanged: () => void }) {
  const tx = useTx();
  const [list, setList] = useState<Speaker[]>([]);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    x.speakers(id).then(setList, () => setList([]));
  }, [id, version]);
  if (!list.length) return null;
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
              const v = e.target.value.trim();
              if (v && v !== s.name)
                x.speakerRename(id, s.name, v).then(onChanged, (er) => {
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
        </div>
      ))}
      <span className="small muted">{tx("genderNote")}</span>
      {err && <div className="err">{err}</div>}
    </div>
  );
}
