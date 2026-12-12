import { useState } from "react";
import { api, AppInfo } from "../api";
import { Lang, LangContext, useT } from "../i18n";
import { useContext } from "react";
import { pct, useDownloads } from "./useDownloads";

/** First run: data-flow notice (product PRD 7), region, core model download. */
export default function Onboarding({ info, onDone }: { info: AppInfo; onDone: () => void }) {
  const t = useT();
  const { lang, setLang } = useContext(LangContext);
  const [region, setRegion] = useState(lang === "ja" ? "jp" : "cn");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const dl = useDownloads();
  const core = dl["core"];

  const download = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.setSetting("region", region);
      await api.installLangpack("core");
      onDone();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-bg" role="dialog" aria-modal="true" aria-labelledby="ob-title">
      <div className="modal col">
        <h2 id="ob-title">{t("setup_title")}</h2>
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
            <select value={region} onChange={(e) => setRegion(e.target.value)}>
              <option value="cn">{t("region_cn")}</option>
              <option value="jp">{t("region_jp")}</option>
            </select>
          </label>
        </div>
        <p>{t("setup_dataflow")}</p>
        {!info.os_supported && info.platform === "macos" && <div className="warn">{t("unsupported_os")}</div>}
        {info.asr_ready ? (
          <button className="primary" onClick={() => api.setSetting("region", region).then(onDone)}>
            {t("continue")}
          </button>
        ) : (
          <>
            <p className="muted">{t("setup_model")}</p>
            {core && core.stage !== "done" && (
              <div className="col">
                <div className="bar"><div style={{ width: `${pct(core)}%` }} /></div>
                <span className="small muted">{core.stage} {pct(core)}%</span>
              </div>
            )}
            {error && <div className="err">{error}</div>}
            <div className="row">
              <button className="primary" disabled={busy} onClick={download}>
                {t("download_core")}
              </button>
              <button disabled={busy} onClick={() => api.setSetting("region", region).then(onDone)}>
                {t("cancel")}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
