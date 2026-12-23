// The caption window in the person's UI language.
import { useEffect, useState } from "react";
import { api } from "./api";
import { Lang, LangContext } from "./i18n";
import Overlay from "./Overlay";

export function OverlayRoot() {
  const [lang, setLang] = useState<Lang>("zh");
  useEffect(() => {
    api.getSetting("ui_lang").then((l) => (l === "zh" || l === "ja" || l === "en") && setLang(l));
  }, []);
  return (
    <LangContext.Provider value={{ lang, setLang }}>
      <Overlay />
    </LangContext.Provider>
  );
}
