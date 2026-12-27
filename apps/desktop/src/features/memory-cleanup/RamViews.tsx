import { useState } from "react";
import { Search, Trash2, RefreshCw, AlertTriangle, ShieldCheck } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";

type MemoryLists={zeroed:number;free:number;modified:number;modified_no_write:number;bad:number;standby:number[]};
export type MemorySnapshot={total:number;available:number;system_cache:number;commit_total:number;commit_limit:number;kernel_paged:number;kernel_nonpaged:number;lists:MemoryLists|null;lists_error:string|null};
export type MemoryProcess={pid:number;name:string;working_set:number|null;virtual_bytes:number|null};
const size=(value:number)=>value>=1024**3?`${(value/1024**3).toFixed(2)} GB`:value>=1024**2?`${(value/1024**2).toFixed(1)} MB`:`${(value/1024).toFixed(0)} KB`;
const display=(value:number|undefined)=>value===undefined?"—":size(value);
const Row=({label,value,description}:{label:string;value:string;description?:string})=><tr><th scope="row">{t(label)}{description&&<small>{t(description)}</small>}</th><td>{value}</td></tr>;

export function MemoryOverview({snapshot:s}:{snapshot:MemorySnapshot|null}){
 const used=s?Math.max(0,s.total-s.available):undefined;
 const standby=s?.lists?.standby.reduce((a,b)=>a+b,0);
 return <>
  <div className="ram-summary">{[["หน่วยความจำที่ไม่พร้อมใช้งาน",used],["หน่วยความจำพร้อมใช้งาน",s?.available],["Standby",standby],["RAM ทั้งหมด",s?.total]].map(([label,value])=><div key={String(label)}><span>{t(String(label))}</span><strong>{display(value as number|undefined)}</strong></div>)}</div>
  <div className="ram-meter" role="progressbar" aria-label={t("หน่วยความจำที่ไม่พร้อมใช้งาน")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={s?Math.round((used??0)/s.total*100):0}><span style={{width:`${s?(used??0)/s.total*100:0}%`}}/></div>
  <div className="ram-grid"><section><h4>{t("สถานะ Physical memory")}</h4><div className="ram-table-wrap"><table className="ram-table"><tbody>
   <Row label="Standby" value={display(standby)} description="แคชที่พร้อมนำกลับมาใช้"/><Row label="Modified" value={display(s?.lists?.modified)} description="ข้อมูลที่รอเขียนกลับ"/><Row label="Modified no-write" value={display(s?.lists?.modified_no_write)}/><Row label="Zeroed" value={display(s?.lists?.zeroed)} description="พร้อมจัดสรรและล้างข้อมูลแล้ว"/><Row label="Free" value={display(s?.lists?.free)} /><Row label="Bad" value={display(s?.lists?.bad)} description="หน้าหน่วยความจำที่ระบบไม่นำมาใช้"/>
  </tbody></table></div>{s&&!s.lists&&<p className="ram-note">{t("Windows ไม่เปิดเผยรายการหน่วยความจำในขณะนี้")} {s.lists_error}</p>}</section>
  <section><h4>{t("รายละเอียดระบบ")}</h4><div className="ram-table-wrap"><table className="ram-table"><tbody>
   <Row label="System cache" value={display(s?.system_cache)}/><Row label="Commit" value={s?`${size(s.commit_total)} / ${size(s.commit_limit)}`:"—"}/><Row label="Kernel paged pool" value={display(s?.kernel_paged)}/><Row label="Kernel nonpaged pool" value={display(s?.kernel_nonpaged)}/>
  </tbody></table></div><p className="ram-note">{t("ตัวเลขบางรายการซ้อนกัน จึงไม่ควรนำมาบวกกัน")}</p></section></div>
  <section className="ram-priorities"><h4>{t("Standby แยกตาม Priority")}</h4><p className="ram-note">{t("Windows เลือกนำหน้าที่มี Priority ต่ำกลับมาใช้ก่อน")}</p><div className="ram-priority-grid">{Array.from({length:8},(_,i)=><div key={i}><span>Priority {i}</span><strong>{display(s?.lists?.standby[i])}</strong></div>)}</div></section>
  <p className="ram-note">{t("ข้อมูลนี้เป็นภาพรวม page lists และไม่ใช่ตาราง Use Counts หรือ File Summary แบบเต็มของ RAMMap")}</p>
 </>;
}

export function MemoryProcesses({processes,error}:{processes:MemoryProcess[]|null;error:string}){
 const [query,setQuery]=useState("");const q=query.trim().toLowerCase();
 const filtered=processes?.filter(p=>p.name.toLowerCase().includes(q)||String(p.pid).includes(q));
 return <section className="ram-processes"><div className="ram-process-heading"><div><h4>{t("หน่วยความจำรายโปรเซส")}</h4><p className="ram-note">{t("เรียงตาม Working Set และอัปเดตทุก 8 วินาที")}</p></div><div className="ram-search"><Search size={15}/><input value={query} onChange={e=>setQuery(e.target.value)} placeholder={t("ค้นหาชื่อหรือ PID")} aria-label={t("ค้นหาชื่อหรือ PID")}/></div></div>
  <div className="ram-process-table"><table className="ram-table"><thead><tr><th>{t("ชื่อโปรเซส")}</th><th>PID</th><th>Working Set</th><th>{t("หน่วยความจำเสมือน")}</th></tr></thead><tbody>{filtered?.map(p=><tr key={p.pid}><td title={p.name}>{p.name}</td><td>{p.pid}</td><td>{display(p.working_set??undefined)}</td><td>{display(p.virtual_bytes??undefined)}</td></tr>)}</tbody></table>{!processes&&!error&&<p className="ram-note">{t("กำลังโหลดเครื่องมือ…")}</p>}{filtered?.length===0&&<p className="ram-note">{t("ไม่พบโปรเซส")}</p>}</div>
  {error&&<p className="feedback error" role="alert">{error}</p>}<p className="ram-note">{t("Working Set อาจมีหน่วยความจำที่แชร์กัน ตัวเลขแต่ละโปรเซสจึงบวกกันไม่ได้ตรงกับ RAM ที่ใช้ทั้งหมด")} {t("หน่วยความจำเสมือนคือพื้นที่ address space ไม่ใช่ RAM ที่ใช้จริง")} {t("ขีดหมายถึงไม่มีข้อมูลหรือค่าที่อ่านได้เป็นศูนย์")}</p>
 </section>;
}

export function MemoryActions({busy,run,message,error}:{busy:boolean;run:(action:"standby"|"working_sets")=>Promise<void>;message:string;error:string}){
 return <section className="ram-actions-panel"><div className="ram-advice"><ShieldCheck size={19}/><div><strong>{t("โดยทั่วไปไม่จำเป็นต้องล้าง RAM")}</strong><p>{t("Windows จัดการแคชและคืนหน่วยความจำให้อัตโนมัติเมื่อจำเป็น")}</p></div></div>
  <article className="ram-action"><div><span className="ram-risk caution">{t("ผลกระทบปานกลาง")}</span><h4>{t("ล้าง Standby cache")}</h4><p>{t("ลบแคชที่พร้อมนำกลับมาใช้ Windows อาจต้องอ่านข้อมูลจากดิสก์ใหม่ เหมาะสำหรับตรวจสอบปัญหาเฉพาะครั้ง")}</p></div><button className="secondary" disabled={busy} onClick={()=>void run("standby")}><Trash2 size={15}/>{t("ล้าง Standby cache")}</button></article>
  <article className="ram-action"><div><span className="ram-risk high">{t("ผลกระทบสูง ไม่แนะนำให้ทำเป็นประจำ")}</span><h4>{t("ลด Working Sets")}</h4><p>{t("ย้ายหน้าหน่วยความจำออกจาก Working Set ของโปรเซส อาจทำให้โปรแกรมสะดุดหรือช้าลงขณะโหลดข้อมูลกลับ")}</p></div><button className="secondary" disabled={busy} onClick={()=>void run("working_sets")}><RefreshCw size={15}/>{t("ลด Working Sets")}</button></article>
  <div className="ram-warning"><AlertTriangle size={18}/><p>{t("ไม่ควรบังคับล้าง Modified หรือหน่วยความจำของ Kernel / Driver เพื่อเพิ่ม RAM ส่วนเหล่านี้เกี่ยวข้องกับข้อมูลและความเสถียรของระบบ")}</p></div>
  <p className="ram-note">{t("คำสั่งล้างต้องเปิด KUtilities แบบผู้ดูแลระบบ และต้องกดยืนยันทุกครั้ง ไม่มีการล้างอัตโนมัติ")}</p>
  {message&&<p className="feedback" role="status">{message}</p>}{error&&<p className="feedback error" role="alert">{error}</p>}
 </section>;
}
