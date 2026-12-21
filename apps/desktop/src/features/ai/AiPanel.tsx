import { DependencyNotice } from "../../shared/dependencies/DependencyNotice";
import { t } from "../../shared/preferences/preference-store";
import { usePanelTask } from "../../shared/ui/usePanelTask";
import { PanelFeedback } from "../../shared/ui/PanelFeedback";
import { useEffect, useState } from "react";
import { RotateCcw } from "lucide-react";
import { stoppedTool } from "../../shared/background/background-actions";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { Output } from "../../shared/ui/FormControls";
type ServerStatus={online:boolean;managed:boolean};
export default function AiPanel(){
 const call=useToolCall();const {busy,error,setError,message,setMessage,run}=usePanelTask();
 const [server,setServer]=useState<ServerStatus>({online:false,managed:false});const [models,setModels]=useState<string[]>([]);const [model,setModel]=useState("");const [prompt,setPrompt]=useState("");const [result,setResult]=useState("");
 const refreshModels=()=>run(async()=>{const value=await call<string[]>("ai_models");setModels(value);setModel(value[0]??"");if(!value.length)setMessage(t("ยังไม่มีโมเดล Ollama ที่ติดตั้งไว้"));});
 useEffect(()=>{{void call<ServerStatus>("ai_server_status").then(setServer).catch(e=>setError(String(e)));void refreshModels()}},[]);
 useEffect(()=>{let alive=true;const onStopped=(event:Event)=>{if(!stoppedTool(event,"ai"))return;void call<ServerStatus>("ai_server_status").then(value=>{if(alive)setServer(value)}).catch(e=>{if(alive)setError(String(e))})};window.addEventListener("kutilities-background-stopped",onStopped);return()=>{alive=false;window.removeEventListener("kutilities-background-stopped",onStopped)}},[]);
 return <div><DependencyNotice owner="ai" items={[{id:"ollama",name:"Ollama",purpose:"รันโมเดล AI ในเครื่อง"}]}/><><p className="hint">{t("ใช้ Ollama และโมเดลที่ติดตั้งไว้ในเครื่อง บริการที่เริ่มจากหน้านี้ยังทำงานต่อเมื่อออกจากหน้า AI Assistant")}</p><div className="mb-3 flex flex-wrap items-center gap-2"><span className="text-xs text-zinc-400">Ollama: {server.online?t("พร้อมใช้งาน"):t("ยังไม่ทำงาน")}</span><button className="secondary" disabled={busy} onClick={()=>void run(async()=>{await call("ai_start_server");setServer(await call<ServerStatus>("ai_server_status"));const value=await call<string[]>("ai_models");setModels(value);setModel(value[0]??"");setMessage(t("บริการ Ollama พร้อมใช้งาน"))})}>{t("เริ่มบริการ")}</button>{server.managed&&<button className="secondary" disabled={busy} onClick={()=>void run(async()=>{await call("ai_stop_server");setServer(await call<ServerStatus>("ai_server_status"));setModels([]);setModel("")})}>{t("หยุดบริการ")}</button>}</div><div className="flex gap-2"><select className="tool-select min-w-0 flex-1" value={model} onChange={e=>setModel(e.target.value)}><option value="">{t("เลือกโมเดล")}</option>{models.map(x=><option key={x}>{x}</option>)}</select><button className="secondary" disabled={busy} onClick={()=>void refreshModels()}><RotateCcw size={14}/></button></div><textarea className="input mt-3" value={prompt} onChange={e=>setPrompt(e.target.value)} placeholder={t("พิมพ์คำถาม...")}/><button className="primary mt-3" disabled={busy||!model||!prompt.trim()} onClick={()=>void run(async()=>setResult(await call<string>("ai_ask",{model,prompt})))}>{busy?t("กำลังสร้างคำตอบ..."):t("ส่งคำถาม")}</button><Output text={result}/></><PanelFeedback message={message} error={error}/></div>;
}
