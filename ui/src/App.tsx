import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, AppInfo } from "./api";
import { Lang, LangContext, dicts } from "./i18n";
import RecordPage from "./pages/Record";
import MeetingsPage from "./pages/Meetings";
import GlossaryPage from "./pages/Glossary";
import SettingsPage from "./pages/Settings";
import UsagePage from "./pages/Usage";
import CrossPage from "./pages/Cross";
import { STR } from "./strings";
import Onboarding from "./components/Onboarding";

type Page = "record" | "meetings" | "cross" | "usage" | "glossary" | "settings";

export default function App() {
  const [lang, setLangState] = useState<Lang>("zh");
  const [page, setPage] = useState<Page>("record");
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [openMeeting, setOpenMeeting] = useState<string | null>(null);
  const [onboarding, setOnboarding] = useState(false);

  const refreshInfo = useCallback(() => api.appInfo().then(setInfo).catch(() => {}), []);

  useEffect(() => {
    api.getSetting("ui_lang").then((l) => {
      if (l === "zh" || l === "ja" || l === "en") setLangState(l);
      else {
        const nav = navigator.language.toLowerCase();
        setLangState(nav.startsWith("ja") ? "ja" : nav.startsWith("zh") ? "zh" : "en");
      }
    });
    api.getSetting("onboarded").then((v) => setOnboarding(v !== "1"));
    refreshInfo();
  }, [refreshInfo]);

  useEffect(() => {
    const un = listen("toggle-recording", () => setPage("record"));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const setLang = (l: Lang) => {
    setLangState(l);
    api.setSetting("ui_lang", l);
  };
  const t = dicts[lang];
  const li = lang === "zh" ? 0 : lang === "ja" ? 1 : 2;

  const nav: [Page, string][] = [
    ["record", t.nav_record],
    ["meetings", t.nav_meetings],
    ["cross", STR.crossNav[li]],
    ["usage", STR.usageNav[li]],
    ["glossary", t.nav_glossary],
    ["settings", t.nav_settings],
  ];

  return (
    <LangContext.Provider value={{ lang, setLang }}>
      <div className="app">
        <nav className="nav" aria-label="main">
          <div className="brand">Meeting Recorder AI</div>
          {nav.map(([p, label]) => (
            <button
              key={p}
              className={page === p ? "on" : ""}
              onClick={() => {
                setPage(p);
                if (p === "meetings") setOpenMeeting(null);
              }}
            >
              {label}
              {p === "record" && info?.recording ? <span className="rec-dot"> ●</span> : null}
            </button>
          ))}
        </nav>
        <main className="main">
          {page === "record" && (
            <RecordPage
              info={info}
              onInfoChange={refreshInfo}
              onFinished={(id) => {
                setOpenMeeting(id);
                setPage("meetings");
              }}
            />
          )}
          {page === "meetings" && <MeetingsPage openId={openMeeting} onOpen={setOpenMeeting} />}
          {page === "cross" && (
            <CrossPage
              onOpen={(id) => {
                setOpenMeeting(id);
                setPage("meetings");
              }}
            />
          )}
          {page === "usage" && <UsagePage />}
          {page === "glossary" && <GlossaryPage />}
          {page === "settings" && <SettingsPage info={info} onInfoChange={refreshInfo} />}
        </main>
      </div>
      {onboarding && info && (
        <Onboarding
          info={info}
          onDone={() => {
            api.setSetting("onboarded", "1");
            setOnboarding(false);
            refreshInfo();
          }}
        />
      )}
    </LangContext.Provider>
  );
}
