import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { RotateCcw, Send, Sparkles, Trash2 } from "lucide-react";
import { DependencyNotice } from "../../shared/dependencies/DependencyNotice";
import type { ToolId } from "../../shared/contracts/tool-definitions";
import { t } from "../../shared/preferences/preference-store";
import { CatalogLoader, type CatalogState, type CloudProvider } from "./catalog-loader";
import { assistantSnapshot, clearThread, hydrateKeys, sendAssistant, setDraft, setKey, setModel, setProvider, subscribeAssistant, type Provider } from "./assistant-store";
import "./assistant.css";

type ServerStatus={online:boolean;managed:boolean};
const hints:Partial<Record<ToolId,string>>={
 launcher:"ค้นหาและเปิดโปรแกรมอย่างไร",clipboard:"จัดการประวัติคลิปบอร์ดอย่างไร",capture:"จับภาพหน้าจอและนำไปแปลอย่างไร",
 disk:"อ่านผลสแกนและหาพื้นที่ที่ใช้มากอย่างไร",clean:"ควรตรวจสอบอะไรบ้างก่อนล้างดิสก์",recovery:"วิธีเลือกไดรฟ์สำหรับกู้ไฟล์",
 files:"วิเคราะห์ข้อความในหน้านี้อย่างไร",monitor:"ช่วยอธิบายกราฟใน System Monitor",process:"ดูการใช้ทรัพยากรของโปรเซสอย่างไร",
 windows:"ตั้งค่า layout หน้าต่างอย่างไร",ocr:"วิธีวางภาพและแปลข้อความ",media:"วิธีเลือกรูปแบบไฟล์สำหรับแปลง",
 macro:"ตั้งค่า Macro และปุ่มลัดอย่างไร",network:"อธิบายผลการตรวจเครือข่าย",ai:"คุณช่วยฉันใช้ KUtilities อย่างไรได้บ้าง",
};
const providers: {id:Provider;label:string}[]=[{id:"ollama",label:"Ollama · Local"},{id:"openai",label:"OpenAI"},{id:"gemini",label:"Google Gemini"},{id:"openrouter",label:"OpenRouter"}];
export default function AssistantPanel({tool}:{tool:ToolId}){
 const state=useSyncExternalStore(subscribeAssistant,assistantSnapshot,assistantSnapshot),provider=state.provider,pending=!!state.pending[tool];
 const [models,setModels]=useState<string[]>([]),[server,setServer]=useState<ServerStatus|null>(null),[setupBusy,setSetupBusy]=useState(false),[setupError,setSetupError]=useState(""),[depsOpen,setDepsOpen]=useState(false);
 const [catalog,setCatalog]=useState<CatalogState|null>(null),[catalogRevision,setCatalogRevision]=useState(0),[filter,setFilter]=useState(""),[manual,setManual]=useState(false);
 const cloudKey=provider==="ollama"?"":state.keys[provider];const catalogEpoch=useRef(0);
 const refresh=async()=>{if(!isTauri())return;setSetupBusy(true);setSetupError("");try{const [status,list]=await Promise.all([invoke<ServerStatus>("ai_server_status"),invoke<string[]>("ai_models")]);setServer(status);setModels(list);if(!state.models.ollama&&list.length)setModel("ollama",list[0]);}catch(e){setSetupError(String(e));try{setServer(await invoke<ServerStatus>("ai_server_status"))}catch{}}finally{setSetupBusy(false)}};
 useEffect(()=>{void hydrateKeys()},[]);
 useEffect(()=>{if(provider==="ollama")void refresh()},[provider]);
 useEffect(()=>{
  const epoch=++catalogEpoch.current;
  if(provider==="ollama"){setCatalog(null);return}
  const loader=new CatalogLoader((selected,key)=>isTauri()?invoke("ai_cloud_models",{provider:selected,apiKey:key}):Promise.reject(new Error(t("เปิดผ่านแอป KUtilities บน Windows"))),value=>{if(catalogEpoch.current===epoch)setCatalog(value)});
  loader.schedule(provider,cloudKey);return()=>{if(catalogEpoch.current===epoch)catalogEpoch.current++;loader.dispose()};
 },[provider,cloudKey,catalogRevision]);
 const serverAction=async(start:boolean)=>{setSetupBusy(true);setSetupError("");try{await invoke(start?"ai_start_server":"ai_stop_server");setServer(await invoke<ServerStatus>("ai_server_status"));if(start){const list=await invoke<string[]>("ai_models");setModels(list);if(list.length)setModel("ollama",list[0])}}catch(e){setSetupError(String(e))}finally{setSetupBusy(false)}};
 const messages=state.threads[tool]??[];
 const cloud=provider!=="ollama"&&catalog?.provider===provider?catalog:null;
 const filtered=(cloud?.items??[]).filter(m=>`${m.id} ${m.name}`.toLowerCase().includes(filter.toLowerCase()));
 const selectedModel=state.models[provider];
 return <section className="assistant-panel" aria-label={t("ผู้ช่วย AI")}>
  <div className="assistant-heading"><div><strong><Sparkles size={16}/> {t("ผู้ช่วย AI")}</strong><p>{t("ถามวิธีใช้หรือวางข้อมูลที่ต้องการให้ช่วยวิเคราะห์")}</p></div><button className="secondary" disabled={pending||!messages.length} onClick={()=>clearThread(tool)} title={t("ล้างบทสนทนานี้")}><Trash2 size={14}/>{t("ล้าง")}</button></div>
  <div className="assistant-config"><label>{t("ผู้ให้บริการ")}<select className="tool-select" value={provider} onChange={e=>{catalogEpoch.current++;setCatalog(null);setFilter("");setManual(false);setProvider(e.target.value as Provider)}}>{providers.map(p=><option value={p.id} key={p.id}>{p.label}</option>)}</select></label>
   {provider==="ollama"?<label>{t("โมเดลในเครื่อง")}<span className="assistant-model"><select className="tool-select" value={state.models.ollama} onChange={e=>setModel("ollama",e.target.value)}><option value="">{t("เลือกโมเดล")}</option>{models.map(m=><option key={m} value={m}>{m}</option>)}</select><button className="secondary" disabled={setupBusy} onClick={()=>void refresh()} aria-label={t("รีเฟรชโมเดล")}><RotateCcw size={14}/></button></span></label>:<label>{t("โมเดล")}<span className="assistant-model"><select className="tool-select" value={selectedModel} onChange={e=>setModel(provider,e.target.value)}><option value="">{t("เลือกโมเดล")}</option>{selectedModel&&!filtered.some(m=>m.id===selectedModel)&&<option value={selectedModel}>{selectedModel}</option>}{filtered.map(m=><option key={m.id} value={m.id}>{m.name===m.id?m.id:`${m.name} · ${m.id}`}</option>)}</select><button className="secondary" disabled={!cloudKey.trim()||cloud?.status==="loading"} onClick={()=>{catalogEpoch.current++;setCatalog(null);setCatalogRevision(n=>n+1)}} aria-label={t("รีเฟรชโมเดล")} title={t("รีเฟรชโมเดล")}><RotateCcw size={14}/></button></span></label>}
  </div>
  {provider==="ollama"?<div className="assistant-server"><span>Ollama · {server?.online?t("พร้อมใช้งาน"):t("ยังไม่ทำงาน")}</span><button className="secondary" disabled={setupBusy} onClick={()=>void serverAction(true)}>{t("เริ่มบริการ")}</button>{server?.managed&&<button className="secondary" disabled={setupBusy} onClick={()=>void serverAction(false)}>{t("หยุดบริการ")}</button>}</div>:<><label className="assistant-key">API key <input className="field" type="password" autoComplete="off" spellCheck={false} maxLength={2560} value={state.keys[provider]} onChange={e=>{catalogEpoch.current++;setCatalog(null);setKey(provider,e.target.value)}} placeholder={t("ใส่ API key")}/></label><p className="assistant-note">{t("API key บันทึกใน Windows Credential Manager · ข้อความจะส่งไปยังผู้ให้บริการเมื่อกดส่ง อาจมีค่าใช้จ่าย")}</p><div className="assistant-catalog" role="status">{state.credentialErrors[provider]&&<p className="feedback error" role="alert">{state.credentialErrors[provider]}</p>}{cloud?.status==="loading"?t("กำลังโหลดรายชื่อโมเดล…"):cloud?.status==="ready"?t("พบ {0} โมเดล · บางรุ่นอาจไม่รองรับแชตหรือสิทธิ์บัญชี",cloud.items.length):cloud?.status==="error"?`${t("โหลดรายชื่อโมเดลไม่สำเร็จ")}: ${cloud.error}`:t("ใส่ API key เพื่อโหลดรายชื่อโมเดลอัตโนมัติ")}</div>{(cloud?.items.length??0)>15&&<input className="field assistant-model-filter" type="search" value={filter} onChange={e=>setFilter(e.target.value)} placeholder={t("ค้นหาโมเดล")}/>}<details className="assistant-manual" open={manual} onToggle={e=>setManual(e.currentTarget.open)}><summary>{t("ระบุ model ID เอง")}</summary><input className="field" value={selectedModel} maxLength={200} onChange={e=>setModel(provider as CloudProvider,e.target.value)} placeholder={provider==="openai"?"gpt-6.3-astra":provider==="gemini"?"gemini-helium":"provider/model"}/></details></>}
  {provider==="ollama"&&<details className="assistant-dependency" onToggle={e=>setDepsOpen(e.currentTarget.open)}><summary>{t("โปรแกรมหรือบริการที่ใช้เพิ่มเติม")}</summary>{depsOpen&&<DependencyNotice owner="ai" items={[{id:"ollama",name:"Ollama",purpose:"รันโมเดล AI ในเครื่อง"}]}/>}</details>}
  <p className="assistant-note">{t("AI ไม่เห็นหน้าจอหรือไฟล์ และไม่สั่งงานแทนโดยอัตโนมัติ")}</p>
  {setupError&&provider==="ollama"&&<p className="feedback error" role="alert">{setupError}</p>}
  {messages.length?<div className="assistant-thread" aria-live="polite">{messages.map((m,i)=><div className={`assistant-message ${m.role}`} key={i}><strong>{m.role==="user"?t("คุณ"):"AI"}</strong><p>{m.content}</p></div>)}</div>:<button className="assistant-suggestion" onClick={()=>setDraft(tool,t(hints[tool]??hints.ai!))}><Sparkles size={14}/>{t(hints[tool]??hints.ai!)}</button>}
  <label className="sr-only" htmlFor={`assistant-input-${tool}`}>{t("ข้อความถึง AI")}</label><textarea id={`assistant-input-${tool}`} className="input assistant-input" disabled={pending} value={state.drafts[tool]??""} maxLength={8000} onChange={e=>setDraft(tool,e.target.value)} placeholder={t("พิมพ์คำถาม...")}/>
  <div className="assistant-footer"><span>{t("บทสนทนาเก็บเฉพาะระหว่างเปิดโปรแกรม")}</span><button className="primary" disabled={pending} onClick={()=>void sendAssistant(tool)}><Send size={14}/>{pending?t("กำลังสร้างคำตอบ..."):t("ส่งคำถาม")}</button></div>
  {state.errors[tool]&&<p className="feedback error" role="alert">{t(state.errors[tool]!)}</p>}
 </section>;
}
