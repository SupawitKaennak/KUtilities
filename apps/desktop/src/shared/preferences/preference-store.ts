import { useSyncExternalStore } from "react";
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
export function getLanguage():Language{return language}
export function getTheme():Theme{return theme}
export function toggleLanguage():void{language=language==="th"?"en":"th";publish()}
export function toggleTheme():void{theme=theme==="dark"?"light":"dark";publish()}
