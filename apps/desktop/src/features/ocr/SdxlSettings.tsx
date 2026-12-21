import { sdxlRows } from "../../shared/dependencies/progress";
import { useEffect, useState } from "react";
import { Download, Eraser, RefreshCw } from "lucide-react";
import { DependencyNotice } from "../../shared/dependencies/DependencyNotice";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
type Status={runtime_ready:boolean;model_ready:boolean;running:boolean;operation:string;error:string;downloaded:number;total:number;stage:string;item_downloaded:number;item_total:number;path:string};
type Props={ready:boolean;busy:boolean;onInpaint:()=>void};
export default function SdxlSettings({ready,busy,onInpaint}:Props){
 const call=useToolCall();const [status,setStatus]=useState<Status|null>(null),[starting,setStarting]=useState<"setup"|"download"|null>(null),[error,setError]=useState("");
 useEffect(()=>{let live=true;const refresh=()=>void call<Status>("sdxl_status").then(s=>{if(live)setStatus(s)}).catch(e=>{if(live)setError(String(e))});refresh();const timer=setInterval(refresh,1500);return()=>{live=false;clearInterval(timer)}},[]);
 const start=async(operation:"setup"|"download")=>{setStarting(operation);setError("");try{await call("sdxl_start",{operation,mode:"cuda"});setStatus(await call<Status>("sdxl_status"))}catch(e){setError(String(e))}finally{setStarting(null)}};
 const running=!!starting||!!status?.running;const rows=sdxlRows(status,starting);
 return <section className="sdxl-panel"><div className="sdxl-header"><div><strong>SDXL Inpainting</strong><p className="hint">{t("เติมพื้นหลังหลังลบข้อความด้วย AI ในเครื่อง · รุ่น FP16 ประมาณ 7 GB · ต้องใช้ NVIDIA CUDA")}</p></div><span className={status?.model_ready&&status.runtime_ready?"sdxl-ready":"sdxl-missing"}>{status?.model_ready&&status.runtime_ready?t("พร้อมใช้งาน"):t("ยังไม่พร้อม")}</span></div>
 <DependencyNotice owner="ocr" specialProgress={rows} onSpecial={id=>{if(id==="sdxl"&&!status?.runtime_ready){setError(t("ติดตั้ง runtime ก่อนดาวน์โหลดโมเดล"));return}void start(id==="sdxl"?"download":"setup")}} items={[{id:"python",name:"Python 3.10–3.14",purpose:"ใช้ติดตั้ง runtime แยกของ SDXL"},{id:"pytorch",name:"PyTorch + CUDA / Diffusers",purpose:"ประมวลผล SDXL ในเครื่อง",installed:status?.runtime_ready},{id:"sdxl",name:"SDXL Inpainting",purpose:"โมเดลเติมพื้นหลัง",installed:status?.model_ready}]}/>
 <div className="sdxl-actions">{status?.runtime_ready&&<button className="secondary" disabled={running||busy} onClick={()=>void start("setup")}><Download size={14}/>{t("ซ่อม runtime")}</button>}<button className="primary" disabled={running||busy||!status?.runtime_ready||!status?.model_ready||!ready} onClick={onInpaint}><Eraser size={14}/>{t("ลบข้อความด้วย SDXL")}</button><button className="secondary" disabled={running} title={t("ตรวจสอบอีกครั้ง")} onClick={()=>void call<Status>("sdxl_status").then(setStatus).catch(e=>setError(String(e)))}><RefreshCw size={14}/></button></div>
 {status?.running&&status.operation==="inpaint"&&<p className="hint" role="status">{t("กำลังเติมพื้นหลังด้วย SDXL อาจใช้เวลาหลายนาที…")}</p>}
 <p className="hint">{t("เลือกภาพและใส่คำแปลก่อนกดลบข้อความ · ใช้พื้นที่เก็บข้อมูลหลาย GB · VRAM 6 GB อาจใช้เวลานาน")}</p>
 {status?.path&&<p className="hint sdxl-path" title={status.path}>{t("โฟลเดอร์โมเดล")}: {status.path}</p>}{(error||status?.error)&&<pre className="feedback error sdxl-error" role="alert">{error||status?.error}</pre>}</section>;
}
