import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState, type PointerEvent } from "react";
import { t } from "../../shared/preferences/preference-store";
import "./screen-overlay.css";

type Point = { x:number; y:number };
const point=(event:PointerEvent<HTMLElement>):Point=>({x:Math.max(0,Math.min(window.innerWidth,event.clientX)),y:Math.max(0,Math.min(window.innerHeight,event.clientY))});

function Selector() {
 const start=useRef<Point|null>(null);
 const [selection,setSelection]=useState<{start:Point;end:Point}|null>(null),[error,setError]=useState("");
 const cancel=()=>void invoke("ocr_overlay_cancel_selection").catch(()=>{});
 useEffect(()=>{const onKey=(event:KeyboardEvent)=>{if(event.key==="Escape")cancel()};window.addEventListener("keydown",onKey);return()=>window.removeEventListener("keydown",onKey)},[]);
 const down=(event:PointerEvent<HTMLElement>)=>{
  if(event.button!==0 || (event.target instanceof Element && event.target.closest("button")))return;
  event.preventDefault();const first=point(event);start.current=first;setSelection({start:first,end:first});setError("");
  try{event.currentTarget.setPointerCapture(event.pointerId)}catch{}
 };
 const move=(event:PointerEvent<HTMLElement>)=>{if(start.current)setSelection({start:start.current,end:point(event)})};
 const up=(event:PointerEvent<HTMLElement>)=>{
  const first=start.current;if(!first)return;start.current=null;const last=point(event);
  const left=Math.min(first.x,last.x)/window.innerWidth,right=Math.max(first.x,last.x)/window.innerWidth;
  const top=Math.min(first.y,last.y)/window.innerHeight,bottom=Math.max(first.y,last.y)/window.innerHeight;
  void invoke("ocr_overlay_select",{selection:{left,top,right,bottom}}).catch(e=>{setError(String(e));setSelection(null)});
 };
 const rect=selection?{left:Math.min(selection.start.x,selection.end.x),top:Math.min(selection.start.y,selection.end.y),width:Math.abs(selection.end.x-selection.start.x),height:Math.abs(selection.end.y-selection.start.y)}:null;
 return <main className="ocr-select-screen" onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={()=>{start.current=null;setSelection(null)}}>
  <div className="ocr-select-hint"><span>{t("ลากเพื่อเลือกพื้นที่แปล · Esc เพื่อยกเลิก")}</span><button onClick={cancel}>{t("ยกเลิก")}</button></div>
  {error&&<div className="ocr-select-error" role="alert">{error}</div>}
  {rect&&<div className="ocr-select-rect" style={rect}/>}
 </main>;
}

function OverlayImage(){
 const [image,setImage]=useState("");
 useEffect(()=>{let alive=true;void invoke<string>("ocr_overlay_image").then(value=>{if(alive)setImage(value)}).catch(()=>{});return()=>{alive=false}},[]);
 return image?<img className="ocr-screen-image" src={image} alt="" draggable={false}/>:null;
}

function Controls(){
 const [status,setStatus]=useState("processing");
 const [sending,setSending]=useState(false);
 useEffect(()=>{let alive=true;let unlisten:(()=>void)|undefined;void (async()=>{const stop=await listen<string>("ocr-overlay-status",event=>{if(alive)setStatus(event.payload)});if(!alive){stop();return}unlisten=stop;const current=await invoke<string>("ocr_overlay_get_status");if(alive)setStatus(current)})().catch(()=>{});return()=>{alive=false;unlisten?.()}},[]);
 const action=(value:"retry"|"close")=>{if(sending)return;setSending(true);void invoke("ocr_overlay_action",{action:value}).catch(()=>setSending(false))};
 const label=status==="processing"?t("กำลังแปลพื้นที่หน้าจอ…"):status==="done"?t("แปลพื้นที่หน้าจอแล้ว"):status==="empty"?t("ไม่พบข้อความในพื้นที่ที่เลือก"):status;
 return <main className="ocr-overlay-controls"><span role="status" title={label}>{label}</span><div><button disabled={sending} onClick={()=>action("retry")}>{t("เลือกพื้นที่ใหม่")}</button><button disabled={sending} onClick={()=>action("close")} aria-label={t("ปิด overlay")}>×</button></div></main>;
}

export default function ScreenOverlay({mode}:{mode:string}) {
 if(mode==="select")return <Selector/>;
 if(mode==="image")return <OverlayImage/>;
 if(mode==="controls")return <Controls/>;
 return null;
}
