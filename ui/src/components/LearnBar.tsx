// "Add A → B to the glossary?" after a manual transcript edit, with undo (F-24).
import { useEffect, useState } from "react";
import { api, Domain } from "../api";
import { Learnable, Learned, v } from "../api3";
import { useLang } from "../i18n";
import { useTx } from "../strings";

export default function LearnBar({ meetingId, item, onClose }: { meetingId: string; item: Learnable; onClose: () => void }) {
  const tx = useTx();
  const lang = useLang();
  const [from, setFrom] = useState(item.from);
  const [to, setTo] = useState(item.to);
  const [domains, setDomains] = useState<Domain[]>([]);
  const [domain, setDomain] = useState(item.domain_id ?? "");
  const [done, setDone] = useState<Learned | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    setFrom(item.from);
    setTo(item.to);
    setDomain((d) => item.domain_id ?? d);
    setDone(null);
    setErr(null);
    api.listDomains().then(setDomains);
  }, [item]);
  const fail = (e: unknown) => setErr(String(e));
  return (
    <div className="card row small" role="status" style={{ position: "sticky", top: 0, zIndex: 2 }}>
      {done ? (
        <>
          <span>{tx("learnDone", { a: from, b: to })}</span>
          <button onClick={() => v.unlearn(domain, done).then(onClose, fail)}>{tx("undo")}</button>
        </>
      ) : (
        <>
          <span>{tx("learnAsk")}</span>
          <input aria-label="A" value={from} style={{ width: 110 }} onChange={(e) => setFrom(e.target.value)} />→
          <input aria-label="B" value={to} style={{ width: 110 }} onChange={(e) => setTo(e.target.value)} />
          <select aria-label={tx("learnPick")} value={domain} onChange={(e) => setDomain(e.target.value)}>
            <option value="">{tx("learnPick")}</option>
            {domains.map((d) => (
              <option key={d.id} value={d.id}>
                {lang === "ja" ? d.name_ja : d.name_zh}
              </option>
            ))}
          </select>
          <button
            className="primary"
            disabled={!domain || !from.trim() || !to.trim()}
            onClick={() => v.learn(meetingId, domain, from, to).then(setDone, fail)}
          >
            {tx("learnAdd")}
          </button>
        </>
      )}
      <button onClick={onClose}>{done ? tx("overlayClose") : tx("dismiss")}</button>
      {err && <span className="err">{err}</span>}
    </div>
  );
}
