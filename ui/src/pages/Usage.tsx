// AI usage page with model prices, auto-run and the confirm amount (PRD 5.9 U1–U5), plus templates.
import { useEffect, useState } from "react";
import { ask, save } from "@tauri-apps/plugin-dialog";
import { AiTemplate, fmtCost, fmtTok, UsageGroup, x } from "../api2";
import { useTx } from "../strings";
import { featureName } from "../components/AiPanel";

type Overview = Awaited<ReturnType<typeof x.usageOverview>>;
type Prices = Awaited<ReturnType<typeof x.aiPrices>>;

export default function UsagePage() {
  const tx = useTx();
  const [o, setO] = useState<Overview | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    x.usageOverview().then(setO);
  }, []);
  if (!o) return <p className="muted">…</p>;

  const tile = (label: string, g: UsageGroup) => (
    <div className="card col" style={{ minWidth: 180, flex: 1 }}>
      <span className="small muted">{label}</span>
      <strong style={{ fontSize: 18 }}>{fmtCost(g.cost) || "—"}</strong>
      <span className="small muted">
        {g.calls} {tx("calls")} · {fmtTok(g.tokens_in + g.tokens_out)} tokens
      </span>
    </div>
  );
  const table = (title: string, rows: UsageGroup[], name: (g: UsageGroup) => string) =>
    rows.length > 0 && (
      <div className="card">
        <h3>{title}</h3>
        <table>
          <thead>
            <tr className="small muted">
              <td></td>
              <td>{tx("calls")}</td>
              <td>{tx("tokensIn")}</td>
              <td>{tx("tokensOut")}</td>
              <td>{tx("cost")}</td>
            </tr>
          </thead>
          <tbody>
            {rows.map((g) => (
              <tr key={g.key}>
                <td>{name(g)}</td>
                <td>{g.calls}</td>
                <td>{fmtTok(g.tokens_in)}</td>
                <td>{fmtTok(g.tokens_out)}</td>
                <td>{fmtCost(g.cost)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    );

  return (
    <div className="col">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>{tx("usagePage")}</h2>
        <div className="row">
          <button
            onClick={async () => {
              const path = await save({ defaultPath: "ai-usage.csv", filters: [{ name: "csv", extensions: ["csv"] }] });
              if (path) {
                await x.usageCsv(path);
                setMsg(path);
              }
            }}
          >
            {tx("usageCsv")}
          </button>
          {msg && <span className="small muted">{msg}</span>}
        </div>
      </div>
      {o.all.calls === 0 && <p className="muted">{tx("noUsage")}</p>}
      <div className="row" style={{ alignItems: "stretch" }}>
        {tile(tx("today"), o.today)}
        {tile(tx("thisMonth"), o.month)}
        {tile(tx("allTime"), o.all)}
      </div>
      {table(tx("last30"), [...o.days].reverse(), (g) => g.label || g.key)}
      {table(tx("byFeature"), o.features, (g) => featureName(g.key, tx))}
      {table(tx("byModel"), o.models, (g) => g.key)}
      {table(tx("byMeeting"), o.meetings, (g) => o.titles[g.key] ?? g.key)}
      <PriceSettings />
      <Templates />
    </div>
  );
}

function PriceSettings() {
  const tx = useTx();
  const [p, setP] = useState<Prices | null>(null);
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    x.aiPrices().then(setP);
  }, []);
  if (!p) return null;
  const models = Array.from(new Set([p.model, ...Object.keys(p.prices)])).filter(Boolean);
  const put = (next: Prices) => {
    setP(next);
    setSaved(false);
  };
  return (
    <div className="card col">
      <h3>{tx("aiSettings")}</h3>
      <label className="small">
        <input type="checkbox" checked={p.auto} onChange={(e) => put({ ...p, auto: e.target.checked })} /> {tx("aiAuto")}
      </label>
      <h4>{tx("prices")}</h4>
      <table>
        <thead>
          <tr className="small muted">
            <td>{tx("model")}</td>
            <td>{tx("inPrice")}</td>
            <td>{tx("outPrice")}</td>
            <td>{tx("currency")}</td>
          </tr>
        </thead>
        <tbody>
          {models.map((m) => {
            const v = p.prices[m] ?? { input: 0, output: 0, currency: "CNY" };
            const set = (k: string, val: string | number) => put({ ...p, prices: { ...p.prices, [m]: { ...v, [k]: val } } });
            return (
              <tr key={m}>
                <td>{m}</td>
                <td>
                  <input type="number" min={0} step="0.01" value={v.input} onChange={(e) => set("input", Number(e.target.value))} style={{ width: 90 }} />
                </td>
                <td>
                  <input type="number" min={0} step="0.01" value={v.output} onChange={(e) => set("output", Number(e.target.value))} style={{ width: 90 }} />
                </td>
                <td>
                  <select value={v.currency} onChange={(e) => set("currency", e.target.value)}>
                    {p.currencies.map((c) => (
                      <option key={c}>{c}</option>
                    ))}
                  </select>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <span className="small muted">
        {tx("presetHint")} {p.presets.map((r) => `${r.model} $${r.input}/$${r.output}`).join(" · ")}
      </span>
      <h4>{tx("confirmOver")}</h4>
      <div className="row">
        {p.currencies.map((c) => (
          <label key={c} className="row small">
            {c}
            <input
              type="number"
              min={0}
              step="0.1"
              value={p.confirm_over[c] ?? 0}
              onChange={(e) => put({ ...p, confirm_over: { ...p.confirm_over, [c]: Number(e.target.value) } })}
              style={{ width: 80 }}
            />
          </label>
        ))}
      </div>
      <div className="row">
        <button
          className="primary"
          onClick={() =>
            x
              .aiSetPrices(
                Object.fromEntries(Object.entries(p.prices).filter(([, v]) => v.input > 0 || v.output > 0)),
                p.confirm_over,
                p.auto,
              )
              .then(() => setSaved(true))
          }
        >
          {tx("save")}
        </button>
        {saved && <span className="small muted">{tx("saved")}</span>}
      </div>
    </div>
  );
}

function Templates() {
  const tx = useTx();
  const [list, setList] = useState<AiTemplate[]>([]);
  const [all, setAll] = useState<string[]>([]);
  const [max, setMax] = useState(2000);
  const [edit, setEdit] = useState<AiTemplate | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const load = () =>
    x.aiTemplates().then((r) => {
      setList(r.templates);
      setAll(r.sections);
      setMax(r.max_instructions);
    });
  useEffect(() => {
    load();
  }, []);
  return (
    <div className="card col">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h3>{tx("manageTpl")}</h3>
        <button onClick={() => setEdit({ id: "", name: "", builtin: false, sections: ["topics", "decisions", "actions", "open_questions"], instructions: "", email_tone: "formal" })}>
          {tx("newTpl")}
        </button>
      </div>
      {list.map((t) => (
        <div key={t.id} className="row small" style={{ justifyContent: "space-between" }}>
          <span>
            <strong>{t.name}</strong> {t.builtin && <span className="badge">{tx("builtin")}</span>}{" "}
            <span className="muted">{t.sections.map((s) => tx(`sec_${s}`)).join("、")}</span>
          </span>
          {!t.builtin && (
            <span className="row">
              <button onClick={() => setEdit(t)}>{tx("edit")}</button>
              <button
                className="danger"
                onClick={async () => {
                  if (await ask(tx("confirmDel"), { kind: "warning" })) x.aiDeleteTemplate(t.id).then(load);
                }}
              >
                {tx("del")}
              </button>
            </span>
          )}
        </div>
      ))}
      {edit && (
        <div className="col" style={{ borderTop: "1px solid var(--border)", paddingTop: 8 }}>
          <input placeholder={tx("tplName")} value={edit.name} onChange={(e) => setEdit({ ...edit, name: e.target.value })} />
          <div className="row small">
            <span className="muted">{tx("tplSections")}:</span>
            {all.map((k) => (
              <label key={k}>
                <input
                  type="checkbox"
                  checked={edit.sections.includes(k)}
                  onChange={(e) => setEdit({ ...edit, sections: e.target.checked ? [...edit.sections, k] : edit.sections.filter((y) => y !== k) })}
                />{" "}
                {tx(`sec_${k}`)}
              </label>
            ))}
          </div>
          <textarea
            placeholder={tx("tplInstr")}
            maxLength={max}
            rows={4}
            value={edit.instructions}
            onChange={(e) => setEdit({ ...edit, instructions: e.target.value })}
          />
          <div className="row">
            <button
              className="primary"
              disabled={!edit.name.trim() || !edit.sections.length}
              onClick={() =>
                x.aiSaveTemplate(edit).then(
                  () => {
                    setEdit(null);
                    setErr(null);
                    load();
                  },
                  (e) => setErr(String(e)),
                )
              }
            >
              {tx("save")}
            </button>
            <button onClick={() => setEdit(null)}>{tx("cancel")}</button>
          </div>
          {err && <div className="err">{err}</div>}
        </div>
      )}
    </div>
  );
}
