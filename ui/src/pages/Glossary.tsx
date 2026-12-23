import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, Domain, Term } from "../api";
import { v } from "../api3";
import { useLang, useT } from "../i18n";
import { useTx } from "../strings";

export default function GlossaryPage() {
  const t = useT();
  const tx = useTx();
  const [origin, setOrigin] = useState<Record<string, [string, string]>>({});
  const [learn, setLearn] = useState(true);
  const lang = useLang();
  const [domains, setDomains] = useState<Domain[]>([]);
  const [sel, setSel] = useState<string | null>(null);
  const [terms, setTerms] = useState<Term[]>([]);
  const [filter, setFilter] = useState("");
  const [draft, setDraft] = useState({ term: "", aliases: "", source_url: "" });
  const [msg, setMsg] = useState<string | null>(null);
  const [newName, setNewName] = useState("");

  const loadDomains = useCallback(
    () =>
      api.listDomains().then((ds) => {
        setDomains(ds);
        setSel((s) => s ?? ds[0]?.id ?? null);
      }),
    [],
  );
  const loadTerms = useCallback(() => {
    if (!sel) return;
    api.listTerms(sel).then(setTerms);
    v.termOrigin(sel).then(setOrigin);
  }, [sel]);

  useEffect(() => {
    loadDomains();
    api.getSetting("glossary_learn").then((s) => setLearn(s !== "0"));
  }, [loadDomains]);
  useEffect(loadTerms, [loadTerms]);

  const importFile = async () => {
    if (!sel) return;
    const path = await open({ multiple: false, filters: [{ name: "Glossary", extensions: ["txt", "csv"] }] });
    if (typeof path !== "string") return;
    const started = performance.now();
    try {
      const n = await api.importTermsFile(sel, path);
      setMsg(`+${n} (${Math.round(performance.now() - started)} ms)`);
      loadTerms();
      loadDomains();
    } catch (e) {
      setMsg(String(e));
    }
  };

  const add = async () => {
    if (!sel || !draft.term.trim()) return;
    await api.saveTerm({
      id: "",
      domain_id: sel,
      term: draft.term.trim(),
      aliases: draft.aliases.split("|").map((a) => a.trim()).filter(Boolean),
      lang: "",
      weight: 1,
      note: "",
      source: "import",
      source_url: draft.source_url.trim(),
    });
    setDraft({ term: "", aliases: "", source_url: "" });
    loadTerms();
    loadDomains();
  };

  const shown = terms.filter((x) => !filter || x.term.includes(filter) || x.aliases.some((a) => a.includes(filter)));

  return (
    <div className="row" style={{ alignItems: "flex-start" }}>
      <div className="card col" style={{ width: 220 }}>
        {domains.map((d) => (
          <button key={d.id} className={sel === d.id ? "primary" : ""} onClick={() => setSel(d.id)}>
            {lang === "ja" ? d.name_ja : d.name_zh} <span className="small">({d.count})</span>
          </button>
        ))}
        <input placeholder={t("glossary_new")} value={newName} onChange={(e) => setNewName(e.target.value)} />
        <button
          disabled={!newName.trim()}
          onClick={async () => {
            const id = await api.createDomain(newName.trim());
            setNewName("");
            await loadDomains();
            setSel(id);
          }}
        >
          + {t("glossary_new")}
        </button>
      </div>
      <div className="col" style={{ flex: 1 }}>
        <div className="card row">
          <button onClick={importFile}>{t("glossary_import")}</button>
          <span className="small muted">term, aliases(|), lang, note, source_url</span>
          {msg && <span className="small">{msg}</span>}
          <input placeholder="🔍" value={filter} onChange={(e) => setFilter(e.target.value)} style={{ marginLeft: "auto" }} />
        </div>
        <label className="small">
          <input
            type="checkbox"
            checked={learn}
            onChange={(e) => {
              setLearn(e.target.checked);
              api.setSetting("glossary_learn", e.target.checked ? "1" : "0");
            }}
          />{" "}
          {tx("learnToggle")}
        </label>
        <div className="card row">
          <input placeholder={t("term")} value={draft.term} onChange={(e) => setDraft({ ...draft, term: e.target.value })} />
          <input
            placeholder={t("aliases")}
            value={draft.aliases}
            onChange={(e) => setDraft({ ...draft, aliases: e.target.value })}
            style={{ flex: 1 }}
          />
          <input placeholder={t("source_url")} value={draft.source_url} onChange={(e) => setDraft({ ...draft, source_url: e.target.value })} />
          <button className="primary" onClick={add}>
            {t("add")}
          </button>
        </div>
        <div className="card">
          <table>
            <thead>
              <tr>
                <th>{t("term")}</th>
                <th>{t("aliases")}</th>
                <th>{t("source_url")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {shown.slice(0, 500).map((x) => (
                <tr key={x.id}>
                  <td>{x.term}</td>
                  <td className="small">{x.aliases.join(" | ")}</td>
                  <td className="small">
                    {origin[x.id] && `${tx("learnFrom")}: ${origin[x.id][1]}`}
                    {x.source_url && (
                      <a href={x.source_url} target="_blank" rel="noreferrer">
                        {new URL(x.source_url, "https://x").hostname}
                      </a>
                    )}
                  </td>
                  <td>
                    <button className="danger" aria-label={`delete ${x.term}`} onClick={() => api.deleteTerm(x.id).then(loadTerms)}>
                      ×
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
