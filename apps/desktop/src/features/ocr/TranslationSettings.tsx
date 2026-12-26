import { useEffect, useRef, useState, useSyncExternalStore, type Dispatch, type SetStateAction } from "react";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { keySnapshot, loadTranslationKey, setTranslationKey, subscribeKeys, type AiProvider, type KeyProvider, type Provider, type TranslationConfig } from "./translation-store";
type Model={id:string;name:string};
const providers:{id:Provider;label:string}[]=[{id:"google",label:"Google Translate"},{id:"openai",label:"OpenAI"},{id:"gemini",label:"Gemini"},{id:"groq",label:"Groq"},{id:"openrouter",label:"OpenRouter"},{id:"ollama",label:"Ollama · Local"},{id:"custom",label:"OpenAI-compatible · Custom"}];
export default function TranslationSettings({config,setConfig,busy}:{config:TranslationConfig;setConfig:Dispatch<SetStateAction<TranslationConfig>>;busy:boolean}){
 const call=useToolCall(),callRef=useRef(call);callRef.current=call;
 const keys=useSyncExternalStore(subscribeKeys,keySnapshot,keySnapshot),provider=config.provider;
 const [models,setModels]=useState<Model[]>([]),[status,setStatus]=useState(""),[filter,setFilter]=useState(""),[revision,setRevision]=useState(0);
 const key=provider!=="google"&&provider!=="ollama"?keys.keys[provider]:"";
 useEffect(()=>{if(provider!=="google"&&provider!=="ollama")void loadTranslationKey(provider)},[provider]);
 useEffect(()=>{
  let current=true;setModels([]);setFilter("");
  if(provider==="google"){setStatus("");return}
  if(provider!=="ollama"&&provider!=="custom"&&!key.trim()){setStatus(t("ใส่ API key เพื่อโหลดรายชื่อโมเดล"));return}
  if(provider==="custom"&&!config.baseUrl.trim()){setStatus(t("ใส่ API base URL"));return}
  setStatus(t("กำลังโหลดรายชื่อโมเดล…"));const timer=setTimeout(()=>{void callRef.current<Model[]>("ocr_translation_models",{provider,apiKey:key,baseUrl:config.baseUrl}).then(items=>{if(!current)return;setModels(items);setStatus(t("พบ {0} โมเดล",items.length));setConfig(old=>old.models[provider]?old:{...old,models:{...old.models,[provider]:items[0]?.id??""}})}).catch(e=>{if(current)setStatus(`${t("โหลดโมเดลไม่สำเร็จ")}: ${String(e)}`)})},700);
  return()=>{current=false;clearTimeout(timer)};
 },[provider,key,config.baseUrl,revision]);
 const model=provider==="google"?"":config.models[provider];const filtered=models.filter(m=>`${m.id} ${m.name}`.toLowerCase().includes(filter.toLowerCase())).slice(0,200);
 const setModel=(value:string)=>{if(provider!=="google")setConfig(old=>({...old,models:{...old.models,[provider]:value}}))};
 return <section className="ocr-provider"><div className="ocr-provider-heading"><strong>{t("บริการแปลข้อความ")}</strong><span>{t("ส่งเฉพาะข้อความ OCR ไม่ส่งภาพ")}</span></div><div className="ocr-provider-grid"><label>{t("ผู้ให้บริการ")}<select className="tool-select" disabled={busy} value={provider} onChange={e=>setConfig(old=>({...old,provider:e.target.value as Provider}))}>{providers.map(p=><option key={p.id} value={p.id}>{p.label}</option>)}</select></label>
 {provider!=="google"&&<label>{t("โมเดล")}<select className="tool-select" disabled={busy} value={model} onChange={e=>setModel(e.target.value)}><option value="">{t("เลือกโมเดลหรือระบุเอง")}</option>{model&&!filtered.some(m=>m.id===model)&&<option value={model}>{model}</option>}{filtered.map(m=><option value={m.id} key={m.id}>{m.name===m.id?m.id:`${m.name} · ${m.id}`}</option>)}</select></label>}</div>
 {provider==="custom"&&<label>API base URL<input className="field" value={config.baseUrl} disabled={busy} maxLength={2048} onChange={e=>setConfig(old=>({...old,baseUrl:e.target.value}))} placeholder="https://example.com/v1"/><small>{t("ใช้ HTTPS หรือ HTTP เฉพาะ localhost และไม่ใส่คีย์ใน URL")}</small></label>}
 {provider!=="google"&&provider!=="ollama"&&<label>API key<input className="field" type="password" autoComplete="off" spellCheck={false} disabled={busy} maxLength={2560} value={key} onChange={e=>setTranslationKey(provider as KeyProvider,e.target.value)} placeholder={provider==="custom"?t("เว้นว่างได้หากเซิร์ฟเวอร์ไม่ใช้คีย์"):t("ใส่ API key")}/>{keys.errors[provider]&&<span className="feedback error" role="alert">{keys.errors[provider]}</span>}</label>}
 {provider!=="google"&&<><div className="ocr-model-status"><span role="status">{status}</span><button className="secondary" disabled={busy} onClick={()=>setRevision(v=>v+1)}>{t("รีเฟรชโมเดล")}</button></div>{models.length>15&&<input className="field" type="search" value={filter} onChange={e=>setFilter(e.target.value)} placeholder={t("ค้นหาโมเดล")}/>}<label>{t("ระบุ model ID เอง")}<input className="field" disabled={busy} value={model} maxLength={200} onChange={e=>setModel(e.target.value)} placeholder="model-id"/></label></>}
 <p className="hint">{provider==="ollama"?t("ข้อความส่งไปยัง Ollama ในเครื่อง"):t("ข้อความจะส่งไปยังบริการที่เลือกและอาจมีค่าใช้จ่าย")} {provider!=="google"&&provider!=="ollama"&&t("คีย์ OCR เก็บแยกใน Windows Credential Manager")}</p></section>;
}
