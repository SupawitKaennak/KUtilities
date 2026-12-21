import { useState } from "react";
import { useSessionState } from "../../shared/cache/use-session-state";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { usePanelTask } from "../../shared/ui/usePanelTask";
import { PanelFeedback } from "../../shared/ui/PanelFeedback";
import { useEffect } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { AppWindow, ExternalLink } from "lucide-react";
import { stoppedTool } from "../../shared/background/background-actions";
import type { BackgroundState } from "../../shared/background/background-status";
import { calculate } from "./calculator";
import { LauncherSearch } from "./LauncherSearch";
export default function LauncherPanel(){
 const call=useToolCall();const {busy,error,message,setMessage,run:action}=usePanelTask();
 const [query,setQuery]=useSessionState("Quick Launcher","query","");const [hotkey,setHotkey]=useState(false);
 useEffect(()=>{if(!isTauri())return;let alive=true;void call<BackgroundState>("background_status").then(s=>{if(alive)setHotkey(s.launcher)}).catch(()=>{});const reset=(event:Event)=>{if(stoppedTool(event,"launcher"))setHotkey(false)};window.addEventListener("kutilities-background-stopped",reset);return()=>{alive=false;window.removeEventListener("kutilities-background-stopped",reset)}},[]);
 return <div> <><p className="hint">{t("ค้นหาและเปิดแอป Windows จากรายการที่รองรับ")}</p><input className="field mb-3" value={query} onChange={e => setQuery(e.target.value)} placeholder={t("ค้นหาแอป เช่น Notepad")} autoFocus/>{calculate(query) !== null && <div className="stat mb-3"><div className="text-xs text-zinc-500">{t("ผลการคำนวณ")}</div><div className="mt-1 text-lg font-semibold">{calculate(query)}</div></div>}<div className="grid grid-cols-2 gap-2">{[["notepad","Notepad"],["calculator","Calculator"],["explorer","File Explorer"],["task-manager","Task Manager"]].filter(([,label]) => label.toLowerCase().includes(query.toLowerCase())).map(([id,label]) => <button className="option" disabled={busy} key={id} onClick={() => void action(async () => { await call("launch_tool", {tool:id}); setMessage(t("เปิด {0} แล้ว", label)); })}><AppWindow size={16}/>{label}<ExternalLink size={14} className="ml-auto text-zinc-600"/></button>)}</div><p className="mt-4 text-xs text-zinc-500">{t("รองรับการคำนวณ + − × ÷ โดยพิมพ์ + - * / · เปิดทางลัดเพื่อเรียก Launcher จากโปรแกรมอื่นได้แม้ปิดหน้านี้")}</p><button className="secondary mt-3" disabled={busy} onClick={()=>void action(async()=>{await call("set_launcher_hotkey",{enabled:!hotkey});setHotkey(!hotkey);setMessage(hotkey?t("ปิดทางลัดแล้ว"):t("เปิด Ctrl + Shift + Space แล้ว"))})}>{hotkey?t("ปิด"):t("เปิด")} Ctrl + Shift + Space</button><LauncherSearch/></><PanelFeedback message={message} error={error}/></div>;
}
