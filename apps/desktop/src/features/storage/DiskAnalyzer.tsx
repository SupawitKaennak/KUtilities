import { sessionCache } from "../../shared/cache/session-cache";
import { getLanguage } from "../../shared/preferences/preference-store";
import { stoppedTool } from "../../shared/background/background-actions";
import { t } from "../../shared/preferences/preference-store";
import { PreferencesControls } from "../../shared/preferences/preferences";
import { useContext, useEffect, useRef, useState } from "react";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { WheelModeContext } from "../../shared/runtime/wheel-context";
import { mergeDiskPage, type DiskEntry as Entry, type DiskTile as Tile, type DiskPage as Page } from "./disk-pages";
import { ArrowLeft, ChevronRight, File, Folder, HardDrive, RefreshCw, Square, X, Trash2, RotateCcw } from "lucide-react";

type Drive = {name:string;mount:string;total:number;available:number};
type Progress = {files:number;directories:number;bytes:number;skipped:number;cancelled:boolean;stage:number;error:string|null};
type Box = {x:number;y:number;w:number;h:number};
type Weighted<T> = {value:T;weight:number};
const bytes = (n:number) => { if(n<1024)return `${Math.round(n)} B`;const i=Math.min(Math.floor(Math.log(n)/Math.log(1024)),4);return `${(n/1024**i).toFixed(1)} ${["B","KB","MB","GB","TB"][i]}`; };
const percent = (part:number,total:number) => total > 0 ? `${(part/total*100).toFixed(1)}%` : "—";

