import { AdminPermissionNotice, type PermissionNotice } from "../../shared/ui/AdminPermissionNotice";
import { isPrivilegeError } from "../../shared/ui/admin-permission";
import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { t } from "../../shared/preferences/preference-store";
import { useToolInvoke } from "../../shared/runtime/tool-runtime";
import { MemoryOverview, MemoryProcesses, MemoryActions, type MemorySnapshot, type MemoryProcess } from "./RamViews";
import "./ram-cleanup.css";

type Tab="overview"|"processes"|"actions";
export default function RamCleanup(){
 const invoke=useToolInvoke();
 const [tab,visitTab]=useState<Tab>("overview");
 const [snapshot,setSnapshot]=useState<MemorySnapshot|null>(null),[snapshotError,setSnapshotError]=useState("");
 const [processes,setProcesses]=useState<MemoryProcess[]|null>(null),[processError,setProcessError]=useState("");
 const [error,setError]=useState(""),[message,setMessage]=useState(""),[busy,setBusy]=useState(false);
 const [permission,setPermission]=useState<PermissionNotice|null>(null);
 const [elevated,setElevated]=useState<boolean|null>(null);
 useEffect(()=>{if(tab!=="actions"||!isTauri())return;let alive=true;void invoke<{elevated:boolean}>("winfr_availability").then(value=>{if(alive)setElevated(value.elevated)}).catch(()=>{});return()=>{alive=false}},[invoke,tab]);
 useEffect(()=>{let alive=true,pending=false;const refresh=async()=>{if(!isTauri()||pending)return;pending=true;try{const data=await invoke<MemorySnapshot>("memory_cleanup_snapshot");if(alive){setSnapshot(data);setSnapshotError("")}}catch(e){if(alive)setSnapshotError(String(e))}finally{pending=false}};void refresh();const timer=setInterval(()=>void refresh(),3000);return()=>{alive=false;clearInterval(timer)}},[invoke]);
 useEffect(()=>{if(tab!=="processes")return;let alive=true,pending=false;const refresh=async()=>{if(!isTauri()||pending)return;pending=true;try{const data=await invoke<MemoryProcess[]>("memory_cleanup_processes");if(alive){setProcesses(data);setProcessError("")}}catch(e){if(alive)setProcessError(String(e))}finally{pending=false}};void refresh();const timer=setInterval(()=>void refresh(),8000);return()=>{alive=false;clearInterval(timer)}},[invoke,tab]);
 const run=async(action:"standby"|"working_sets")=>{
  setPermission(null);
  const prompt=action==="standby"?"ล้าง Standby cache หรือไม่? Windows อาจต้องโหลดข้อมูลจากดิสก์ใหม่":"ลด Working Sets ของโปรเซสหรือไม่? โปรแกรมอาจช้าลงชั่วคราว";
  if(!window.confirm(t(prompt)))return;
  setBusy(true);setError("");setMessage("");
  try{await invoke("memory_cleanup_run",{action});setMessage(t("ส่งคำสั่งล้างหน่วยความจำสำเร็จ"));setSnapshot(await invoke<MemorySnapshot>("memory_cleanup_snapshot"))}catch(e){if(String(e).includes("Administrator approval was cancelled"))setPermission("memory-uac-cancelled");else if(isPrivilegeError(e))setPermission("access");else setError(String(e))}finally{setBusy(false)}
 };
 const tabs:[Tab,string][]=[["overview","ภาพรวมหน่วยความจำ"],["processes","โปรเซส"],["actions","คำสั่งล้างและระดับผลกระทบ"]];
 return <div className="ram-cleanup">
  <div className="ram-heading"><div><h3>{t("วิเคราะห์หน่วยความจำ")}</h3><p className="hint">{t("ข้อมูลจาก Windows อัปเดตทุก 3 วินาที")}</p></div>{tab!=="actions"&&<span className="ram-readonly">{t("อ่านข้อมูลเท่านั้น")}</span>}</div>
  <nav className="ram-tabs" aria-label={t("วิเคราะห์หน่วยความจำ")}>{tabs.map(([id,label])=><button key={id} className={tab===id?"is-active":""} aria-current={tab===id?"page":undefined} onClick={()=>visitTab(id)}>{t(label)}</button>)}</nav>
  {snapshotError&&<p className="feedback error" role="alert">{snapshotError}</p>}
  {tab==="overview"&&<MemoryOverview snapshot={snapshot}/>}
  {tab==="processes"&&<MemoryProcesses processes={processes} error={processError}/>}
  {tab==="actions"&&<><AdminPermissionNotice notice={permission??(elevated===false?"memory-uac":null)} reveal={!!permission}/><MemoryActions busy={busy} run={run} message={message} error={error}/></>}
 </div>;
}
