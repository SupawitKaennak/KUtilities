import { flushKeySaves } from "../features/ai/assistant-store";
import { flushTranslationKeys, readTranslationConfig } from "../features/ocr/translation-store";
import { readOcrLanguages } from "../features/ocr/language-preferences";
import { overlaySnapshot, startScreenOverlay } from "../features/ocr/screen-overlay-session";
import { getInpaintWorkspace } from "../features/ocr/inpaint-workspace";
import { MiniToolbar } from "./components/MiniToolbar";
import { HomeDashboard } from "./components/HomeDashboard";
import { ToolDialog } from "./components/ToolDialog";
import { ToolContent } from "./ToolContent";
import { t } from "../shared/preferences/preference-store";
import { usePreferences } from "../shared/preferences/preference-store";
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { invoke as rawInvoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toolGate } from "../shared/runtime/tool-gate";
import { useToolbarTooltip } from "./window/toolbar-tooltip";
import { stopAllBackground, useBackground } from "../shared/background/background-context";
import { type ToolId } from "../shared/background/background-status";
import { Command } from "lucide-react";
import { tools } from "./tool-catalog";
import { type ToolbarSection } from "./toolbar-groups";
import type { ToolbarGroup } from "./toolbar-groups";
import { WheelGroupHistory } from "./navigation-history";
import { WheelModeContext } from "../shared/runtime/wheel-context";
import { waitForWheelPaint, waitForWheelViewport } from "./window/wheel-paint";

