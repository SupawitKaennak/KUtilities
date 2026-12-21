import { sessionCache } from "../../shared/cache/session-cache";
import { DependencyNotice } from "../../shared/dependencies/DependencyNotice";
import { stoppedTool } from "../../shared/background/background-actions";
import { t } from "../../shared/preferences/preference-store";
import { useCallback, useEffect, useRef, useState } from "react";
import { useToolInvoke, type ToolInvoke } from "../../shared/runtime/tool-runtime";
import { ThumbnailQueue } from "./clipboard-thumbnails";
import { ArrowDownToLine, ArrowUpFromLine, Clipboard, Image, MoreHorizontal, Pin, Search, Trash2 } from "lucide-react";

const thumbnailQueue=new ThumbnailQueue(2);
let thumbnailGeneration=0;
const invalidateThumbnails=()=>{thumbnailGeneration++;sessionCache.clear("Clipboard")};
const toDataUrl=(data:ArrayBuffer)=>new Promise<string>((resolve,reject)=>{const reader=new FileReader();reader.onerror=()=>reject(new Error("Cannot read thumbnail"));reader.onload=()=>resolve(String(reader.result));reader.readAsDataURL(new Blob([data],{type:"image/png"}))});
type Item={id:number;kind:string;text:string;width:number;height:number;created_at:string;category:string;pinned:boolean};
type WatchStatus={enabled:boolean;error:string|null};
function ClipboardImage({id,width,height,invoke}:{id:number;width:number;height:number;invoke:ToolInvoke}){
 const [src,setSrc]=useState("");const [failed,setFailed]=useState(false);const [visible,setVisible]=useState(false);const holder=useRef<HTMLDivElement>(null);
 useEffect(()=>{const element=holder.current;if(!element)return;if(typeof IntersectionObserver==="undefined"){setVisible(true);return}const observer=new IntersectionObserver(entries=>{if(entries.some(entry=>entry.isIntersecting)){setVisible(true);observer.disconnect()}},{rootMargin:"100px"});observer.observe(element);return()=>observer.disconnect()},[]);
 useEffect(()=>{if(!visible)return;let alive=true;const generation=thumbnailGeneration;const key=String(id),cached=sessionCache.get<string>("Clipboard",key);if(cached){setSrc(cached);return}const cancel=thumbnailQueue.schedule(async()=>{try{const data=await invoke<ArrayBuffer>("clipboard_history_thumbnail",{id});const url=await toDataUrl(data);if(!alive||generation!==thumbnailGeneration)return;sessionCache.set("Clipboard",key,url,10*60*1000);setSrc(url)}catch{if(alive)setFailed(true)}});return()=>{alive=false;cancel()}},[id,invoke,visible]);
 return <div ref={holder} className="clipboard-preview">{failed?<div className="clipboard-image-placeholder"><Image size={18}/>{t("แสดงภาพตัวอย่างไม่ได้")}</div>:src?<img className="clipboard-image" src={src} alt={t("ภาพจากคลิปบอร์ด {0} × {1}",width,height)}/>:<div className="clipboard-image-placeholder"><Image size={18}/>{t("กำลังโหลด…")}</div>}</div>;
}
export default function ClipboardPanel(){
 const invoke=useToolInvoke();
 const [text,setText]=useState("");const [query,setQuery]=useState("");const [items,setItems]=useState<Item[]>([]);const [watch,setWatch]=useState(false);const [watchError,setWatchError]=useState("");const [error,setError]=useState("");const [message,setMessage]=useState("");const [busy,setBusy]=useState(false);const [filter,setFilter]=useState("all");const [models,setModels]=useState<string[]>([]);const [model,setModel]=useState("");const [target,setTarget]=useState("Thai");const [selected,setSelected]=useState<number|null>(null);
 const request=useRef(0);const mounted=useRef(false);
 const refresh=useCallback(async(q:string)=>{const seq=++request.current;const result=await invoke<Item[]>("clipboard_history_list",{query:q});if(mounted.current&&seq===request.current)setItems(result)},[invoke]);
 const refreshWatch=useCallback(async()=>{const result=await invoke<WatchStatus>("clipboard_watch_status");if(mounted.current){setWatch(result.enabled);setWatchError(result.error??"")}},[invoke]);
 const run=async(fn:()=>Promise<void>)=>{setBusy(true);setError("");setMessage("");try{await fn()}catch(e){if(mounted.current)setError(String(e))}finally{if(mounted.current)setBusy(false)}};
 useEffect(()=>{mounted.current=true;return()=>{mounted.current=false;request.current++}},[]);
 useEffect(()=>{void refresh(query).catch(e=>{if(mounted.current)setError(String(e))})},[query,refresh]);
 useEffect(()=>{void refreshWatch().catch(e=>{if(mounted.current)setError(String(e))});const onStopped=(event:Event)=>{if(stoppedTool(event,"clipboard"))void refreshWatch().catch(()=>{})};window.addEventListener("kutilities-background-stopped",onStopped);return()=>window.removeEventListener("kutilities-background-stopped",onStopped)},[refreshWatch]);
 useEffect(()=>{if(!watch)return;const timer=setInterval(()=>{void refresh(query).catch(e=>{if(mounted.current)setError(String(e))});void refreshWatch().catch(()=>{})},1500);return()=>clearInterval(timer)},[watch,query,refresh,refreshWatch]);
 const visible=items.filter(item=>filter==="all"||item.category===filter);
 const copy=(item:Item)=>void run(async()=>{await invoke("clipboard_history_restore",{id:item.id});setSelected(item.id);if(item.kind==="text")setText(item.text);setMessage(t("คัดลอกแล้ว สามารถวางในโปรแกรมที่ต้องการ"))});
 const pin=(item:Item)=>void run(async()=>{await invoke("clipboard_history_pin",{id:item.id,pinned:!item.pinned});await refresh(query)});
 const remove=(item:Item)=>void run(async()=>{await invoke("clipboard_history_delete",{id:item.id});invalidateThumbnails();if(selected===item.id)setSelected(null);await refresh(query)});
 const clear=()=>{if(!window.confirm(t("ล้างรายการที่ไม่ได้ปักหมุดทั้งหมดหรือไม่? รายการที่ปักหมุดจะยังอยู่")))return;void run(async()=>{await invoke("clipboard_history_clear");invalidateThumbnails();setSelected(null);await refresh(query);setMessage(t("ล้างรายการที่ไม่ได้ปักหมุดแล้ว"))})};
 return <div className="clipboard-panel">
  <p className="clipboard-intro">{t("ประวัติที่ KUtilities เก็บในเครื่อง ไม่ได้เข้ารหัส · เปิดติดตามเพื่อเก็บข้อความและภาพอัตโนมัติ")}</p>
  <label className="clipboard-watch"><input type="checkbox" checked={watch} disabled={busy} onChange={e=>{const enabled=e.target.checked;void run(async()=>{await invoke("clipboard_watch_set",{enabled});await refreshWatch();await refresh(query)})}}/><span>{t("เก็บคลิปบอร์ดอัตโนมัติ")}</span></label>
  {watch&&watchError&&<p className="feedback error" role="alert">{t("ติดตามคลิปบอร์ดไม่สำเร็จ กำลังลองใหม่: {0}",watchError)}</p>}
  <div className="clipboard-heading"><div><h3><Clipboard size={16}/> {t("ประวัติคลิปบอร์ด")}</h3><p>{t("เลือกข้อความหรือภาพเพื่อคัดลอกกลับ")}</p></div><button className="secondary clipboard-clear" disabled={busy} onClick={clear}>{t("ล้างประวัติ")}</button></div>
  <div className="clipboard-filters"><label className="clipboard-search"><Search size={15}/><input value={query} onChange={e=>setQuery(e.target.value)} placeholder={t("ค้นหาประวัติข้อความ")} aria-label={t("ค้นหาประวัติข้อความ")}/></label><select className="tool-select" value={filter} onChange={e=>setFilter(e.target.value)} aria-label={t("หมวดหมู่")}><option value="all">{t("ทุกหมวดหมู่")}</option><option value="general">{t("ทั่วไป")}</option><option value="work">{t("งาน")}</option><option value="personal">{t("ส่วนตัว")}</option></select></div>
  <div className="clipboard-history-list" aria-label={t("รายการประวัติคลิปบอร์ด")}>
   {visible.map(item=><article className={`clipboard-card ${selected===item.id?"selected":""}`} key={item.id}>
    <button className="clipboard-card-copy" disabled={busy} onClick={()=>copy(item)} aria-label={item.kind==="text"?t("คัดลอกข้อความ: {0}",item.text.slice(0,80)):t("คัดลอกภาพ {0} × {1}",item.width,item.height)}>
     {item.kind==="image"?<ClipboardImage id={item.id} width={item.width} height={item.height} invoke={invoke}/>:<span className="clipboard-card-text">{item.text}</span>}
     <small>{item.kind==="image"?`${item.width} × ${item.height} · `:""}{item.created_at}</small>
    </button>
    <div className="clipboard-card-actions"><details className="clipboard-item-menu"><summary aria-label={t("ตัวเลือกรายการ")} title={t("ตัวเลือกรายการ")}><MoreHorizontal size={17}/></summary><div className="clipboard-item-options"><label>{t("หมวดหมู่")}<select className="history-category" value={item.category} disabled={busy} onChange={e=>void run(async()=>{await invoke("clipboard_history_category",{id:item.id,category:e.target.value});await refresh(query)})}><option value="general">{t("ทั่วไป")}</option><option value="work">{t("งาน")}</option><option value="personal">{t("ส่วนตัว")}</option></select></label><button disabled={busy} onClick={()=>remove(item)}><Trash2 size={14}/>{t("ลบรายการ")}</button></div></details><button className={`clipboard-pin ${item.pinned?"active":""}`} disabled={busy} onClick={()=>pin(item)} aria-pressed={item.pinned} aria-label={t(item.pinned?"เลิกปักหมุด":"ปักหมุด")} title={t(item.pinned?"เลิกปักหมุด":"ปักหมุด")}><Pin size={16} fill={item.pinned?"currentColor":"none"}/></button></div>
   </article>)}
   {!visible.length&&<div className="clipboard-empty"><Clipboard size={21}/><strong>{t("ยังไม่มีรายการคลิปบอร์ด")}</strong><span>{t("เปิดติดตามหรือกดเก็บคลิปบอร์ดเพื่อเริ่มต้น")}</span></div>}
  </div>
  <div className="clipboard-footer"><span>{t("สูงสุด 50 รายการ · ภาพไม่เกิน 32 MB (RGBA)")}</span><button className="secondary" disabled={busy} onClick={()=>void run(async()=>{const changed=await invoke<boolean>("clipboard_history_capture");await refresh(query);setMessage(changed?t("เก็บคลิปบอร์ดแล้ว"):t("ไม่มีข้อมูลใหม่ หรือรายการปักหมุดเต็ม"))})}><ArrowDownToLine size={14}/>{t("เก็บคลิปบอร์ด")}</button></div>
  <details className="clipboard-extra"><summary>{t("เครื่องมือข้อความและแปลภาษา")}</summary><DependencyNotice owner="clipboard" items={[{id:"ollama",name:"Ollama",purpose:"แปลข้อความด้วยโมเดลในเครื่อง"}]}/><textarea className="input mt-3" value={text} onChange={e=>setText(e.target.value)} placeholder={t("พิมพ์ข้อความที่ต้องการคัดลอก...")}/><button className="secondary mt-2" disabled={busy||!text.trim()} onClick={()=>void run(async()=>{await invoke("write_clipboard",{text});await invoke("clipboard_history_save_text",{text});await refresh(query);setMessage(t("คัดลอกและเก็บข้อความแล้ว"))})}><ArrowUpFromLine size={14}/>{t("คัดลอกข้อความ")}</button><div className="tool-section"><h3>{t("แปลข้อความด้วยโมเดลในเครื่อง")}</h3><p className="mt-2 text-xs text-zinc-500">{t("การแปลในหน้านี้ต้องเปิดบริการ Ollama แยกจาก KUtilities ไว้ก่อน")}</p><div className="mt-2 flex gap-2"><select className="tool-select min-w-0 flex-1" value={model} onChange={e=>setModel(e.target.value)}><option value="">{t("เลือกโมเดล")}</option>{models.map(m=><option key={m}>{m}</option>)}</select><button className="secondary" disabled={busy} onClick={()=>void run(async()=>{const value=await invoke<string[]>("ai_models");setModels(value);setModel(value[0]??"");if(!value.length)setMessage(t("ไม่พบโมเดลในเครื่อง"))})}>{t("โหลดโมเดล")}</button></div><div className="mt-2 flex gap-2"><select className="tool-select flex-1" value={target} onChange={e=>setTarget(e.target.value)}><option value="Thai">{t("ภาษาไทย")}</option><option value="English">{t("ภาษาอังกฤษ")}</option></select><button className="primary" disabled={busy||!model||!text.trim()} onClick={()=>void run(async()=>{setText(await invoke<string>("ai_ask",{model,prompt:`Translate the following text into ${target}. Return only the translation:\n\n${text}`}));setMessage(t("แปลข้อความแล้ว"))})}>{busy?t("กำลังแปล..."):t("แปลข้อความ")}</button></div></div></details>
  {message&&<p className="feedback success" role="status">{message}</p>}{error&&<p className="feedback error" role="alert">{error}</p>}
 </div>;
}