// Recursive balanced slicing preserves area ratios while avoiding tiny strips.
function partition<T>(items:Weighted<T>[], box:Box):{value:T;box:Box}[] {
  const positive=items.filter(item=>item.weight>0);
  if(!positive.length)return [];
  if(positive.length===1)return [{value:positive[0].value,box}];
  const total=positive.reduce((sum,item)=>sum+item.weight,0);
  let sum=0, cut=1, best=Infinity;
  for(let i=0;i<positive.length-1;i++){sum+=positive[i].weight;const delta=Math.abs(total/2-sum);if(delta<best){best=delta;cut=i+1;}}
  const weight=positive.slice(0,cut).reduce((v,item)=>v+item.weight,0),ratio=weight/total;
  if(box.w>=box.h){const split=box.w*ratio;return [...partition(positive.slice(0,cut),{...box,w:split}),...partition(positive.slice(cut),{...box,x:box.x+split,w:box.w-split})];}
  const split=box.h*ratio;return [...partition(positive.slice(0,cut),{...box,h:split}),...partition(positive.slice(cut),{...box,y:box.y+split,h:box.h-split})];
}
function color(name:string,directory:boolean){
  const ext=name.includes(".")?name.split(".").pop()!.toLowerCase():name;
  let hash=0;for(const ch of ext)hash=(hash*31+ch.charCodeAt(0))>>>0;
  const hues=directory?[26,42,190,220,265,145]:[205,36,145,278,8,60,176];
  return `hsl(${hues[hash%hues.length]} ${directory?50:56}% ${directory?31:37}%)`;
}
function Treemap({page,onSelect}:{page:Page;onSelect:(entry:Entry)=>void}){
  const shown=page.tiles.reduce((sum,t)=>sum+t.size,0);
  type Top = {tile:Tile|null;name:string;size:number};
  const items:Top[]=page.tiles.filter(t=>t.size>0).map(tile=>({tile,name:tile.name,size:tile.size}));
  if(page.current.size>shown)items.push({tile:null,name:t("อื่น ๆ ({0} รายการ)", Math.max(0,page.total-page.tiles.length)),size:page.current.size-shown});
  const top=partition(items.map(value=>({value,weight:value.size})),{x:0,y:0,w:1200,h:560});
  if(!top.length)return <div className="disk-empty">{t("ไม่มีข้อมูลขนาดไฟล์สำหรับแสดงแผนผัง")}</div>;
  return <svg className="disk-map" viewBox="0 0 1200 560" preserveAspectRatio="none" aria-label={t("แผนผังพื้นที่ตามขนาดไฟล์และโฟลเดอร์")}>
    {top.map(({value,box},i)=>{
      const tile=value.tile; const sub=tile?.children??[];const subSum=sub.reduce((a,b)=>a+b.size,0);
      const subItems:{entry:Entry|null;name:string;size:number}[]=sub.filter(e=>e.size>0).map(entry=>({entry,name:entry.name,size:entry.size}));
      if(tile && tile.size>subSum && sub.length)subItems.push({entry:null,name:t("รายการอื่น ๆ"),size:tile.size-subSum});
      const inner=box.w>45&&box.h>35?partition(subItems.map(value=>({value,weight:value.size})),{x:box.x+2,y:box.y+17,w:Math.max(0,box.w-4),h:Math.max(0,box.h-19)}):[];
      const select=(e:Entry|null)=>{if(e)onSelect(e);};
      return <g key={tile?.id??`other-${i}`}><g role={tile?"button":undefined} tabIndex={tile?0:undefined} onClick={()=>select(tile)} onKeyDown={event=>{if((event.key==="Enter"||event.key===" ")&&tile){event.preventDefault();select(tile);}}}>
        <title>{value.name} · {bytes(value.size)}{tile?.directory?t(" · เปิดโฟลเดอร์"):""}</title><rect x={box.x} y={box.y} width={Math.max(0,box.w-1)} height={Math.max(0,box.h-1)} fill={color(value.name,!!tile?.directory)} stroke="#101015" strokeWidth="2"/>
        {box.w>65&&box.h>23&&<text x={box.x+5} y={box.y+12} className="map-label">{value.name.slice(0,Math.max(5,Math.floor(box.w/7)))} {box.w>130?`· ${bytes(value.size)}`:""}</text>}
      </g>{inner.map(({value:child,box:b},j)=><g key={child.entry?.id??j} role={child.entry?"button":undefined} tabIndex={child.entry?0:undefined} onClick={event=>{event.stopPropagation();select(child.entry);}} onKeyDown={event=>{if((event.key==="Enter"||event.key===" ")&&child.entry){event.preventDefault();event.stopPropagation();select(child.entry);}}}><title>{child.name} · {bytes(child.size)}</title><rect x={b.x} y={b.y} width={Math.max(0,b.w-1)} height={Math.max(0,b.h-1)} fill={color(child.name,!!child.entry?.directory)} stroke="#16161b" strokeWidth="1.4"/>{b.w>72&&b.h>26&&<text x={b.x+4} y={b.y+12} className="map-label">{child.name.slice(0,Math.max(5,Math.floor(b.w/7)))}</text>}</g>)}</g>;
    })}
  </svg>;
}
export default function DiskAnalyzer({onClose,onStorage}:{onClose:()=>void;onStorage:(tool:"clean"|"recovery",drive:string)=>void}){
 const call=useToolCall();
 const wheelMode=useContext(WheelModeContext);
  const [drives,setDrives]=useState<Drive[]>([]);const [selectedDrive,setSelectedDrive]=useState("");
  const [scanTime,setScanTime]=useState<number|null>(null);const [progress,setProgress]=useState<Progress|null>(null);const [page,setPage]=useState<Page|null>(null);
  const [selectedFile,setSelectedFile]=useState<Entry|null>(null);const [error,setError]=useState("");const [starting,setStarting]=useState(false);const [loadingPage,setLoadingPage]=useState(false);
  const revision=useRef(0);const job=useRef<number|null>(null);const timer=useRef<ReturnType<typeof setTimeout>|null>(null);const request=useRef(0);
  const clearTimer=()=>{if(timer.current!==null)clearTimeout(timer.current);timer.current=null;};
  const loadPage=async(id:number,node:number,offset:number,append=false)=>{
    const token=++request.current;setLoadingPage(true);
    try{const value=await call<Page>("disk_scan_page",{id,node,offset,includeTiles:!append});if(token!==request.current)return null;setPage(old=>mergeDiskPage(old,value,append));if(!append&&wheelMode)sessionCache.set("Disk Analyzer","last-node",{id,node},24*60*60*1000);setSelectedFile(null);return value;}
    catch(e){if(token===request.current)setError(String(e));}finally{if(token===request.current)setLoadingPage(false);}
  };
  const attach=(id:number,token:number)=>{
    job.current=id;const saved=sessionCache.get<{id:number;at:number}>("Disk Analyzer","scan-time");setScanTime(saved?.id===id?saved.at:null);setStarting(false);
    const poll=async()=>{try{const status=await call<Progress>("disk_scan_progress",{id});if(token!==revision.current)return;setProgress(status);if(status.stage===2){if(status.error)setError(status.error);else{const saved=wheelMode?sessionCache.get<{id:number;node:number}>("Disk Analyzer","last-node"):undefined;await loadPage(id,saved?.id===id?saved.node:0,0)}}else timer.current=setTimeout(poll,700)}catch(e){if(token===revision.current)setError(String(e))}};
    void poll();
  };
  const start=async(path:string)=>{
    const token=++revision.current;clearTimer();request.current++;setPage(null);setProgress(null);setError("");setSelectedFile(null);setSelectedDrive(path);setStarting(true);
    const old=job.current;job.current=null;if(old!==null)void call("release_disk_scan",{id:old}).catch(()=>{});
    try{
      const id=await call<number>("start_disk_scan",{path});
      if(token!==revision.current){void call("release_disk_scan",{id}).catch(()=>{});return;}
      sessionCache.set("Disk Analyzer","scan-time",{id,at:Date.now()},24*60*60*1000);attach(id,token);
    }catch(e){if(token===revision.current){setError(String(e));setStarting(false);}}
  };
  useEffect(()=>{
    let disposed=false;
    void Promise.all([call<Drive[]>("list_disks"),call<{id:number;path:string}|null>("current_disk_scan")]).then(([found,current])=>{if(disposed)return;const available=found.filter(d=>d.total>0);setDrives(available);if(!available.length){setError(t("ไม่พบไดรฟ์ที่พร้อมใช้งาน"));return;}if(current&&available.some(d=>d.mount===current.path)){setSelectedDrive(current.path);attach(current.id,++revision.current);return}const first=available.find(d=>/^c:\\?$/i.test(d.mount))??available[0];void start(first.mount);}).catch(e=>{if(!disposed)setError(String(e));});
    return()=>{disposed=true;revision.current++;request.current++;clearTimer();job.current=null;};
  },[]);
  useEffect(()=>{const stopped=(event:Event)=>{if(!stoppedTool(event,"disk"))return;revision.current++;request.current++;clearTimer();job.current=null;setStarting(false);setProgress(null);setError("")};window.addEventListener("kutilities-background-stopped",stopped);return()=>window.removeEventListener("kutilities-background-stopped",stopped)},[]);
  const active=starting||(progress!==null&&progress.stage!==2);
  const drive=drives.find(item=>item.mount===selectedDrive);
  const goFolder=(node:number)=>{const id=job.current;if(id===null||node===page?.current.id)return;void loadPage(id,node,0)};
  const select=(entry:Entry)=>{if(entry.directory){goFolder(entry.id)}else setSelectedFile(entry);};
  return <div className="disk-screen"><header className="disk-header"><button className="disk-icon-button" onClick={onClose} aria-label={t("กลับหน้าหลัก")}><ArrowLeft size={20}/></button><div><div className="disk-overline">KUTILITIES / STORAGE</div><h1>Disk Analyzer</h1></div><div className="standalone-preferences"><PreferencesControls tool="disk"/></div><button className="disk-icon-button disk-close" onClick={onClose} aria-label={t("ปิด")}><X size={19}/></button></header>
    <div className="disk-content"><div className="disk-title"><div><h2>{t("พื้นที่จัดเก็บของคุณ")}</h2><p>{t("สำรวจพื้นที่ตามโฟลเดอร์และไฟล์ เลือกไดรฟ์เพื่อสแกนอัตโนมัติ")}</p></div><div className="disk-controls"><label className="disk-drive-label">{t("ไดรฟ์")}<select value={selectedDrive} onChange={e=>void start(e.target.value)} disabled={!drives.length} aria-label={t("เลือกไดรฟ์")}>{!drives.length&&<option value="">{t("กำลังค้นหาไดรฟ์…")}</option>}{drives.map((d,i)=><option key={`${d.mount}-${i}`} value={d.mount}>{d.mount} {d.name}</option>)}</select></label>{active?<button className="disk-action secondary" onClick={()=>{if(job.current!==null)void call("cancel_disk_scan",{id:job.current});}} disabled={starting}><Square size={14}/>{t(" หยุด")}</button>:<button className="disk-action primary" onClick={()=>void start(selectedDrive)} disabled={!selectedDrive}><RefreshCw size={14}/>{t(" สแกนอีกครั้ง")}</button>}</div></div>
    <div className="disk-storage-actions"><button className="secondary" onClick={()=>onStorage("clean",selectedDrive)}><Trash2 size={15}/>{t("ทำความสะอาดไฟล์ชั่วคราว")}</button><button className="secondary" onClick={()=>onStorage("recovery",selectedDrive)}><RotateCcw size={15}/>{t("กู้ไฟล์จาก Recycle Bin")}</button></div>
    <div className="disk-cards"><div><span>{t("ความจุทั้งหมด")}</span><strong>{drive?bytes(drive.total):"—"}</strong></div><div><span>{t("ใช้ไปบนไดรฟ์")}</span><strong>{drive?bytes(Math.max(0,drive.total-drive.available)):"—"}</strong><small>{drive?percent(drive.total-drive.available,drive.total):"—"}{t(" ของความจุ")}</small></div><div><span>{t("พื้นที่ว่าง")}</span><strong>{drive?bytes(drive.available):"—"}</strong><small>{drive?percent(drive.available,drive.total):"—"}{t(" ของความจุ")}</small></div><div><span>{t("ขนาดไฟล์ที่สแกนพบ")}</span><strong>{progress?bytes(progress.bytes):"—"}</strong><small>{progress?t("{0} ไฟล์", progress.files.toLocaleString()):t("รอข้อมูล")}</small></div></div>
    <div className="disk-status" role="status"><span className={active?"disk-pulse":"disk-status-dot"}/><span>{starting?t("กำลังเริ่มสแกน…"):progress?(progress.stage===0?t("กำลังสแกนไฟล์และโฟลเดอร์…"):progress.stage===1?t("กำลังจัดเตรียมแผนผัง…"):progress.cancelled?t("หยุดสแกนแล้ว · ผลลัพธ์บางส่วน"):t("สแกนเสร็จแล้ว")) : t("กำลังตรวจสอบไดรฟ์…")}</span>{scanTime&&<span className="disk-status-count">{getLanguage()==="th"?"เริ่มสแกน ":"Scanned from "}{new Date(scanTime).toLocaleString()} · {getLanguage()==="th"?"ข้อมูลอาจเปลี่ยนแล้ว":"data may have changed"}</span>}{progress&&<span className="disk-status-count">{progress.files.toLocaleString()}{t(" ไฟล์ · ")}{progress.directories.toLocaleString()}{t(" โฟลเดอร์ · ข้าม ")}{progress.skipped.toLocaleString()}{t(" รายการ")}</span>}</div>
    {error&&<div className="disk-error" role="alert">{error}</div>}
    {page&&<><div className="disk-breadcrumb">{page.ancestors.map((entry,i)=><span key={entry.id}>{i>0&&<ChevronRight size={14}/>}<button onClick={()=>goFolder(entry.id)}>{entry.name}</button></span>)}</div><div className="disk-panel"><div className="disk-panel-heading"><div><h3>{t("ภาพรวมพื้นที่")}</h3><p>{page.path}{t(" · ขนาดรวม ")}{bytes(page.current.size)}</p></div><span className="disk-caption">{t("กดโฟลเดอร์เพื่อดูรายละเอียด")}</span></div><Treemap page={page} onSelect={select}/><div className="disk-map-caption">{t("แผนผังรวมรายการที่เล็กกว่าไว้ใน “อื่น ๆ” · รายการทั้งหมดดูได้จากตารางด้านล่าง")}</div></div>
      <div className="disk-panel disk-table-panel"><div className="disk-panel-heading"><div><h3>{t("ไฟล์และโฟลเดอร์")}</h3><p>{page.total.toLocaleString()}{t(" รายการ · เรียงจากขนาดมากไปน้อย")}</p></div>{selectedFile&&<span className="disk-caption">{selectedFile.name} · {bytes(selectedFile.size)}</span>}</div><div className="disk-table-wrap"><table className="disk-table"><thead><tr><th>{t("ชื่อ")}</th><th>{t("ขนาด")}</th><th>{t("สัดส่วน")}</th><th>{t("ไฟล์")}</th><th>{t("โฟลเดอร์")}</th></tr></thead><tbody>{page.children.map(entry=><tr key={entry.id} onClick={()=>select(entry)} tabIndex={0} onKeyDown={e=>{if(e.key==="Enter")select(entry);}}><td><span className="disk-entry">{entry.directory?<Folder size={15}/>:<File size={15}/>}<span>{entry.name}</span></span></td><td>{bytes(entry.size)}</td><td>{percent(entry.size,page.current.size)}</td><td>{entry.directory?entry.files.toLocaleString():"—"}</td><td>{entry.directory?entry.directories.toLocaleString():"—"}</td></tr>)}</tbody></table></div>{page.children.length<page.total&&<button className="disk-more" disabled={loadingPage} onClick={()=>job.current!==null&&void loadPage(job.current,page.current.id,page.children.length,true)}>{loadingPage?t("กำลังโหลด…"):t("แสดงเพิ่มเติม ({0} / {1})", page.children.length.toLocaleString(), page.total.toLocaleString())}</button>}{page.total===0&&<div className="disk-empty">{t("ไม่พบไฟล์หรือโฟลเดอร์ในตำแหน่งนี้")}</div>}</div></>}
    <p className="disk-note">{t("ขนาดในแผนผังเป็นขนาดไฟล์เชิงตรรกะ อาจไม่เท่าพื้นที่ใช้จริงบนไดรฟ์ · ไฟล์ที่ไม่มีสิทธิ์เข้าถึงและลิงก์ระบบจะถูกข้าม · ไม่มีการลบหรือแก้ไขไฟล์")}</p></div>
  </div>;
}