const roadmap: Partial<Record<ToolId, string[]>> = {
  clicker:["ตั้งช่วงเวลาและหยุดการคลิกอัตโนมัติ"],
  windows:["จัดตำแหน่งและขนาดหน้าต่าง", "บันทึกและเรียกใช้ workspace"],
  ocr:["อ่านข้อความจากภาพ", "แปลภาษาและบันทึกผล"],
  media:["แปลงภาพ วิดีโอ เสียง และเอกสาร", "ประมวลผลหลายไฟล์"],
  macro:["บันทึกเมาส์และคีย์บอร์ด", "สร้างเงื่อนไขและ workflow"],
  network:["วิเคราะห์การเชื่อมต่อและเครือข่าย"],
  ai:["ผู้ช่วย AI และโมเดลแบบออฟไลน์"],
};
function withTimeout<T>(operation:Promise<T>, milliseconds:number):Promise<T> {
  return new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(new Error(t("การดำเนินการใช้เวลานานเกินไป กรุณาลองอีกครั้ง"))),milliseconds);
    operation.then(value=>{clearTimeout(timer);resolve(value)},error=>{clearTimeout(timer);reject(error)});
  });
}
export default function App() {
  usePreferences();
  const background=useBackground();
  const [active, setActive] = useState<ToolId | null>(null);
  const [storageDrive,setStorageDrive]=useState("");
  const [section,setSection]=useState<ToolbarSection|undefined>();
  const [barMode, setBarMode] = useState<"vertical" | "horizontal" | null>(null);
  const [wheelExpanded,setWheelExpanded]=useState(false);
  const [wheelClosing,setWheelClosing]=useState(false);
  const [wheelResizing,setWheelResizing]=useState(false);
  const [wheelGroup,setWheelGroup]=useState<ToolbarGroup|null>(null);
  const wheelGroups=useRef(new WheelGroupHistory<ToolbarGroup>());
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
  const [error, setError] = useState("");
  const selected = tools.find(t => t.id === active);
  useLayoutEffect(()=>{document.documentElement.classList.toggle("wheel-document",!!barMode&&!active);return()=>document.documentElement.classList.remove("wheel-document")},[barMode,active]);
  useEffect(()=>{if(!active)return;const previous=document.body.style.overflow;document.body.style.overflow="hidden";return()=>{document.body.style.overflow=previous}},[active]);
  const navigate = async (next: ToolId | null, exit = false) => {
    if (exit) exitRequested.current = true;
    if (transitionRef.current) return;
    const previous = activeRef.current;
    if (!previous && next && !exitRequested.current) {
      toolGate.startSession(); activeRef.current = next; setActive(next); setError(""); return;
    }
    if (!toolGate.begin()) return;
    transitionRef.current = true; setTransitioning(true);
    try {
      // Unmount the old tool while its gate is still closed, then mount the next one.
      const returningToWheel=!!previous&&!next&&!exitRequested.current&&!!barRef.current;
      flushSync(() => { if(returningToWheel)setWheelResizing(true);activeRef.current = null; setActive(null); });
      toolGate.end(true);
      if (exitRequested.current) {
        // Finish outstanding native calls before final cleanup so they cannot
        // restart automation after it has been stopped. Do not wait forever.
        await withTimeout(toolGate.settle(), 5000);
        await withTimeout(Promise.all([flushKeySaves(),flushTranslationKeys()]), 5000).catch(()=>{});
        if (isTauri()) {
          await withTimeout(stopAllBackground(), 5000);
          await withTimeout(rawInvoke("exit_after_cleanup"), 5000);
        }
        return;
      }
      if (next) { activeRef.current = next; setActive(next); setError(""); }
      else if (previous && barRef.current) {
        if(isTauri()){
          await waitForWheelPaint();
          const viewport={width:window.innerWidth,height:window.innerHeight};
          await withTimeout(rawInvoke("window_display_mode", {mode:barRef.current,pinned:pinnedRef.current,itemCount:tools.length}), 5000);
          await withTimeout(rawInvoke("window_display_mode", {mode:"wheel_open",pinned:pinnedRef.current,itemCount:tools.length}), 5000);
          await waitForWheelViewport(viewport);
        }
        flushSync(()=>{setWheelExpanded(true);setWheelResizing(false)});
      }
    } catch (e) {
      exitRequested.current = false; setError(t("หยุดเครื่องมือไม่สำเร็จ: {0}", String(e)));
    } finally {
      toolGate.end(); transitionRef.current = false; setTransitioning(false);setWheelResizing(false);
      if (exitRequested.current && !exit) void navigate(null, true);
    }
  };
  const setRouteContext=(drive:string,nextSection:ToolbarSection|undefined)=>{setStorageDrive(drive);setSection(nextSection)};
  const clearOtherGroup=(id:ToolId)=>{if(barRef.current&&wheelGroup!==id){wheelGroups.current.clear();setWheelGroup(null)}};
  const open = (id: ToolId) => { if(transitionRef.current)return;clearOtherGroup(id);setRouteContext("",undefined);void navigate(id); };
  const openStorage=(id:"clean"|"recovery",drive:string)=>{if(transitionRef.current)return;clearOtherGroup(id);setRouteContext(drive,undefined);void navigate(id)};
  const back = () => {if(transitionRef.current||barBusyRef.current)return;setError("");void navigate(null)};
  const closePopup=back;
  const changeBar = async (mode: "vertical" | "horizontal" | null) => {
    if (barBusyRef.current || transitionRef.current || activeRef.current) return;
    barBusyRef.current=true; setBarBusy(true); setError("");tooltip.hide();
    try {
      if (isTauri()) await rawInvoke("window_display_mode", {mode:mode ?? "normal",pinned:pinnedRef.current,itemCount:tools.length});
      setWheelExpanded(false);
      wheelGroups.current.clear();setWheelGroup(null);
      barRef.current=mode; setBarMode(mode);
    } catch (e) { setError(t("เปลี่ยนขนาดหน้าต่างไม่สำเร็จ: {0}",String(e))); }
    finally { barBusyRef.current=false; setBarBusy(false); }
  };
  const openFromBar = async (id: ToolId, selectedSection?:ToolbarSection) => {
    if (barBusyRef.current || transitionRef.current) return;
    if (id==="ocr" && selectedSection==="ocr-overlay") {
      tooltip.hide();setError("");
      if(getInpaintWorkspace()?.status==="running"){setError(t("รอให้ SDXL ทำงานเสร็จก่อนเปลี่ยนภาพ"));return;}
      await startScreenOverlay({...readOcrLanguages(),translation:readTranslationConfig()});
      const failure=overlaySnapshot().error;if(failure)setError(failure);
      return;
    }
    barBusyRef.current=true; setBarBusy(true); setError("");tooltip.hide();
    try {
      clearOtherGroup(id);setRouteContext("",selectedSection);
      if (isTauri()) await rawInvoke("window_display_mode", {mode:"popup",pinned:pinnedRef.current,itemCount:tools.length,popupWide:tools.find(tool=>tool.id===id)?.popup!=="standard",anchorMode:barRef.current});
      setWheelExpanded(false);
      await navigate(id);
      if(isTauri())await getCurrentWindow().setFocus();
    } catch (e) { setError(t("เปลี่ยนขนาดหน้าต่างไม่สำเร็จ: {0}",String(e))); }
    finally { barBusyRef.current=false; setBarBusy(false); }
  };
  const toggleWheel = async () => {
    if(barBusyRef.current||transitionRef.current||!barRef.current||activeRef.current)return;
    if(wheelExpanded&&wheelGroup){setWheelGroup(wheelGroups.current.back());return;}
    barBusyRef.current=true;setBarBusy(true);setError("");tooltip.hide();
    const next=!wheelExpanded;
    try {
      if(!next){setWheelClosing(true);if(!window.matchMedia("(prefers-reduced-motion: reduce)").matches)await new Promise(resolve=>setTimeout(resolve,280));}
      if(isTauri()){
        if(next){
          flushSync(()=>setWheelResizing(true));
          await waitForWheelPaint();
        }
        const viewport={width:window.innerWidth,height:window.innerHeight};
        await rawInvoke("window_display_mode",{mode:next?"wheel_open":"horizontal",pinned:pinnedRef.current,itemCount:tools.length});
        await waitForWheelViewport(viewport);
      }
      flushSync(()=>{setWheelExpanded(next);setWheelResizing(false)});
    } catch(e){setError(t("เปลี่ยนขนาดหน้าต่างไม่สำเร็จ: {0}",String(e)));}
    finally{setWheelResizing(false);setWheelClosing(false);barBusyRef.current=false;setBarBusy(false);}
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
  useEffect(() => {
    if (!isTauri()) return;
    let disposed=false;let remove:undefined|(()=>void);
    void listen("open-launcher",()=>{if(transitionRef.current)return;if(barRef.current&&!activeRef.current)void openFromBar("launcher");else if(activeRef.current!=="launcher")void navigate("launcher");}).then(fn=>{if(disposed)fn();else remove=fn;});
    return()=>{disposed=true;remove?.();};
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if(event.key!=="Escape"||event.defaultPrevented)return;if(activeRef.current)back();else if(wheelExpanded)void toggleWheel(); };
    window.addEventListener("keydown", onKey); return () => window.removeEventListener("keydown", onKey);
  }, [wheelExpanded,wheelGroup]);
  useEffect(() => {
    if (!isTauri()) return;
    let disposed=false;let remove:undefined|(()=>void);
    void getCurrentWindow().onCloseRequested(event=>{event.preventDefault();void navigate(null,true);}).then(fn=>{if(disposed)fn();else remove=fn;});
    return()=>{disposed=true;remove?.();};
  }, []);
  const activeStop = active&&background.stopping.has(active)?<div className="background-stop-shield" role="status"><div>{t("กำลังหยุด…")}</div></div>:null;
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
  if (barMode && !active) return <MiniToolbar expanded={wheelExpanded} group={wheelGroup} setGroup={group=>setWheelGroup(wheelGroups.current.select(group))} closing={wheelClosing} resizing={wheelResizing} barBusy={barBusy} transitioning={transitioning} pinned={pinned} error={error} setError={setError} onOpenFromBar={openFromBar} onChangeBar={changeBar} onToggleWheel={toggleWheel} onTogglePin={togglePin} onExit={()=>{tooltip.hide();void navigate(null,true)}} onDragBar={dragBar} tooltip={tooltip} background={background}/>;
  return <main className={`min-h-screen bg-[#0b0b0b] text-[#f4f4f4] ${barMode?"mini-popup":""}`}>
    <HomeDashboard transitioning={transitioning} barBusy={barBusy} onOpen={open} onChangeBar={changeBar} background={background}/>
    {activeStop}
    {!selected && error && <div className="feedback error" role="alert">{error}</div>}
    {selected && <ToolDialog selected={selected} active={active} onClose={closePopup} onBack={barMode?back:undefined} onDragPopup={dragPopup}>
      <div className="pt-5">
        {error && <p className="feedback error" role="alert">{error}</p>}
        <WheelModeContext.Provider value={!!barMode}><ToolContent id={selected.id} drive={storageDrive} section={section} onClose={back} onOpen={open} onStorage={openStorage}/></WheelModeContext.Provider>
        {!selected.ready && <div className="planned"><div className="planned-icon"><Command size={23}/></div><h3 className="mt-4 font-semibold">{t("กำลังวางแผนพัฒนา")}</h3><p className="mt-2 text-sm leading-relaxed text-zinc-500">{t("ฟีเจอร์นี้ยังไม่พร้อมใช้งาน")}</p><ul className="mt-4 space-y-2 text-sm text-zinc-400">{roadmap[selected.id]?.map(item => <li key={item}>• {t(item)}</li>)}</ul></div>}
      </div></ToolDialog>}
  </main>;
}


