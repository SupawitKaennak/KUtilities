import { Download, Check, Loader2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t } from "../preferences/preference-store";
import { useToolCall } from "../runtime/tool-runtime";
import { transferLabel, type RowProgress } from "./progress";
export type Dependency = { id:string; name:string; purpose:string; installed?:boolean };
type Status={id:string;installed:boolean;running:boolean;done:boolean;error:string;downloaded:number;total:number};
type Props={items:Dependency[];owner:"ocr"|"media"|"ai"|"clipboard"|"recovery"|"monitor";onSpecial?:(id:string)=>void;specialProgress?:Record<string,RowProgress>};
const licenses:Record<string,string>={paddleocr:"PaddlePaddle · Apache-2.0",python:"Python Software Foundation · PSF-2.0",pytorch:"PyTorch · BSD-3-Clause; Diffusers · Apache-2.0",sdxl:"Diffusers / Stability AI · CreativeML Open RAIL++-M",ffmpeg:"FFmpeg / Gyan builds · GPL-3.0",libreoffice:"The Document Foundation · MPL-2.0 and other licenses",ollama:"Ollama · MIT",winfr:"Microsoft · Microsoft Store terms",nvidia:"NVIDIA · proprietary driver license"};
const stageLabels:Record<string,string>={runtime:"กำลังเตรียม runtime",bootstrap:"กำลังเตรียมตัวติดตั้ง Python",torch:"กำลังดาวน์โหลดหรือติดตั้ง PyTorch",dependencies:"กำลังดาวน์โหลดหรือติดตั้งไลบรารี",checking:"กำลังตรวจสอบ runtime",model_download:"กำลังดาวน์โหลดโมเดล",model_verify:"กำลังตรวจสอบไฟล์โมเดล"};
export function DependencyNotice({items,owner,onSpecial,specialProgress}:Props) {
 const call=useToolCall();const [states,setStates]=useState<Record<string,Status>>({}),[error,setError]=useState("");const seen=useRef<Record<string,boolean>>({});
 const ids=items.filter(i=>!["pytorch","sdxl"].includes(i.id)).map(i=>i.id).join(",");
 useEffect(()=>{let alive=true;const refresh=()=>{void Promise.all(ids.split(",").filter(Boolean).map(id=>call<Status>("dependency_status",{id}))).then(values=>{if(!alive)return;const next:Record<string,Status>={};for(const v of values){next[v.id]=v;if(seen.current[v.id]&&!v.running)window.dispatchEvent(new Event("kutilities-dependencies-changed"));seen.current[v.id]=v.running;}setStates(next)}).catch(e=>{if(alive)setError(String(e))})};refresh();const timer=setInterval(refresh,1500);return()=>{alive=false;clearInterval(timer)}},[ids]);
 const install=async(id:string)=>{setError("");try{if(id==="pytorch"||id==="sdxl"){onSpecial?.(id);return}await call("dependency_install",{id,owner});setStates(old=>({...old,[id]:{id,installed:false,running:true,done:false,error:"",downloaded:0,total:0}}))}catch(e){setError(String(e))}};
 return <div className="dependency-notice"><strong>{t("โปรแกรมหรือบริการที่ใช้เพิ่มเติม")}</strong>{items.map(item=>{
  const state=states[item.id],special=item.id==="pytorch"||item.id==="sdxl",progress=special?specialProgress?.[item.id]:undefined;
  const installed=special?item.installed:state?.installed??item.installed,running=special?!!progress?.running:!!state?.running;
  const blocked=!!progress?.blocked,downloaded=special?progress?.downloaded??0:state?.downloaded??0,total=special?progress?.total??0:state?.total??0;
  const verifying=progress?.stage==="model_verify",measurable=total>0&&!verifying;
  const stage=progress?.stage?stageLabels[progress.stage]:undefined;
  const activeLabel=verifying?"กำลังตรวจสอบ…":measurable||progress?.stage==="model_download"||(item.id==="nvidia"&&downloaded>0)?"กำลังดาวน์โหลด…":"กำลังติดตั้ง…";
  return <div key={item.id} className="dependency-item"><div className="dependency-row"><span><b>{item.name}</b> · {t(item.purpose)} {!running&&installed===false&&<em>{t("ยังไม่พบ")}</em>}{!running&&installed===true&&<small>{t("พร้อมใช้งาน")}</small>}<br/><small>{licenses[item.id]}</small></span>
   <button type="button" className="secondary" disabled={running||!!installed||blocked||(special&&!onSpecial)} title={blocked?t("รอให้งานอื่นของ SDXL เสร็จก่อน"):undefined} onClick={()=>void install(item.id)}>{running?<Loader2 size={13} className="converter-spin"/>:installed?<Check size={13}/>:<Download size={13}/>} {running?t(activeLabel):installed?t("ติดตั้งแล้ว"):t("ดาวน์โหลดและติดตั้ง")}</button></div>
   {running&&<div className="dependency-progress" role="status"><div className="dependency-progress-label"><span>{t(stage??"กำลังดาวน์โหลดหรือติดตั้ง")}{special&&item.id==="pytorch"&&measurable?` · ${t("ไฟล์ปัจจุบัน")}`:""}</span>{!verifying&&(downloaded>0||total>0)&&<span>{transferLabel(downloaded,total)}</span>}</div>{measurable?<progress aria-label={`${item.name}: ${t(stage??"กำลังดาวน์โหลดหรือติดตั้ง")}`} max={total} value={Math.min(Math.max(downloaded,0),total)}/>:<progress aria-label={`${item.name}: ${t(stage??"กำลังดาวน์โหลดหรือติดตั้ง")}`}/>}</div>}
   {state?.done&&!state.installed&&<p className="hint">{item.id==="nvidia"?t("ติดตั้ง NVIDIA App แล้ว กรุณาเลือกไดรเวอร์ใน NVIDIA App"):t("ติดตั้งเสร็จแล้ว หากยังไม่พบให้รีสตาร์ต KUtilities")}</p>}{state?.error&&<pre className="feedback error dependency-error" role="alert">{state.error}</pre>}</div>
 })}<p className="hint">{t("โปรแกรมติดตั้งจากผู้พัฒนาโดยตรงหรือผ่าน Windows Package Manager และใช้เงื่อนไขของผู้พัฒนา Windows อาจขอสิทธิ์เพิ่มเติม")}</p>{error&&<p className="feedback error" role="alert">{error}</p>}</div>;
}
