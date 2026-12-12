// Version and in-app update (installers for every version stay on the releases page).
import { useEffect, useState } from "react";
import { check, Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, AppInfo } from "../api";
import { useT } from "../i18n";

export const RELEASES_URL = "https://github.com/jonasjiang8972-netizen/meeting-recorder-ai-releases/releases";

type Phase =
  | { k: "idle" }
  | { k: "checking" }
  | { k: "latest" }
  | { k: "available"; update: Update }
  | { k: "downloading"; got: number; total: number }
  | { k: "ready" }
  | { k: "error"; msg: string };

export default function UpdateCard({ info }: { info: AppInfo | null }) {
  const t = useT();
  const [phase, setPhase] = useState<Phase>({ k: "idle" });
  const [auto, setAuto] = useState(true);

  async function runCheck(silent: boolean) {
    if (!silent) setPhase({ k: "checking" });
    try {
      const update = await check();
      if (update) setPhase({ k: "available", update });
      else if (!silent) setPhase({ k: "latest" });
      await api.setSetting("update_last_check", String(Date.now()));
    } catch (e) {
      if (!silent) setPhase({ k: "error", msg: String(e) });
    }
  }

  useEffect(() => {
    api.getSetting("update_auto_check").then((v) => {
      const on = v !== "0";
      setAuto(on);
      if (on) runCheck(true);
    });
  }, []);

  async function install(update: Update) {
    // Recording must not be cut off by the installer restarting the app.
    if (info?.recording) {
      setPhase({ k: "error", msg: t("update_busy") });
      return;
    }
    let got = 0;
    let total = 0;
    try {
      await update.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        if (ev.event === "Progress") got += ev.data.chunkLength;
        setPhase({ k: "downloading", got, total });
      });
      setPhase({ k: "ready" });
    } catch (e) {
      setPhase({ k: "error", msg: String(e) });
    }
  }

  return (
    <div className="card col">
      <h3>{t("update_title")}</h3>
      <div className="row">
        <span>
          {t("update_current")} <b>v{info?.version ?? "?"}</b>
        </span>
        <button disabled={phase.k === "checking" || phase.k === "downloading"} onClick={() => runCheck(false)}>
          {t("update_check")}
        </button>
        <label className="row">
          <input
            type="checkbox"
            checked={auto}
            onChange={(e) => {
              setAuto(e.target.checked);
              api.setSetting("update_auto_check", e.target.checked ? "1" : "0");
            }}
          />
          {t("update_auto")}
        </label>
      </div>
      {phase.k === "checking" && <span className="small muted">{t("update_checking")}</span>}
      {phase.k === "latest" && <span className="small">{t("update_latest")}</span>}
      {phase.k === "available" && (
        <div className="col">
          <span>
            {t("update_available")} <b>v{phase.update.version}</b>
            {phase.update.date ? ` · ${phase.update.date.slice(0, 10)}` : ""}
          </span>
          {phase.update.body && <pre className="small changelog">{phase.update.body}</pre>}
          <div className="row">
            <button className="primary" onClick={() => install(phase.update)}>
              {t("update_install")}
            </button>
          </div>
        </div>
      )}
      {phase.k === "downloading" && (
        <span className="small">
          {t("update_downloading")}{" "}
          {phase.total ? `${Math.round((phase.got / phase.total) * 100)}%` : `${(phase.got / 1e6).toFixed(1)} MB`}
        </span>
      )}
      {phase.k === "ready" && (
        <div className="row">
          <span>{t("update_ready")}</span>
          <button className="primary" onClick={() => relaunch()}>
            {t("update_restart")}
          </button>
        </div>
      )}
      {phase.k === "error" && <span className="small error">{phase.msg}</span>}
      <span className="small muted">
        {t("update_data_kept")}{" "}
        <a
          href={RELEASES_URL}
          onClick={(e) => {
            e.preventDefault();
            openUrl(RELEASES_URL);
          }}
        >
          {t("update_history")}
        </a>
      </span>
    </div>
  );
}
