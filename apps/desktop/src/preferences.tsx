import { useSyncExternalStore } from "react";
import { Languages, Moon, Sun, Square } from "lucide-react";
import { useBackground } from "./background-context";
import { toolActivity, type ToolId } from "./background-status";
import { english } from "./translations";

type Language = "th" | "en";
type Theme = "dark" | "light";
let language: Language = "th";
let theme: Theme = "dark";
try {
  if (localStorage.getItem("kutilities-language") === "en") language = "en";
  if (localStorage.getItem("kutilities-theme") === "light") theme = "light";
} catch { /* Preferences still work for this session. */ }
const listeners = new Set<() => void>();
function apply() {
  document.documentElement.lang = language;
  document.documentElement.dataset.theme = theme;
}
apply();
function publish() {
  apply();
  try { localStorage.setItem("kutilities-language", language); localStorage.setItem("kutilities-theme", theme); } catch { /* Storage may be unavailable. */ }
  listeners.forEach(listener => listener());
}
const subscribe = (listener: () => void) => { listeners.add(listener); return () => listeners.delete(listener); };
const snapshot = () => `${language}:${theme}`;
export function usePreferences() { useSyncExternalStore(subscribe, snapshot, snapshot); }
export function t(text: string, ...args: unknown[]): string {
  const trimmed = text.trim();
  const translated = language === "en" ? (english[trimmed] ?? trimmed) : trimmed;
  const leading = text.match(/^\s*/)?.[0] ?? "";
  const trailing = text.match(/\s*$/)?.[0] ?? "";
  return (leading + translated + trailing).replace(/\{(\d+)\}/g, (match, index: string) => Number(index) < args.length ? String(args[Number(index)]) : match);
}
export function PreferencesControls({tool}:{tool?:ToolId} = {}) {
  usePreferences();
  const background=useBackground();
  const stopping=tool?background.stopping.has(tool):false;
  const failure=tool?background.stopErrors[tool]:undefined;
  const showStop=!!tool&&(!!toolActivity(background.state,tool)||stopping||!!failure);
  const langLabel = language === "th" ? "เปลี่ยนภาษาเป็นอังกฤษ" : "Switch language to Thai";
  const themeLabel = language === "th" ? (theme === "dark" ? "เปลี่ยนเป็นธีมสว่าง" : "เปลี่ยนเป็นธีมมืด") : (theme === "dark" ? "Switch to light theme" : "Switch to dark theme");
  return <div className="utility-controls">{showStop&&tool&&<button type="button" className="emergency-stop" disabled={stopping} onClick={()=>void background.stop(tool)} title={failure||t("หยุดเครื่องมือนี้")} aria-label={t("หยุดเครื่องมือนี้")}><Square size={13}/><span>{stopping?t("กำลังหยุด…"):t("หยุดเครื่องมือนี้")}</span></button>}{failure&&<span className="sr-only" role="alert">{failure}</span>}<div className="preferences" role="group" aria-label={language === "th" ? "ภาษาและธีม" : "Language and theme"}>
    <button type="button" className="preference-button" onClick={() => { language = language === "th" ? "en" : "th"; publish(); }} aria-label={langLabel} title={langLabel}><Languages size={15}/><span>{language === "th" ? "TH" : "EN"}</span></button>
    <button type="button" className="preference-button" onClick={() => { theme = theme === "dark" ? "light" : "dark"; publish(); }} aria-label={themeLabel} title={themeLabel}>{theme === "dark" ? <Sun size={16}/> : <Moon size={16}/>}<span>{theme === "dark" ? (language === "th" ? "สว่าง" : "Light") : (language === "th" ? "มืด" : "Dark")}</span></button>
  </div></div>;
}
