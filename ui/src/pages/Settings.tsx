import { useContext, useEffect, useState } from "react";
import { api, AppInfo, Pack, ProviderConfig } from "../api";
import { Lang, LangContext, useT } from "../i18n";
import { pct, useDownloads } from "../components/useDownloads";
import { x } from "../api2";
import { useTx } from "../strings";
import UpdateCard from "../components/UpdateCard";
import { CleanupCard, LocalModelCard, PushSettings, VoicesCard } from "../components/V1Settings";

// Where to get a key and read each provider's data policy (F-30, PRD 7).
const LINKS: Record<string, { key: string; policy: string }> = {
  deepseek: { key: "https://platform.deepseek.com/api_keys", policy: "https://platform.deepseek.com/downloads/DeepSeek%20Privacy%20Policy.html" },
  gemini: { key: "https://aistudio.google.com/apikey", policy: "https://ai.google.dev/gemini-api/terms" },
  openai_compat: { key: "https://platform.openai.com/api-keys", policy: "https://openai.com/enterprise-privacy/" },
};

export default function SettingsPage({ info, onInfoChange }: { info: AppInfo | null; onInfoChange: () => void }) {
  const t = useT();
  const { lang, setLang } = useContext(LangContext);
  const [region, setRegion] = useState("cn");
  const [policy, setPolicy] = useState("local_only");
  const [redact, setRedact] = useState(true);
  const [custom, setCustom] = useState("");

  useEffect(() => {
    api.getSetting("region").then((r) => r && setRegion(r));
    api.getSetting("default_cloud_policy").then((p) => p && setPolicy(p));
    api.getSetting("redact_enabled").then((v) => setRedact(v !== "0"));
    api.getSetting("redact_custom").then((v) => setCustom(v ?? ""));
  }, []);

  return (
    <div className="col">
      <div className="card col">
        <h3>{t("settings_general")}</h3>
        <div className="row">
          <label className="field">
            {t("ui_language")}
            <select value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
              <option value="zh">简体中文</option>
              <option value="ja">日本語</option>
              <option value="en">English</option>
            </select>
          </label>
          <label className="field">
            {t("region")}
            <select
              value={region}
              onChange={(e) => {
                setRegion(e.target.value);
                api.setSetting("region", e.target.value);
              }}
            >
              <option value="cn">{t("region_cn")}</option>
              <option value="jp">{t("region_jp")}</option>
            </select>
          </label>
          <label className="field">
            {t("default_policy")}
            <select
              value={policy}
              onChange={(e) => {
                setPolicy(e.target.value);
                api.setSetting("default_cloud_policy", e.target.value);
              }}
            >
              <option value="local_only">{t("local_only")}</option>
              <option value="allow_cloud">{t("allow_cloud")}</option>
            </select>
          </label>
        </div>
        {info && (
          <span className="small muted">
            {info.platform} {info.os_version} · {info.data_dir}
          </span>
        )}
      </div>

      <UpdateCard info={info} />

      <div className="card col">
        <h3>{t("privacy")}</h3>
        <label className="row">
          <input
            type="checkbox"
            checked={redact}
            onChange={(e) => {
              setRedact(e.target.checked);
              api.setSetting("redact_enabled", e.target.checked ? "1" : "0");
            }}
          />
          {t("redact_enabled")}
        </label>
        <label className="field">
          {t("redact_custom")}
          <textarea rows={4} value={custom} onChange={(e) => setCustom(e.target.value)} onBlur={() => api.setSetting("redact_custom", custom)} />
        </label>
      </div>

      <Providers />
      <LangPacks info={info} onInfoChange={onInfoChange} />
      <LocalModelCard />
      <SpeakerModels />
      <VoicesCard />
      <PushSettings />
      <CleanupCard />
    </div>
  );
}

