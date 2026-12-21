import type { ToolInvoke } from "../../shared/runtime/tool-runtime";
export type ClickerSettings = { key:number; modifiers:number; intervalMs:number; count:number; button:string };
const defaults:ClickerSettings = {key:117,modifiers:0,intervalMs:500,count:100,button:"left"};
const storageKey="kutilities-clicker-settings";
export function loadSavedClickerSettings():ClickerSettings|null {
  try { const value=JSON.parse(localStorage.getItem(storageKey)??"null"); return value&&typeof value==="object"?{...defaults,...value}:null; } catch { return null; }
}
export function loadClickerSettings():ClickerSettings { return loadSavedClickerSettings()??defaults; }
export async function configureClicker(invoke:ToolInvoke,settings:ClickerSettings, persist=false) {
  await invoke("configure_clicker_hotkey",{settings});
  if(persist)localStorage.setItem(storageKey,JSON.stringify(settings));
}
export async function disableClickerShortcut(invoke:ToolInvoke) {
  await invoke("disable_clicker_hotkey");
  localStorage.removeItem(storageKey);
}
export function shortcutLabel(key:number,modifiers:number) {
  return [modifiers&2?"Ctrl":null,modifiers&4?"Shift":null,modifiers&1?"Alt":null,key>=112?`F${key-111}`:String.fromCharCode(key)].filter(Boolean).join(" + ");
}
