import { useState } from "react";
import { FolderOpen, Copy } from "lucide-react";
import { t } from "../preferences/preference-store";
import { useToolCall } from "../runtime/tool-runtime";
export const Field=({value,onChange,placeholder,type="text"}:{value:string;onChange:(v:string)=>void;placeholder?:string;type?:string})=><input className="field" type={type} value={value} onChange={e=>onChange(e.target.value)} placeholder={placeholder}/>;
export function Picker({value,onChange,kind,label}:{value:string;onChange:(v:string)=>void;kind:"open"|"save"|"folder";label:string}){const call=useToolCall();const [error,setError]=useState("");return <><div className="flex gap-2"><input className="field min-w-0 flex-1" value={value} readOnly placeholder={label}/><button className="secondary shrink-0" onClick={()=>void call<string|null>("choose_path",{kind}).then(p=>{if(p)onChange(p)}).catch(e=>setError(String(e)))}><FolderOpen size={15}/>{t(" เลือก")}</button></div>{error&&<p className="feedback error">{error}</p>}</>}
export function Output({text}:{text:string}){const call=useToolCall();return text?<div className="mt-4"><pre className="tool-output">{text}</pre><button className="secondary mt-2" onClick={()=>void call("write_clipboard",{text})}><Copy size={14}/>{t(" คัดลอกผลลัพธ์")}</button></div>:null}
