import React, { useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { invoke as rawInvoke, isTauri } from "@tauri-apps/api/core";
import { createToolInvoke } from "./tool-runtime";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toolGate } from "./tool-gate";
import { AppWindow, Bot, Box, Check, Clipboard, Command, ExternalLink, FileText, Folder, HardDrive, Grid2X2, Keyboard, Languages, Monitor, Mouse, Music2, Scan, Search, Sparkles, Wifi, X, type LucideIcon } from "lucide-react";
import "./style.css";
import { calculate } from "./calculator";
import DiskAnalyzer from "./DiskAnalyzer";
import ZoneEditor from "./ZoneEditor";
import ToolPanels, { LauncherSearch, FileCleanup } from "./ToolPanels";
import ClipboardPanel from "./ClipboardPanel";
import MacroPanel from "./MacroPanel";

type ToolId = "launcher" | "clipboard" | "capture" | "files" | "monitor" | "clicker" | "windows" | "ocr" | "media" | "macro" | "network" | "ai" | "disk";
type Tool = { id: ToolId; name: string; description: string; icon: LucideIcon; ready: boolean };
const tools: Tool[] = [
  { id:"launcher", name:"Quick Launcher", description:"เปิดแอปที่ใช้บ่อย", icon:Search, ready:true },
  { id:"clipboard", name:"Clipboard", description:"อ่านข้อความและคัดลอก", icon:Clipboard, ready:true },
  { id:"capture", name:"Screen Capture", description:"เปิดเครื่องมือจับภาพของ Windows", icon:Scan, ready:true },
  { id:"disk", name:"Disk Analyzer", description:"ตรวจพื้นที่และค้นหาไฟล์ขนาดใหญ่", icon:HardDrive, ready:true },
  { id:"files", name:"File Tools", description:"วิเคราะห์ข้อความอย่างรวดเร็ว", icon:Folder, ready:true },
  { id:"monitor", name:"System Monitor", description:"ดูการใช้งาน CPU และหน่วยความจำ", icon:Monitor, ready:true },
  { id:"clicker", name:"Auto Clicker", description:"คลิกอัตโนมัติ", icon:Mouse, ready:true },
  { id:"windows", name:"Window Manager", description:"จัดการหน้าต่าง", icon:Grid2X2, ready:true },
  { id:"ocr", name:"OCR & Translate", description:"อ่านข้อความจากภาพ", icon:Languages, ready:true },
  { id:"media", name:"Media Converter", description:"แปลงไฟล์สื่อ", icon:Music2, ready:true },
  { id:"macro", name:"Macro Recorder", description:"บันทึกและเล่นชุดคำสั่ง", icon:Keyboard, ready:true },
  { id:"network", name:"Network Tools", description:"เครื่องมือเครือข่าย", icon:Wifi, ready:true },
  { id:"ai", name:"AI Assistant", description:"ผู้ช่วยอัจฉริยะ", icon:Bot, ready:true },
];
type Snapshot = { cpu_percent: number; used_memory: number; total_memory: number; processes: {pid:number;name:string;memory:number;cpu_percent:number}[]; disks: {name:string;mount:string;total:number;available:number}[]; networks: {name:string;received_per_second:number;sent_per_second:number}[]; gpus:{name:string;percent:number;used_mb:number;total_mb:number}[] };
type Stats = { characters: number; words: number; lines: number; bytes: number };
const formatBytes = (n: number) => { if (n < 1024) return `${n.toFixed(0)} B`; const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4); return `${(n / 1024 ** i).toFixed(1)} ${["B","KB","MB","GB","TB"][i]}`; };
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
  const [active, setActive] = useState<ToolId | null>(null);
  const activeRef = useRef<ToolId | null>(null);
  const transitionRef = useRef(false);
  const exitRequested = useRef(false);
  const [transitioning, setTransitioning] = useState(false);
  const [text, setText] = useState("");
  const [stats, setStats] = useState<Stats | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [hotkey, setHotkey] = useState(false);
  const [query, setQuery] = useState("");
  const selected = tools.find(t => t.id === active);
  const invoke = useMemo(() => createToolInvoke(), [active]);
  const navigate = async (next: ToolId | null, exit = false) => {
    if (exit) exitRequested.current = true;
    if (transitionRef.current) return;
    const previous = activeRef.current;
    if (!previous && next && !exitRequested.current) {
      toolGate.startSession(); activeRef.current = next; setActive(next); setText(""); setStats(null); setSnapshot(null); setMessage(""); setError(""); setQuery(""); return;
    }
    if (!toolGate.begin()) return;
    transitionRef.current = true; setTransitioning(true);
    try {
      await toolGate.settle();
      if (previous && isTauri()) await rawInvoke("deactivate_tool", {tool:previous});
      // Unmount the old tool while its gate is still closed, then mount the next one.
      flushSync(() => { activeRef.current = null; setActive(null); setHotkey(false); });
      toolGate.end(true);
      if (exitRequested.current) { if (isTauri()) await rawInvoke("exit_after_cleanup"); return; }
      if (next) { activeRef.current = next; setActive(next); setText(""); setStats(null); setSnapshot(null); setMessage(""); setError(""); setQuery(""); }
    } catch (e) {
      exitRequested.current = false; setError(`หยุดเครื่องมือไม่สำเร็จ: ${String(e)}`);
    } finally { toolGate.end(); transitionRef.current = false; setTransitioning(false); }
  };
  const open = (id: ToolId) => { void navigate(id); };
  const call = async <T,>(command: string, args?: Record<string, unknown>): Promise<T> => {
    if (!isTauri()) throw new Error("ฟีเจอร์นี้ต้องเปิดผ่านแอป Tauri บน Windows");
    return invoke<T>(command, args);
  };
  const action = async (fn: () => Promise<void>) => {
    setBusy(true); setError(""); setMessage("");
    try { await fn(); } catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  useEffect(() => {
    if (active !== "monitor") return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout>;
    const update = async () => {
      try { const result = await call<Snapshot>("system_snapshot"); if (!cancelled) { setSnapshot(result); setError(""); } }
      catch (e) { if (!cancelled) setError(String(e)); }
      if (!cancelled) timer = setTimeout(update, 3000);
    };
    void update();
    return () => { cancelled = true; clearTimeout(timer); };
  }, [active]);
  useEffect(() => {
    if (!isTauri()) return;
    let disposed=false;let remove:undefined|(()=>void);
    void listen("open-launcher",()=>{if(activeRef.current==="launcher"&&!transitionRef.current)setError("");}).then(fn=>{if(disposed)fn();else remove=fn;});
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
  const transitionNotice = transitioning ? <div className="tool-transition" role="status"><div>กำลังหยุดเครื่องมือและรอให้งานที่เริ่มไว้เสร็จ…</div></div> : null;
  const standaloneError = error ? <div className="tool-transition-error" role="alert">{error}<button onClick={()=>setError("")} aria-label="ปิดข้อความ">×</button></div> : null;
  if (active === "disk") return <><DiskAnalyzer onClose={() => void navigate(null)}/>{standaloneError}{transitionNotice}</>;
  if (active === "windows") return <><ZoneEditor onClose={() => void navigate(null)}/>{standaloneError}{transitionNotice}</>;
  return <main className="min-h-screen bg-[#0b0b0d] text-[#f4f4f5]">
    <div className="shell mx-auto max-w-[1100px] px-6 pb-12 pt-8 md:px-12 md:pt-12">
      <header className="flex items-center justify-between gap-4 border-b border-white/[0.09] pb-7">
        <div className="flex items-center gap-3.5"><div className="brand-icon"><Box size={23} strokeWidth={1.8}/></div><div><div className="flex items-center gap-2"><h1 className="text-xl font-semibold tracking-tight">KUtilities</h1><span className="version">EARLY ACCESS</span></div><p className="mt-0.5 text-[13px] text-zinc-500">Rust-powered Windows productivity suite</p></div></div>
        <div className="hidden items-center gap-2 text-xs text-zinc-500 sm:flex"><span className="status-dot"/> Windows desktop</div>
      </header>
      <section className="intro"><div className="eyebrow"><Sparkles size={13}/> YOUR EVERYDAY TOOLKIT</div><h2>Everything you need,<br/><span>one place.</span></h2><p>เครื่องมือเล็ก ๆ ที่ช่วยให้ทุกวันของคุณง่ายขึ้น</p></section>
      <div className="mb-4 flex items-end justify-between"><div><h3 className="text-sm font-semibold text-zinc-200">เครื่องมือทั้งหมด</h3><p className="mt-1 text-xs text-zinc-500">เลือกเครื่องมือเพื่อเริ่มใช้งาน</p></div><span className="text-xs text-zinc-600">{tools.length} utilities</span></div>
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {tools.map(tool => <button key={tool.id} onClick={() => open(tool.id)} className="tool-card group text-left" aria-label={`${tool.name}${tool.ready ? "" : " (อยู่ระหว่างพัฒนา)"}`}><div className="flex items-start justify-between"><div className="tool-icon"><tool.icon size={20} strokeWidth={1.7}/></div>{!tool.ready && <span className="soon">SOON</span>}{tool.ready && <span className="card-arrow">↗</span>}</div><div className="mt-4 text-sm font-semibold text-zinc-100">{tool.name}</div><div className="mt-1 text-xs text-zinc-500">{tool.description}</div></button>)}
      </div>
      <footer className="mt-8 flex flex-wrap items-center justify-between gap-3 border-t border-white/[0.07] pt-5 text-xs text-zinc-600"><span>สร้างด้วย Rust + Tauri</span><span>v0.1.0 · Made for Windows</span></footer>
    </div>
    {transitionNotice}
    {selected && <div className="overlay" onMouseDown={e => { if (e.target === e.currentTarget) void navigate(null); }}><section className={active === "macro" ? "dialog macro-dialog" : "dialog"} role="dialog" aria-modal="true" aria-labelledby="dialog-title"><div className="flex items-start justify-between gap-4 border-b border-white/[0.08] pb-5"><div className="flex items-center gap-3"><div className="tool-icon"><selected.icon size={20}/></div><div><h2 id="dialog-title" className="font-semibold">{selected.name}</h2><p className="mt-1 text-xs text-zinc-500">{selected.description}</p></div></div><button className="close" onClick={() => void navigate(null)} aria-label="ปิด"><X size={18}/></button></div>
      <div className="pt-5">
        {active === "launcher" && <><p className="hint">ค้นหาและเปิดแอป Windows จากรายการที่รองรับ</p><input className="field mb-3" value={query} onChange={e => setQuery(e.target.value)} placeholder="ค้นหาแอป เช่น Notepad" autoFocus/>{calculate(query) !== null && <div className="stat mb-3"><div className="text-xs text-zinc-500">ผลการคำนวณ</div><div className="mt-1 text-lg font-semibold">{calculate(query)}</div></div>}<div className="grid grid-cols-2 gap-2">{[["notepad","Notepad"],["calculator","Calculator"],["explorer","File Explorer"],["task-manager","Task Manager"]].filter(([,label]) => label.toLowerCase().includes(query.toLowerCase())).map(([id,label]) => <button className="option" disabled={busy} key={id} onClick={() => void action(async () => { await call("launch_tool", {tool:id}); setMessage(`เปิด ${label} แล้ว`); })}><AppWindow size={16}/>{label}<ExternalLink size={14} className="ml-auto text-zinc-600"/></button>)}</div><p className="mt-4 text-xs text-zinc-500">รองรับการคำนวณ + − × ÷ โดยพิมพ์ + - * / · เปิดทางลัดเพื่อเรียก Launcher จากโปรแกรมอื่นขณะที่หน้านี้ยังเปิดอยู่</p><button className="secondary mt-3" disabled={busy} onClick={()=>void action(async()=>{await call("set_launcher_hotkey",{enabled:!hotkey});setHotkey(!hotkey);setMessage(hotkey?"ปิดทางลัดแล้ว":"เปิด Ctrl + Shift + Space แล้ว")})}>{hotkey?"ปิด":"เปิด"} Ctrl + Shift + Space</button><LauncherSearch/></>}
        {active === "clipboard" && <ClipboardPanel/>}
        {active === "macro" && <MacroPanel/>}
        {active && (["clicker","ocr","media","network","ai"] as string[]).includes(active) && <ToolPanels key={active} kind={active as "clicker"|"ocr"|"media"|"network"|"ai"}/>}
        {active === "capture" && <><p className="hint">เปิดเครื่องมือจับภาพหน้าจอของ Windows แล้วเลือกบริเวณที่ต้องการจับภาพ</p><button className="primary" disabled={busy} onClick={() => void action(async () => { await call("launch_tool", {tool:"screen-capture"}); setMessage("ส่งคำสั่งเปิดเครื่องมือจับภาพแล้ว"); })}><Scan size={15}/> เปิด Screen Snipping</button><button className="secondary ml-2" onClick={()=>open("ocr")}>อ่านข้อความจากภาพที่จับ</button></>}
        {active === "files" && <><p className="hint">วางข้อความเพื่อนับจำนวนอักขระ คำ บรรทัด และไบต์ UTF-8</p><textarea className="input" value={text} onChange={e => { setText(e.target.value); setStats(null); }} placeholder="วางหรือพิมพ์ข้อความที่นี่..."/><button className="primary mt-3" disabled={busy} onClick={() => void action(async () => setStats(await call<Stats>("analyze_text", {text})))}><FileText size={15}/> วิเคราะห์ข้อความ</button>{stats && <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">{[["อักขระ",stats.characters],["คำ",stats.words],["บรรทัด",stats.lines],["ไบต์",stats.bytes]].map(([label,value]) => <div className="stat" key={label}><div className="text-xs text-zinc-500">{label}</div><div className="mt-1 text-lg font-semibold">{value}</div></div>)}</div>}<p className="mt-3 text-xs leading-relaxed text-zinc-600">นับคำโดยแบ่งตามช่องว่าง จึงอาจไม่ตรงกับการตัดคำภาษาไทย</p><FileCleanup/></>}
        {active === "monitor" && <><p className="hint">รีเฟรชทุก 3 วินาทีขณะเปิดหน้านี้ · Network เป็นความเร็วเฉลี่ยในช่วงเก็บตัวอย่าง</p>{snapshot ? <><div className="grid grid-cols-2 gap-3"><div className="stat"><div className="text-xs text-zinc-500">CPU</div><div className="mt-2 text-2xl font-semibold">{snapshot.cpu_percent.toFixed(1)}%</div></div><div className="stat"><div className="text-xs text-zinc-500">Memory</div><div className="mt-2 text-2xl font-semibold">{formatBytes(snapshot.used_memory)}</div><div className="mt-1 text-xs text-zinc-500">จาก {formatBytes(snapshot.total_memory)}</div></div></div><h3 className="mb-2 mt-5 text-sm font-semibold">GPU</h3><div className="space-y-2">{snapshot.gpus.length ? snapshot.gpus.map((gpu,index) => <div className="result-row" key={index}><span>{gpu.name}</span><span>{gpu.percent.toFixed(1)}% · {gpu.used_mb} / {gpu.total_mb} MB</span></div>) : <p className="text-xs text-zinc-500">ไม่พบข้อมูล NVIDIA GPU</p>}</div><h3 className="mb-2 mt-5 text-sm font-semibold">Disks</h3><div className="space-y-2">{snapshot.disks.map((disk,index) => <div className="result-row" key={index}><span>{disk.mount} <span className="text-zinc-500">{disk.name}</span></span><span>{formatBytes(disk.total - disk.available)} / {formatBytes(disk.total)}</span></div>)}</div><h3 className="mb-2 mt-5 text-sm font-semibold">Network</h3><div className="space-y-2">{snapshot.networks.map((net,index) => <div className="result-row" key={index}><span className="break-all">{net.name}</span><span className="shrink-0">↓ {formatBytes(net.received_per_second)}/s · ↑ {formatBytes(net.sent_per_second)}/s</span></div>)}</div><h3 className="mb-2 mt-5 text-sm font-semibold">Processes · ใช้หน่วยความจำสูงสุด</h3><div className="space-y-2">{snapshot.processes.map(process => <div className="result-row" key={process.pid}><span className="min-w-0 break-all">{process.name} <span className="text-zinc-500">#{process.pid}</span></span><span className="shrink-0">{formatBytes(process.memory)} · CPU {process.cpu_percent.toFixed(1)}%</span></div>)}</div><p className="mt-4 text-xs text-zinc-500">ข้อมูล GPU ใช้ nvidia-smi และรองรับ NVIDIA ที่ติดตั้งไดรเวอร์</p></> : !error && <p className="text-sm text-zinc-500">กำลังอ่านข้อมูล...</p>}</>}
        {!selected.ready && <div className="planned"><div className="planned-icon"><Command size={23}/></div><h3 className="mt-4 font-semibold">กำลังวางแผนพัฒนา</h3><p className="mt-2 text-sm leading-relaxed text-zinc-500">ฟีเจอร์นี้ยังไม่พร้อมใช้งาน</p><ul className="mt-4 space-y-2 text-sm text-zinc-400">{roadmap[selected.id]?.map(item => <li key={item}>• {item}</li>)}</ul></div>}
        {message && <p className="feedback success"><Check size={15}/>{message}</p>}{error && <p className="feedback error" role="alert">{error}</p>}
      </div></section></div>}
  </main>;
}

createRoot(document.getElementById("root")!).render(<React.StrictMode><App/></React.StrictMode>);
