import { useState } from "react";
import { Database, X } from "lucide-react";
import { sessionCache } from "../../shared/cache/session-cache";
import { getLanguage, usePreferences } from "../../shared/preferences/preference-store";

export function CacheManager(){
 const [open,setOpen]=useState(false),[revision,setRevision]=useState(0);usePreferences();
 const th=getLanguage()==="th", rows=sessionCache.summary();void revision;
 const clear=(owner?:string)=>{sessionCache.clear(owner);setRevision(n=>n+1)};
 return <><button className="mini-enter" onClick={()=>setOpen(true)}><Database size={16}/>{th?"จัดการ Cache":"Manage cache"}</button>{open&&<div className="overlay" onMouseDown={e=>{if(e.target===e.currentTarget)setOpen(false)}}><section className="dialog" role="dialog" aria-modal="true" aria-labelledby="cache-title"><div className="flex items-center justify-between"><h2 id="cache-title" className="font-semibold">{th?"จัดการ Cache":"Manage cache"}</h2><button className="close" onClick={()=>setOpen(false)} aria-label={th?"ปิด":"Close"}><X size={18}/></button></div><p className="hint mt-4">{th?"ข้อมูลชั่วคราวในหน่วยความจำ ลบอัตโนมัติเมื่อปิดโปรแกรม การล้างไม่ลบประวัติ ไฟล์ โมเดล หรือหยุดงานที่กำลังทำ":"Temporary in-memory data is removed when the app closes. Clearing it does not delete history, files or models, or stop active work."}</p><div className="tool-list mt-3">{rows.map(row=><div className="tool-list-item" key={row.owner}><span>{row.owner} · {row.entries} · {(row.bytes/1024).toFixed(1)} KB</span><button className="secondary ml-auto" onClick={()=>clear(row.owner)}>{th?"ล้าง":"Clear"}</button></div>)}{!rows.length&&<p className="hint">{th?"ไม่มี cache ชั่วคราว":"No temporary cache"}</p>}</div><button className="secondary mt-4" disabled={!rows.length} onClick={()=>clear()}>{th?"ล้าง cache ทั้งหมด":"Clear all cache"}</button></section></div>}</>;
}
