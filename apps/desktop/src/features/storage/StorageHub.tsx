import { useContext, useState } from "react";
import { HardDrive, RotateCcw, Square, Trash2 } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import { useBackground } from "../../shared/background/background-context";
import { WheelModeContext } from "../../shared/runtime/wheel-context";
import DiskAnalyzer from "./DiskAnalyzer";
import { DiskCleanup, FileRecovery } from "./StorageTools";
import "./storage-hub.css";

type Tab="disk"|"clean"|"recovery";
const sections=[{id:"disk",label:"Disk Analyzer",icon:HardDrive,activity:"Disk Analyzer"},{id:"clean",label:"Disk Cleanup",icon:Trash2,activity:"Disk Cleanup"},{id:"recovery",label:"File Recovery",icon:RotateCcw,activity:"File Recovery"}] as const;
export default function StorageHub({onClose,initialTab="disk"}:{onClose:()=>void;initialTab?:Tab}){
 const [tab,visitTab]=useState<Tab>(initialTab),[drive,setDrive]=useState("");
 const [visited,setVisited]=useState<Set<Tab>>(()=>new Set([initialTab]));
 const keepViews=!!useContext(WheelModeContext);
 const mounted=(id:Tab)=>keepViews?visited.has(id):tab===id;
 const switchTab=(next:Tab)=>{setVisited(old=>new Set([...old,next]));visitTab(next)};
 const background=useBackground();
 return <div className="storage-hub"><div className="storage-hub-tabs" role="tablist" aria-label={t("เครื่องมือจัดเก็บ")}>
  {sections.map(section=>{const active=background.state.activities.includes(section.activity),stopping=background.stopping.has(section.id);return <div className="storage-hub-tab" key={section.id}><button role="tab" aria-selected={tab===section.id} onClick={()=>switchTab(section.id)}><section.icon size={16}/>{section.label}{active&&<span className="storage-hub-dot" title={t("กำลังทำงาน")}/>}</button>{active&&<button className="storage-hub-stop" disabled={stopping} title={t("หยุดงานนี้")} aria-label={`${t("หยุดงานนี้")} ${section.label}`} onClick={()=>void background.stop(section.id)}><Square size={12}/></button>}{background.stopErrors[section.id]&&<span role="alert">{background.stopErrors[section.id]}</span>}</div>})}
 </div><div className="storage-hub-workspace">
  {mounted("disk")&&<div hidden={tab!=="disk"}><DiskAnalyzer onClose={onClose} onStorage={(next,path)=>{setDrive(path);switchTab(next)}}/></div>}
  {mounted("clean")&&<div hidden={tab!=="clean"}><DiskCleanup drive={drive} onClose={onClose} active={tab==="clean"}/></div>}
  {mounted("recovery")&&<div hidden={tab!=="recovery"}><FileRecovery drive={drive} onClose={onClose}/></div>}
 </div></div>;
}