function Providers() {
  const t = useT();
  const [data, setData] = useState<Awaited<ReturnType<typeof api.getProviders>> | null>(null);
  const [form, setForm] = useState<ProviderConfig | null>(null);
  const [key, setKey] = useState("");
  const [result, setResult] = useState<Record<string, string>>({});

  const load = () =>
    api.getProviders().then((d) => {
      setData(d);
      setForm((f) => f ?? d.saved.find((s) => s.config.id === d.active)?.config ?? d.presets[0]);
    });
  useEffect(() => {
    load();
  }, []);
  if (!data || !form) return null;

  const pickPreset = (id: string) => {
    const saved = data.saved.find((s) => s.config.id === id)?.config;
    setForm(saved ?? data.presets.find((p) => p.id === id) ?? form);
    setKey("");
  };

  const save = async () => {
    await api.saveProvider(form, key || null);
    setKey("");
    await load();
  };

  const links = LINKS[form.id];
  return (
    <div className="card col">
      <h3>{t("providers")}</h3>
      <div className="row">
        <label className="field">
          {t("provider_preset")}
          <select value={form.id} onChange={(e) => pickPreset(e.target.value)}>
            {data.presets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        {links && (
          <span className="small">
            <a href={links.key} target="_blank" rel="noreferrer">
              {t("get_key")}
            </a>{" "}
            ·{" "}
            <a href={links.policy} target="_blank" rel="noreferrer">
              {t("data_policy")}
            </a>
          </span>
        )}
      </div>
      <div className="row">
        <label className="field" style={{ flex: 2 }}>
          {t("base_url")}
          <input value={form.base_url} onChange={(e) => setForm({ ...form, base_url: e.target.value })} />
        </label>
        <label className="field">
          {t("refine_model")}
          <input value={form.refine_model} onChange={(e) => setForm({ ...form, refine_model: e.target.value })} />
        </label>
        <label className="field">
          {t("summary_model")}
          <input value={form.summary_model} onChange={(e) => setForm({ ...form, summary_model: e.target.value })} />
        </label>
      </div>
      <div className="row">
        <label className="field" style={{ flex: 1 }}>
          {t("api_key")}
          <input
            type="password"
            autoComplete="off"
            value={key}
            placeholder={data.saved.find((s) => s.config.id === form.id)?.key_masked ?? ""}
            onChange={(e) => setKey(e.target.value)}
          />
        </label>
        <button className="primary" onClick={save}>
          {t("save")}
        </button>
      </div>
      <table>
        <tbody>
          {data.saved.map((s) => (
            <tr key={s.config.id}>
              <td>
                {s.config.name} {data.active === s.config.id && <span className="badge">{t("active")}</span>}
              </td>
              <td className="small">{s.config.base_url}</td>
              <td className="small">{s.key_masked ?? "—"}</td>
              <td className="row">
                <button
                  onClick={() =>
                    api
                      .testProvider(s.config.id)
                      .then((r) => setResult({ ...result, [s.config.id]: `✓ ${r}` }))
                      .catch((e) => setResult({ ...result, [s.config.id]: `✗ ${e}` }))
                  }
                >
                  {t("test")}
                </button>
                {data.active !== s.config.id && (
                  <button onClick={() => api.setSetting("provider_active", s.config.id).then(load)}>{t("set_active")}</button>
                )}
                <button className="danger" onClick={() => api.deleteProvider(s.config.id).then(load)}>
                  ×
                </button>
              </td>
              <td className="small">{result[s.config.id]}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function LangPacks({ info, onInfoChange }: { info: AppInfo | null; onInfoChange: () => void }) {
  const t = useT();
  const { lang } = useContext(LangContext);
  const [packs, setPacks] = useState<Pack[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const dl = useDownloads();
  const load = () => api.listLangpacks().then(setPacks);
  useEffect(() => {
    load();
  }, []);

  const install = async (id: string) => {
    setBusy(id);
    setError(null);
    try {
      await api.installLangpack(id);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
      load();
      onInfoChange();
    }
  };

  return (
    <div className="card col">
      <h3>{t("langpacks")}</h3>
      {info && (
        <span className="small">
          {t("coverage")}: {(info.coverage_verified * 100).toFixed(1)}% / {(info.coverage_supported * 100).toFixed(1)}%
        </span>
      )}
      {error && <div className="err">{error}</div>}
      <table>
        <tbody>
          {packs
            .filter((p) => p.id !== "lid")
            .map((p) => {
              const prog = dl[p.id];
              return (
                <tr key={p.id}>
                  <td style={{ width: 160 }}>
                    <strong>{p.name[lang] ?? p.name.en}</strong>
                    <div className="small muted">
                      {p.size_mb} MB {p.required && `· ${t("required")}`}
                    </div>
                  </td>
                  <td className="small">
                    {p.languages.map((l) => (
                      <span key={l.code} title={l.status === "verified" ? t("verified") : t("experimental")} style={{ marginRight: 8 }}>
                        {l.name}
                        {l.status !== "verified" && <sup>*</sup>}
                      </span>
                    ))}
                  </td>
                  <td style={{ width: 200 }}>
                    {p.installed ? (
                      <div className="row">
                        <span className="badge">{t("installed")}</span>
                        {!p.required && (
                          <button className="danger" onClick={() => api.removeLangpack(p.id).then(load).then(onInfoChange)}>
                            {t("remove")}
                          </button>
                        )}
                      </div>
                    ) : busy === p.id || (prog && prog.stage !== "done" && prog.stage !== "error") ? (
                      <div className="col">
                        <div className="bar">
                          <div style={{ width: `${pct(prog)}%` }} />
                        </div>
                        <span className="small muted">
                          {prog?.stage} {pct(prog)}%
                        </span>
                      </div>
                    ) : (
                      <button onClick={() => install(p.id)}>{t("install")}</button>
                    )}
                  </td>
                </tr>
              );
            })}
        </tbody>
      </table>
      <span className="small muted">* {t("experimental")}</span>
    </div>
  );
}

/** Speaker separation models and options (PRD 5.11 D1). */
function SpeakerModels() {
  const tx = useTx();
  const [p, setP] = useState<Awaited<ReturnType<typeof x.speakersPack>> | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const dl = useDownloads();
  const load = () => x.speakersPack().then(setP);
  useEffect(() => {
    load();
  }, []);
  if (!p) return null;
  const prog = dl["speakers"];
  const toggle = (key: string, on: boolean) => api.setSetting(key, on ? "1" : "0").then(load);
  return (
    <div className="card col">
      <h3>{tx("spkModels")}</h3>
      <span className="small muted">{tx("spkModelsIntro", { n: p.size_mb })}</span>
      {error && <div className="err">{error}</div>}
      <div className="row">
        {p.installed ? (
          <>
            <span className="badge">{tx("installed")}</span>
            <button className="danger" onClick={() => x.speakersPackRemove().then(load)}>
              {tx("remove")}
            </button>
          </>
        ) : busy ? (
          <div className="col" style={{ width: 240 }}>
            <div className="bar">
              <div style={{ width: `${pct(prog)}%` }} />
            </div>
            <span className="small muted">
              {prog?.stage} {pct(prog)}%
            </span>
          </div>
        ) : (
          <button
            onClick={async () => {
              setBusy(true);
              setError(null);
              try {
                await x.speakersPackInstall();
              } catch (e) {
                setError(String(e));
              } finally {
                setBusy(false);
                load();
              }
            }}
          >
            {tx("install")} ({p.size_mb} MB)
          </button>
        )}
      </div>
      <label className="small">
        <input type="checkbox" checked={p.enabled} onChange={(e) => toggle("diarization", e.target.checked)} /> {tx("spkEnabled")}
      </label>
      <label className="small">
        <input type="checkbox" checked={p.room_mode} onChange={(e) => toggle("room_mode", e.target.checked)} /> {tx("roomMode")}
      </label>
      <label className="small">
        <input type="checkbox" checked={p.gender_labels} onChange={(e) => toggle("gender_labels", e.target.checked)} /> {tx("genderLabels")}
      </label>
    </div>
  );
}
