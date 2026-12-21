import { DiskCleanup, FileRecovery } from "./StorageTools";
import UniversalConverter from "./UniversalConverter";
import SystemMonitor from "./SystemMonitor";
import { t } from "./preferences";
import { PreferencesControls, usePreferences } from "./preferences";
import React, { useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { invoke as rawInvoke, isTauri } from "@tauri-apps/api/core";
import { createToolInvoke } from "./tool-runtime";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toolGate } from "./tool-gate";
import { useToolbarTooltip } from "./toolbar-tooltip";
import { BackgroundProvider, stopAllBackground, useBackground } from "./background-context";
import { stoppedTool } from "./background-actions";
import { activityLabel, toolActivity, type BackgroundState, type ToolId } from "./background-status";
import { AppWindow, Bot, Box, Check, Clipboard, Command, ExternalLink, FileText, Folder, HardDrive, Grid2X2, Keyboard, Languages, Monitor, FileCog, Scan, Search, Sparkles, Wifi, X, PanelTop, PanelLeft, Maximize2, Pin, Trash2, RotateCcw, type LucideIcon } from "lucide-react";
import "./style.css";
import { calculate } from "./calculator";
import DiskAnalyzer from "./DiskAnalyzer";
import ZoneEditor from "./ZoneEditor";
import ToolPanels, { LauncherSearch, FileCleanup } from "./ToolPanels";
import ClipboardPanel from "./ClipboardPanel";
import MacroPanel from "./MacroPanel";

