import { Folder } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import { isSelected, type Selection } from "./cleanup-selection";

export type TempFolder={kind:"folder";id:number;path:string;files:number;size:number;status:string;error:string|null};
export type TempFile={kind:"file";id:number;path:string;size:number;modified_ms:number;status:string;error:string|null};
export type TempEntry=TempFile|TempFolder;
export function cleanupError(value:string,kind:"file"|"folder"){
 if(value==="File is in use")return t(kind==="folder"?"โฟลเดอร์กำลังถูกใช้งาน":"ไฟล์กำลังถูกใช้งาน");
 if(value==="Folder contains files that could not be removed")return t("ยังมีไฟล์ที่ลบไม่ได้หรือไฟล์ใหม่อยู่ในโฟลเดอร์");
 if(value==="Folder changed since the scan")return t("โฟลเดอร์เปลี่ยนหลังสแกน กรุณาสแกนใหม่");
 if(value==="Folder identity unavailable; scan again")return t("ตรวจสอบตัวตนโฟลเดอร์ไม่ได้ กรุณาสแกนใหม่");
 if(value==="File changed since the scan")return t("ไฟล์เปลี่ยนหลังสแกน กรุณาสแกนใหม่");
 if(value==="File identity unavailable; scan again")return t("ตรวจสอบตัวตนไฟล์ไม่ได้ กรุณาสแกนใหม่");
 return value;
}
type Props={entries:TempEntry[];selection:Selection;folderSelection:Selection;disabled:boolean;onToggle:(kind:"file"|"folder",id:number,size:number)=>void;formatBytes:(n:number)=>string};
export default function TempResults({entries,selection,folderSelection,disabled,onToggle,formatBytes}:Props){
 return <div className="storage-list">{entries.map(entry=>entry.kind==="folder"?
  <label className="storage-row temp-folder-row" key={`folder:${entry.id}`}><input type="checkbox" checked={entry.status==="ready"&&isSelected(folderSelection,entry.id)} disabled={disabled||entry.status!=="ready"} onChange={()=>onToggle("folder",entry.id,entry.size)}/><span className="storage-file-icon"><Folder size={16}/></span><div className="storage-row-main"><strong title={entry.path}>{entry.path.split(/[\\/]/).pop()||entry.path}</strong><small title={entry.path}>{entry.path}</small><small>{t("ไฟล์ที่สแกนพบ {0} รายการ",entry.files)} · {formatBytes(entry.size)}</small>{entry.error&&<small className="storage-row-error">{cleanupError(entry.error,"folder")}</small>}</div><span className={`storage-badge ${entry.status}`}>{entry.status==="deleted"?t("ลบแล้ว"):entry.status==="skipped"?t("ข้าม"):t("พร้อม")}</span></label>:
  <label className="storage-row" key={`file:${entry.id}`}><input type="checkbox" checked={entry.status==="ready"&&isSelected(selection,entry.id)} disabled={disabled||entry.status!=="ready"} onChange={()=>onToggle("file",entry.id,entry.size)}/><div className="storage-row-main"><strong title={entry.path}>{entry.path.split(/[\\/]/).pop()||entry.path}</strong><small title={entry.path}>{entry.path}</small>{entry.error&&<small className="storage-row-error">{cleanupError(entry.error,"file")}</small>}</div><span>{formatBytes(entry.size)}</span><span className={`storage-badge ${entry.status}`}>{entry.status==="deleted"?t("ลบแล้ว"):entry.status==="skipped"?t("ข้าม"):t("พร้อม")}</span></label>
 )}</div>;
}
