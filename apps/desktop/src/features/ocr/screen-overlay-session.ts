import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { loadTranslationKey, keySnapshot, type TranslationConfig } from "./translation-store";
import { renderImage } from "./render";
import type { OcrResult, TextBlock } from "./types";

type Options = { language:string; target:string; translation:TranslationConfig };
type Phase = "idle"|"selecting"|"processing"|"visible"|"error";
type Snapshot = { phase:Phase; error:string };
type Capture = { image:string; session:number };
let snapshot:Snapshot={phase:"idle",error:""};
let generation=0, options:Options|null=null, listener:Promise<void>|null=null;
const subscribers=new Set<()=>void>();
export const overlaySnapshot=()=>snapshot;
export const subscribeOverlay=(fn:()=>void)=>{subscribers.add(fn);return()=>subscribers.delete(fn)};
function update(phase:Phase,error=""){snapshot={phase,error};subscribers.forEach(fn=>fn())}
async function restoreMain(){const window=getCurrentWindow();await window.show();await window.setFocus()}
const loadImage=(url:string)=>new Promise<HTMLImageElement>((resolve,reject)=>{const image=new Image();image.onload=()=>resolve(image);image.onerror=()=>reject(new Error("Could not load captured image"));image.src=url});

async function ensureListener(){
 if(!listener)listener=listen<string>("ocr-overlay-action",event=>{
  if(event.payload==="close"||event.payload==="stop")void closeOverlay().catch(()=>{});
  else if(event.payload==="retry"&&options){const next=options;void begin(next)}
 }).then(()=>{}).catch(error=>{listener=null;throw error});
 await listener;
}

export async function closeOverlay(){
 const id=++generation;options=null;update("idle");
 try{await invoke("ocr_overlay_close")}finally{if(id===generation)await restoreMain()}
}

export async function startScreenOverlay(next:Options){
 if(!isTauri()){update("error","Open KUtilities on Windows to capture the screen");return}
 if(snapshot.phase==="selecting"||snapshot.phase==="processing")return;
 update("selecting");
 try{await ensureListener();await begin(next)}catch(error){update("error",String(error));try{await restoreMain()}catch{}}
}

async function begin(next:Options){
 const id=++generation;options=next;let session:number|undefined,controls=false;
 update("selecting");
 try{
  await invoke("ocr_overlay_close");
  if(id!==generation)return;
  await getCurrentWindow().hide();
  const capture=await invoke<Capture|null>("ocr_overlay_capture");
  if(id!==generation)return;
  if(!capture){options=null;update("idle");await restoreMain();return}
  session=capture.session;
  await invoke("ocr_overlay_controls",{session});controls=true;
  if(id!==generation)return;
  update("processing");
  const recognized=await invoke<OcrResult[]>("paddle_ocr",{image:capture.image,language:next.language});
  if(id!==generation)return;
  if(!recognized.length){await invoke("ocr_overlay_status",{session,status:"empty"});update("visible");return}
  const texts=recognized.map(block=>block.text.replace(/[\r\n]+/g," "));
  const provider=next.translation.provider;
  if(provider!=="google"&&provider!=="ollama")await loadTranslationKey(provider);
  if(id!==generation)return;
  const translations=provider==="google"?await invoke<string[]>("translate_google",{texts,target:next.target}):await invoke<string[]>("ocr_translate_ai",{request:{provider,apiKey:provider==="ollama"?"":keySnapshot().keys[provider],model:next.translation.models[provider],baseUrl:next.translation.baseUrl,target:next.target,texts}});
  if(id!==generation)return;
  if(translations.length!==recognized.length)throw new Error("Translation did not return all text blocks");
  const blocks:TextBlock[]=recognized.map((block,index)=>({...block,translation:translations[index]??"",color:"",border:""}));
  const image=await loadImage(`data:image/png;base64,${capture.image}`);
  if(id!==generation)return;
  const overlay=renderImage(image,blocks,true,null,true).toDataURL("image/png");
  await invoke("ocr_overlay_show",{session,image:overlay});
  if(id!==generation)return;
  await invoke("ocr_overlay_status",{session,status:"done"});
  if(id===generation)update("visible");
 }catch(error){
  if(id!==generation)return;
  const message=String(error);update("error",message);
  if(controls&&session!==undefined){try{await invoke("ocr_overlay_status",{session,status:message.slice(0,1000)})}catch{}}
  else {options=null;try{await invoke("ocr_overlay_close")}catch{}try{await restoreMain()}catch{}}
 }
}
