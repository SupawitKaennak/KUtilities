import { invoke, isTauri } from "@tauri-apps/api/core";
import { KeyVault, type KeyProvider } from "./key-vault";
import type { ToolId } from "../../shared/contracts/tool-definitions";
import { defaultSettings, readSettings, serializeSettings, type Provider } from "./assistant-settings";

export type { Provider } from "./assistant-settings";
export type Message={role:"user"|"assistant";content:string};
type State={provider:Provider;models:Record<Provider,string>;keys:Record<Exclude<Provider,"ollama">,string>;threads:Partial<Record<ToolId,Message[]>>;drafts:Partial<Record<ToolId,string>>;pending:Partial<Record<ToolId,boolean>>;errors:Partial<Record<ToolId,string>>;credentialErrors:Partial<Record<KeyProvider,string>>};
let settings=defaultSettings();try{settings=readSettings(localStorage.getItem("kutilities-ai-settings"))}catch{}
let state:State={...settings,keys:{openai:"",gemini:"",openrouter:""},threads:{},drafts:{},pending:{},errors:{},credentialErrors:{}};
const listeners=new Set<()=>void>();
const publish=(next:State)=>{state=next;listeners.forEach(fn=>fn())};
export const assistantSnapshot=()=>state;
export const subscribeAssistant=(fn:()=>void)=>{listeners.add(fn);return()=>listeners.delete(fn)};
const saveSettings=(next:State)=>{try{localStorage.setItem("kutilities-ai-settings",serializeSettings(next))}catch{}};
export const setProvider=(provider:Provider)=>{const next={...state,provider};publish(next);saveSettings(next)};
export const setModel=(provider:Provider,model:string)=>{const next={...state,models:{...state.models,[provider]:model}};publish(next);saveSettings(next)};
const vault=new KeyVault((command,args)=>invoke(command,args));
const keyProviders:KeyProvider[]=["openai","gemini","openrouter"];
let hydration:Promise<void>|undefined;
export function hydrateKeys(){if(!isTauri())return Promise.resolve();return hydration??=Promise.all(keyProviders.map(async provider=>{try{const value=await vault.load(provider);if(value!==undefined&&value!==null)publish({...state,keys:{...state.keys,[provider]:value}})}catch(e){publish({...state,credentialErrors:{...state.credentialErrors,[provider]:String(e)}})}})).then(()=>{})}
export const flushKeySaves=()=>vault.flush();
export const setKey=(provider:KeyProvider,key:string)=>{publish({...state,keys:{...state.keys,[provider]:key}});if(!isTauri())return;void vault.save(provider,key).then(()=>{if(state.keys[provider]===key)publish({...state,credentialErrors:{...state.credentialErrors,[provider]:""}})}).catch(error=>{if(state.keys[provider]===key)publish({...state,credentialErrors:{...state.credentialErrors,[provider]:String(error)}})})};
export const setDraft=(tool:ToolId,text:string)=>publish({...state,drafts:{...state.drafts,[tool]:text}});
export const clearThread=(tool:ToolId)=>{if(state.pending[tool])return;publish({...state,threads:{...state.threads,[tool]:[]},errors:{...state.errors,[tool]:""}})};
const context:Partial<Record<ToolId,string>>={launcher:"Quick Launcher",clipboard:"Clipboard",capture:"Screen Capture",disk:"Disk Analyzer",clean:"Disk Cleanup",recovery:"File Recovery",files:"File Tools",monitor:"System Monitor",process:"Process Manager",windows:"Window Manager",ocr:"OCR & Translate",media:"Universal File Converter",macro:"Macro Recorder",network:"Network Tools",ai:"AI Assistant"};
export function localPrompt(tool:ToolId,messages:Message[]){return `You are the KUtilities assistant for ${context[tool]??"KUtilities"} on Windows. Help in the user's language. You cannot see files, system state or screen and cannot perform actions.\n\n${messages.map(m=>`${m.role}: ${m.content}`).join("\n\n")}\n\nassistant:`}
export async function sendAssistant(tool:ToolId){
 if(state.pending[tool])return;
 const provider=state.provider, model=state.models[provider].trim(), prompt=(state.drafts[tool]??"").trim();
 const key=provider==="ollama"?"":state.keys[provider].trim();
 if(!model||!prompt||(provider!=="ollama"&&!key)){publish({...state,errors:{...state.errors,[tool]:"กรุณาเลือกรุ่น ใส่ข้อความ และ API key สำหรับบริการออนไลน์"}});return}
 if(prompt.length>8000){publish({...state,errors:{...state.errors,[tool]:"ข้อความยาวเกิน 8,000 ตัวอักษร"}});return}
 if(!isTauri()){publish({...state,errors:{...state.errors,[tool]:"เปิดผ่านแอป KUtilities บน Windows"}});return}
 let previous=(state.threads[tool]??[]).slice(-14);
 while(previous.length&&new TextEncoder().encode(JSON.stringify([...previous,{role:"user",content:prompt}])).length>19000)previous=previous.slice(2);
 const messages:Message[]=[...previous,{role:"user",content:prompt}];
 publish({...state,pending:{...state.pending,[tool]:true},errors:{...state.errors,[tool]:""}});
 try{
  const response=provider==="ollama"?await invoke<string>("ai_ask",{model,prompt:localPrompt(tool,messages)}):await invoke<string>("ai_cloud_ask",{request:{provider,model,apiKey:key,tool,messages}});
  publish({...state,threads:{...state.threads,[tool]:[...messages,{role:"assistant",content:response}].slice(-16)},drafts:{...state.drafts,[tool]:""},pending:{...state.pending,[tool]:false}});
 }catch(e){publish({...state,errors:{...state.errors,[tool]:String(e)},pending:{...state.pending,[tool]:false}})}
}