type Tool = { id: ToolId; name: string; description: string; icon: LucideIcon; ready: boolean };
const tools: Tool[] = [
  { id:"launcher", name:"Quick Launcher", description:"เปิดแอปที่ใช้บ่อย", icon:Search, ready:true },
  { id:"clipboard", name:"Clipboard", description:"อ่านข้อความและคัดลอก", icon:Clipboard, ready:true },
  { id:"capture", name:"Screen Capture", description:"เปิดเครื่องมือจับภาพของ Windows", icon:Scan, ready:true },
  { id:"disk", name:"Disk Analyzer", description:"ตรวจพื้นที่และค้นหาไฟล์ขนาดใหญ่", icon:HardDrive, ready:true },
  { id:"clean", name:"Disk Cleanup", description:"ตรวจและลบไฟล์ชั่วคราว", icon:Trash2, ready:true },
  { id:"recovery", name:"File Recovery", description:"กู้ไฟล์จาก Recycle Bin", icon:RotateCcw, ready:true },
  { id:"files", name:"File Tools", description:"วิเคราะห์ข้อความอย่างรวดเร็ว", icon:Folder, ready:true },
  { id:"monitor", name:"System Monitor", description:"ดูการใช้งาน CPU และหน่วยความจำ", icon:Monitor, ready:true },
  { id:"windows", name:"Window Manager", description:"จัดการหน้าต่าง", icon:Grid2X2, ready:true },
  { id:"ocr", name:"OCR & Translate", description:"อ่านข้อความจากภาพ", icon:Languages, ready:true },
  { id:"media", name:"Universal File Converter", description:"แปลงภาพ วิดีโอ เสียง และเอกสาร", icon:FileCog, ready:true },
  { id:"macro", name:"Macro Recorder", description:"บันทึกและเล่นชุดคำสั่ง", icon:Keyboard, ready:true },
  { id:"network", name:"Network Tools", description:"เครื่องมือเครือข่าย", icon:Wifi, ready:true },
  { id:"ai", name:"AI Assistant", description:"ผู้ช่วยอัจฉริยะ", icon:Bot, ready:true },
];
type Stats = { characters: number; words: number; lines: number; bytes: number };
const roadmap: Partial<Record<ToolId, string[]>> = {
  clicker:["ตั้งช่วงเวลาและหยุดการคลิกอัตโนมัติ"],
  windows:["จัดตำแหน่งและขนาดหน้าต่าง", "บันทึกและเรียกใช้ workspace"],
  ocr:["อ่านข้อความจากภาพ", "แปลภาษาและบันทึกผล"],
  media:["แปลงภาพ วิดีโอ เสียง และเอกสาร", "ประมวลผลหลายไฟล์"],
  macro:["บันทึกเมาส์และคีย์บอร์ด", "สร้างเงื่อนไขและ workflow"],
  network:["วิเคราะห์การเชื่อมต่อและเครือข่าย"],
  ai:["ผู้ช่วย AI และโมเดลแบบออฟไลน์"],
};
function App() {
  usePreferences();
  const background=useBackground();
  const [active, setActive] = useState<ToolId | null>(null);
  const [storageDrive,setStorageDrive]=useState("");
  const [barMode, setBarMode] = useState<"vertical" | "horizontal" | null>(null);
  const barRef = useRef<"vertical" | "horizontal" | null>(null);
  const tooltip=useToolbarTooltip(barMode==="vertical");
  const [pinned, setPinned] = useState(false);
  const pinnedRef = useRef(false);
  const barBusyRef = useRef(false);
  const [barBusy, setBarBusy] = useState(false);
  const activeRef = useRef<ToolId | null>(null);
  const transitionRef = useRef(false);
  const exitRequested = useRef(false);
  const [transitioning, setTransitioning] = useState(false);
  const [text, setText] = useState("");
  const [stats, setStats] = useState<Stats | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [hotkey, setHotkey] = useState(false);
  useEffect(()=>{const reset=(event:Event)=>{if(stoppedTool(event,"launcher"))setHotkey(false)};window.addEventListener("kutilities-background-stopped",reset);return()=>window.removeEventListener("kutilities-background-stopped",reset)},[]);
  const [query, setQuery] = useState("");
  const selected = tools.find(t => t.id === active);
  useEffect(()=>{if(!active)return;const previous=document.body.style.overflow;document.body.style.overflow="hidden";return()=>{document.body.style.overflow=previous}},[active]);
  useEffect(()=>{if(active!=="launcher"||!isTauri())return;void rawInvoke<BackgroundState>("background_status").then(s=>setHotkey(s.launcher)).catch(()=>{});},[active]);
  const invoke = useMemo(() => createToolInvoke(), [active]);
  const navigate = async (next: ToolId | null, exit = false) => {
    if (exit) exitRequested.current = true;
    if (transitionRef.current) return;
    const previous = activeRef.current;
    if (!previous && next && !exitRequested.current) {
      toolGate.startSession(); activeRef.current = next; setActive(next); setText(""); setStats(null); setMessage(""); setError(""); setQuery(""); return;
    }
    if (!toolGate.begin()) return;
    transitionRef.current = true; setTransitioning(true);
    try {
      await toolGate.settle();
      if (exitRequested.current && isTauri()) await stopAllBackground();
      if (previous && !next && !exitRequested.current && barRef.current && isTauri())
        await rawInvoke("window_display_mode", {mode:barRef.current,pinned:pinnedRef.current,itemCount:tools.length});
      // Unmount the old tool while its gate is still closed, then mount the next one.
      flushSync(() => { activeRef.current = null; setActive(null); setHotkey(false); });
      toolGate.end(true);
      if (exitRequested.current) { if (isTauri()) await rawInvoke("exit_after_cleanup"); return; }
      if (next) { activeRef.current = next; setActive(next); setText(""); setStats(null); setMessage(""); setError(""); setQuery(""); }
    } catch (e) {
      exitRequested.current = false; setError(t("หยุดเครื่องมือไม่สำเร็จ: {0}", String(e)));
    } finally { toolGate.end(); transitionRef.current = false; setTransitioning(false); }
  };
  const open = (id: ToolId) => { setStorageDrive(""); void navigate(id); };
  const changeBar = async (mode: "vertical" | "horizontal" | null) => {
    if (barBusyRef.current || transitionRef.current || activeRef.current) return;
    barBusyRef.current=true; setBarBusy(true); setError("");tooltip.hide();
    try {
      if (isTauri()) await rawInvoke("window_display_mode", {mode:mode ?? "normal",pinned:pinnedRef.current,itemCount:tools.length});
      barRef.current=mode; setBarMode(mode);
    } catch (e) { setError(t("เปลี่ยนขนาดหน้าต่างไม่สำเร็จ: {0}",String(e))); }
    finally { barBusyRef.current=false; setBarBusy(false); }
  };
  const openFromBar = async (id: ToolId) => {
    setStorageDrive("");
    if (barBusyRef.current || transitionRef.current) return;
    barBusyRef.current=true; setBarBusy(true); setError("");tooltip.hide();
    try {
      if (isTauri()) await rawInvoke("window_display_mode", {mode:"popup",pinned:pinnedRef.current,itemCount:tools.length,popupWide:["monitor","media","clean","recovery","disk","windows","macro"].includes(id),anchorMode:barRef.current});
      await navigate(id);
    } catch (e) { setError(t("เปลี่ยนขนาดหน้าต่างไม่สำเร็จ: {0}",String(e))); }
    finally { barBusyRef.current=false; setBarBusy(false); }
  };
  const togglePin = async () => {
    if (barBusyRef.current || transitionRef.current) return;
    barBusyRef.current=true; setBarBusy(true); setError("");
    try {
      const next=!pinnedRef.current;
      if (isTauri()) await rawInvoke("window_set_pin", {pinned:next});
      pinnedRef.current=next; setPinned(next);
    } catch(e) { setError(t("ตั้งค่าหน้าต่างไม่สำเร็จ: {0}",String(e))); }
    finally { barBusyRef.current=false; setBarBusy(false); }
  };
  const call = async <T,>(command: string, args?: Record<string, unknown>): Promise<T> => {
    if (!isTauri()) throw new Error(t("ฟีเจอร์นี้ต้องเปิดผ่านแอป Tauri บน Windows"));
    return invoke<T>(command, args);
  };
  const action = async (fn: () => Promise<void>) => {
    setBusy(true); setError(""); setMessage("");
    try { await fn(); } catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  useEffect(() => {
    if (!isTauri()) return;
    let disposed=false;let remove:undefined|(()=>void);
    void listen("open-launcher",()=>{if(transitionRef.current)return;if(barRef.current&&!activeRef.current)void openFromBar("launcher");else if(activeRef.current!=="launcher")void navigate("launcher");}).then(fn=>{if(disposed)fn();else remove=fn;});
    return()=>{disposed=true;remove?.();};
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if (event.key === "Escape" && activeRef.current) void navigate(null); };
    window.addEventListener("keydown", onKey); return () => window.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => {
    if (!isTauri()) return;
    let disposed=false;let remove:undefined|(()=>void);
    void getCurrentWindow().onCloseRequested(event=>{event.preventDefault();void navigate(null,true);}).then(fn=>{if(disposed)fn();else remove=fn;});
    return()=>{disposed=true;remove?.();};
  }, []);
  const activeStop = active&&background.stopping.has(active)?<div className="background-stop-shield" role="status"><div>{t("กำลังหยุด…")}</div></div>:null;
  const transitionNotice = transitioning ? <div className="tool-transition" role="status"><div>{t("กำลังหยุดเครื่องมือและรอให้งานที่เริ่มไว้เสร็จ…")}</div></div> : null;
  const dragBar = (event: React.MouseEvent<HTMLElement>) => {
    if (!isTauri() || event.button !== 0 || event.detail > 1 || barBusyRef.current || transitionRef.current) return;
    const target = event.target;
    if (!(target instanceof Element) || target.closest("button, input, select, textarea, a, .mini-error, .tool-transition")) return;
    const scrollArea = target.closest<HTMLElement>(".mini-tools");
    if (scrollArea) {
      const bounds=scrollArea.getBoundingClientRect();
      if (event.clientX >= bounds.left+scrollArea.clientWidth || event.clientY >= bounds.top+scrollArea.clientHeight) return;
    }
    event.preventDefault();
    void getCurrentWindow().startDragging().catch(e=>setError(t("ลากหน้าต่างไม่สำเร็จ: {0}",String(e))));
  };
  const dragPopup = (event:React.MouseEvent<HTMLElement>) => {
    if(!barMode || !isTauri() || event.button!==0 || event.detail>1 || transitionRef.current)return;
    const target=event.target;
    if(!(target instanceof Element)||target.closest("button, input, select, textarea, a"))return;
    event.preventDefault();void getCurrentWindow().startDragging().catch(e=>setError(t("ลากหน้าต่างไม่สำเร็จ: {0}",String(e))));
  };
  if (barMode && !active) return <main className={`mini-bar mini-bar-${barMode}`} style={{"--mini-rows":tools.length+(background.error?4:3)+1} as React.CSSProperties} aria-label={t("แถบเครื่องมือขนาดเล็ก")} onMouseDown={dragBar}>
    <div className="mini-brand" {...tooltip.bind("KUtilities")}><Box size={18}/><span>K</span></div>
    <div className="mini-tools" role="toolbar" aria-label={t("เครื่องมือทั้งหมด")} aria-orientation={barMode}>
      {tools.map(tool=>{const status=toolActivity(background.state,tool.id);const failure=background.stopErrors[tool.id];const stopping=background.stopping.has(tool.id);const detail=status?`${t(activityLabel(status.kind))}: ${status.details.join(", ")}`:"";const label=detail?`${tool.name} · ${detail}`:tool.name;return <div className={`mini-tool-entry ${status||failure||stopping?"has-stop":""}`} key={tool.id}><button {...tooltip.bind(tool.name)} disabled={barBusy||transitioning||stopping} onClick={()=>void openFromBar(tool.id)} aria-label={label}><tool.icon size={19}/>{status&&<span className={`mini-tool-status ${status.kind}`} aria-hidden="true"/>}</button>{(status||failure||stopping)&&<button {...tooltip.bind(failure||t("หยุด {0}",tool.name))} className="mini-tool-stop" disabled={stopping} onClick={()=>void background.stop(tool.id)} aria-label={t("หยุด {0}",tool.name)}><span className="mini-stop-icon"/></button>}{failure&&<span className="sr-only" role="alert">{failure}</span>}</div>})}
    </div>
    <div className="mini-controls">
      {background.error&&<span className="mini-status-error" title={background.error} role="alert" aria-label={`${t("ตรวจสถานะไม่สำเร็จ")}: ${background.error}`}>!</span>}
      <button {...tooltip.bind(t(barMode==="vertical"?"เปลี่ยนเป็นแนวนอน":"เปลี่ยนเป็นแนวตั้ง"))} disabled={barBusy||transitioning} onClick={()=>void changeBar(barMode==="vertical"?"horizontal":"vertical")} aria-label={t(barMode==="vertical"?"เปลี่ยนเป็นแนวนอน":"เปลี่ยนเป็นแนวตั้ง")}>{barMode==="vertical"?<PanelTop size={17}/>:<PanelLeft size={17}/>}</button>
      <button {...tooltip.bind(t("แสดงทับหน้าต่างอื่น"))} disabled={barBusy||transitioning} className={pinned?"active":""} aria-pressed={pinned} onClick={()=>void togglePin()} aria-label={t("แสดงทับหน้าต่างอื่น")}><Pin size={16}/></button>
      <button {...tooltip.bind(t("กลับสู่หน้าต่างปกติ"))} disabled={barBusy||transitioning} onClick={()=>void changeBar(null)} aria-label={t("กลับสู่หน้าต่างปกติ")}><Maximize2 size={16}/></button>
    </div>{error&&<div className="mini-error" role="alert" title={error}><span>{error}</span><button onClick={()=>setError("")} aria-label={t("ปิดข้อความ")}>×</button></div>}{transitionNotice}
  </main>;
  return <main className={`min-h-screen bg-[#0b0b0d] text-[#f4f4f5] ${barMode?"mini-popup":""}`}>
    <div className="shell mx-auto max-w-[1100px] px-6 pb-12 pt-8 md:px-12 md:pt-12">
      <header className="flex items-center justify-between gap-4 border-b border-white/[0.09] pb-7">
        <div className="flex items-center gap-3.5"><div className="brand-icon"><Box size={23} strokeWidth={1.8}/></div><div><div className="flex items-center gap-2"><h1 className="text-xl font-semibold tracking-tight">KUtilities</h1><span className="version">EARLY ACCESS</span></div><p className="mt-0.5 text-[13px] text-zinc-500">Rust-powered Windows productivity suite</p></div></div>
        <div className="home-window-controls"><button className="mini-enter" disabled={transitioning||barBusy} onClick={()=>void changeBar("horizontal")}><PanelTop size={16}/>{t("แถบเครื่องมือเล็ก")}</button><PreferencesControls/></div>
      </header>
      <section className="intro"><div className="eyebrow"><Sparkles size={13}/> YOUR EVERYDAY TOOLKIT</div><h2>Everything you need,<br/><span>one place.</span></h2><p>{t("เครื่องมือเล็ก ๆ ที่ช่วยให้ทุกวันของคุณง่ายขึ้น")}</p></section>
      <div className="mb-4 flex items-end justify-between"><div><h3 className="text-sm font-semibold text-zinc-200">{t("เครื่องมือทั้งหมด")}</h3><p className="mt-1 text-xs text-zinc-500">{t("เลือกเครื่องมือเพื่อเริ่มใช้งาน")}</p></div><span className="text-xs text-zinc-600">{tools.length} utilities</span></div>
      {background.error&&<p className="background-status-error" role="alert">{t("ตรวจสถานะไม่สำเร็จ")}: {background.error}</p>}
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {tools.map(tool => {const status=toolActivity(background.state,tool.id);const failure=background.stopErrors[tool.id];const stopping=background.stopping.has(tool.id);const label=stopping?t("กำลังหยุด…"):failure?t("หยุดไม่สำเร็จ"):status?t(activityLabel(status.kind)):"";const detail=failure|| (status?`${label}: ${status.details.join(", ")}`:label);return <div key={tool.id} className={`tool-card group text-left ${status||failure||stopping?"has-status":""}`}>{label&&<span className={`tool-card-status ${failure?"failed":status?.kind??"running"}`} title={detail}><span aria-hidden="true"/>{label}</span>}<button className="tool-card-open" disabled={stopping} onClick={() => open(tool.id)} title={detail||undefined} aria-label={`${tool.name}${tool.ready ? "" : t(" (อยู่ระหว่างพัฒนา)")}${detail?` · ${detail}`:""}`}><div className="flex items-start justify-between"><div className="tool-icon"><tool.icon size={20} strokeWidth={1.7}/></div>{!tool.ready && <span className="soon">SOON</span>}{tool.ready && <span className="card-arrow">↗</span>}</div><div className="mt-4 text-sm font-semibold text-zinc-100">{tool.name}</div><div className="mt-1 text-xs text-zinc-500">{t(tool.description)}</div></button>{(status||failure||stopping)&&<button className="tool-card-stop" disabled={stopping} onClick={()=>void background.stop(tool.id)} title={failure||t("หยุด {0}",tool.name)} aria-label={t("หยุด {0}",tool.name)}><span className="mini-stop-icon"/>{stopping?t("กำลังหยุด…"):t("หยุด")}</button>}{failure&&<span className="sr-only" role="alert">{failure}</span>}</div>})}
      </div>
      <footer className="mt-8 flex flex-wrap items-center justify-between gap-3 border-t border-white/[0.07] pt-5 text-xs text-zinc-600"><span>{t("สร้างด้วย Rust + Tauri")}</span><span>v0.1.0 · Made for Windows</span></footer>
    </div>
    {transitionNotice}{activeStop}
    {selected && <div className="overlay" onMouseDown={e => { if (e.target === e.currentTarget) void navigate(null); }}><section className={active === "macro" ? "dialog macro-dialog" : active && ["monitor","media","clean","recovery","disk","windows"].includes(active) ? "dialog workspace-dialog" : "dialog"} role="dialog" aria-modal="true" aria-labelledby="dialog-title"><div className="popup-titlebar flex items-start justify-between gap-4 border-b border-white/[0.08] pb-5" onMouseDown={dragPopup}><div className="flex items-center gap-3"><div className="tool-icon"><selected.icon size={20}/></div><div><h2 id="dialog-title" className="font-semibold">{selected.name}</h2><p className="mt-1 text-xs text-zinc-500">{t(selected.description)}</p></div></div><div className="dialog-actions"><PreferencesControls tool={active??undefined}/><button className="close" onClick={() => void navigate(null)} aria-label={t("ปิด")}><X size={18}/></button></div></div>
      <div className="pt-5">
        {active === "monitor" && <SystemMonitor onClose={() => void navigate(null)}/>}
        {active === "media" && <UniversalConverter onClose={() => void navigate(null)}/>}
        {active === "clean" && <DiskCleanup drive={storageDrive} onClose={() => void navigate(null)}/>}
        {active === "recovery" && <FileRecovery drive={storageDrive} onClose={() => void navigate(null)}/>}
        {active === "disk" && <DiskAnalyzer onClose={() => void navigate(null)} onStorage={(tool,drive)=>{setStorageDrive(drive);void navigate(tool)}}/>}
        {active === "windows" && <ZoneEditor onClose={() => void navigate(null)}/>}
        {active === "launcher" && <><p className="hint">{t("ค้นหาและเปิดแอป Windows จากรายการที่รองรับ")}</p><input className="field mb-3" value={query} onChange={e => setQuery(e.target.value)} placeholder={t("ค้นหาแอป เช่น Notepad")} autoFocus/>{calculate(query) !== null && <div className="stat mb-3"><div className="text-xs text-zinc-500">{t("ผลการคำนวณ")}</div><div className="mt-1 text-lg font-semibold">{calculate(query)}</div></div>}<div className="grid grid-cols-2 gap-2">{[["notepad","Notepad"],["calculator","Calculator"],["explorer","File Explorer"],["task-manager","Task Manager"]].filter(([,label]) => label.toLowerCase().includes(query.toLowerCase())).map(([id,label]) => <button className="option" disabled={busy} key={id} onClick={() => void action(async () => { await call("launch_tool", {tool:id}); setMessage(t("เปิด {0} แล้ว", label)); })}><AppWindow size={16}/>{label}<ExternalLink size={14} className="ml-auto text-zinc-600"/></button>)}</div><p className="mt-4 text-xs text-zinc-500">{t("รองรับการคำนวณ + − × ÷ โดยพิมพ์ + - * / · เปิดทางลัดเพื่อเรียก Launcher จากโปรแกรมอื่นได้แม้ปิดหน้านี้")}</p><button className="secondary mt-3" disabled={busy} onClick={()=>void action(async()=>{await call("set_launcher_hotkey",{enabled:!hotkey});setHotkey(!hotkey);setMessage(hotkey?t("ปิดทางลัดแล้ว"):t("เปิด Ctrl + Shift + Space แล้ว"))})}>{hotkey?t("ปิด"):t("เปิด")} Ctrl + Shift + Space</button><LauncherSearch/></>}
        {active === "clipboard" && <ClipboardPanel/>}
        {active === "macro" && <MacroPanel/>}
        {active && (["clicker","ocr","network","ai"] as string[]).includes(active) && <ToolPanels key={active} kind={active as "clicker"|"ocr"|"network"|"ai"}/>}
        {active === "capture" && <><p className="hint">{t("เปิดเครื่องมือจับภาพหน้าจอของ Windows แล้วเลือกบริเวณที่ต้องการจับภาพ")}</p><button className="primary" disabled={busy} onClick={() => void action(async () => { await call("launch_tool", {tool:"screen-capture"}); setMessage(t("ส่งคำสั่งเปิดเครื่องมือจับภาพแล้ว")); })}><Scan size={15}/>{t(" เปิด Screen Snipping")}</button><button className="secondary ml-2" onClick={()=>open("ocr")}>{t("อ่านข้อความจากภาพที่จับ")}</button></>}
        {active === "files" && <><p className="hint">{t("วางข้อความเพื่อนับจำนวนอักขระ คำ บรรทัด และไบต์ UTF-8")}</p><textarea className="input" value={text} onChange={e => { setText(e.target.value); setStats(null); }} placeholder={t("วางหรือพิมพ์ข้อความที่นี่...")}/><button className="primary mt-3" disabled={busy} onClick={() => void action(async () => setStats(await call<Stats>("analyze_text", {text})))}><FileText size={15}/>{t(" วิเคราะห์ข้อความ")}</button>{stats && <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">{[[t("อักขระ"),stats.characters],[t("คำ"),stats.words],[t("บรรทัด"),stats.lines],[t("ไบต์"),stats.bytes]].map(([label,value]) => <div className="stat" key={label}><div className="text-xs text-zinc-500">{label}</div><div className="mt-1 text-lg font-semibold">{value}</div></div>)}</div>}<p className="mt-3 text-xs leading-relaxed text-zinc-600">{t("นับคำโดยแบ่งตามช่องว่าง จึงอาจไม่ตรงกับการตัดคำภาษาไทย")}</p><FileCleanup/></>}

        {!selected.ready && <div className="planned"><div className="planned-icon"><Command size={23}/></div><h3 className="mt-4 font-semibold">{t("กำลังวางแผนพัฒนา")}</h3><p className="mt-2 text-sm leading-relaxed text-zinc-500">{t("ฟีเจอร์นี้ยังไม่พร้อมใช้งาน")}</p><ul className="mt-4 space-y-2 text-sm text-zinc-400">{roadmap[selected.id]?.map(item => <li key={item}>• {t(item)}</li>)}</ul></div>}
        {message && <p className="feedback success"><Check size={15}/>{message}</p>}{error && <p className="feedback error" role="alert">{error}</p>}
      </div></section></div>}
  </main>;
}

createRoot(document.getElementById("root")!).render(<React.StrictMode><BackgroundProvider><App/></BackgroundProvider></React.StrictMode>);
