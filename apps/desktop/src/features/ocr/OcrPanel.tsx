import { invoke as invokeRaw } from "@tauri-apps/api/core";
import { DependencyNotice } from "../../shared/dependencies/DependencyNotice";
import SdxlSettings from "./SdxlSettings";
import TranslationSettings from "./TranslationSettings";
import { keySnapshot, subscribeKeys, readTranslationConfig, saveTranslationConfig } from "./translation-store";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ClipboardPaste, ImagePlus, Scan, Download, Languages, Copy } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { usePanelTask } from "../../shared/ui/usePanelTask";
import { PanelFeedback } from "../../shared/ui/PanelFeedback";
import { renderImage } from "./render";
import { readOcrLanguages, updateOcrLanguages } from "./language-preferences";
import { closeOverlay, overlaySnapshot, startScreenOverlay, subscribeOverlay } from "./screen-overlay-session";
import { beginInpaintWorkspace, clearInpaintWorkspace, completeInpaintWorkspace, failInpaintWorkspace, getInpaintWorkspace, restoreInpaintImage, subscribeInpaintWorkspace, updateInpaintWorkspace } from "./inpaint-workspace";
import { getOcrDraft, setOcrDraft, updateOcrDraft } from "./draft-workspace";
import type { OcrResult, TextBlock } from "./types";

const readBase64=(blob:Blob)=>new Promise<string>((resolve,reject)=>{const r=new FileReader();r.onerror=()=>reject(new Error("Unable to read image"));r.onload=()=>resolve(String(r.result).split(",")[1]);r.readAsDataURL(blob)});
const loadImage=(url:string)=>new Promise<HTMLImageElement>((resolve,reject)=>{const img=new Image();img.onload=()=>resolve(img);img.onerror=()=>reject(new Error("Invalid image"));img.src=url});
const sleep=(ms:number)=>new Promise(resolve=>setTimeout(resolve,ms));

export default function OcrPanel(){
 const call=useToolCall(),task=usePanelTask();
 const workspace=useSyncExternalStore(subscribeInpaintWorkspace,getInpaintWorkspace,getInpaintWorkspace);
 const overlay=useSyncExternalStore(subscribeOverlay,overlaySnapshot,overlaySnapshot);
 const [translation,setTranslation]=useState(readTranslationConfig),credentials=useSyncExternalStore(subscribeKeys,keySnapshot,keySnapshot);
 const [tab,setTab]=useState<"work"|"provider"|"models">("work");
 useEffect(()=>saveTranslationConfig(translation),[translation]);
 const [source,setSource]=useState(""),[language,setLanguage]=useState(()=>readOcrLanguages().language),[target,setTarget]=useState(()=>readOcrLanguages().target),[blocks,setBlocks]=useState<TextBlock[]>([]),[view,setView]=useState(true);
 const [cleanVersion,setCleanVersion]=useState(0),[paddleReady,setPaddleReady]=useState<boolean|undefined>(),[capture,setCapture]=useState(false);
 const generation=useRef(0),fileRef=useRef<HTMLInputElement>(null),canvasRef=useRef<HTMLCanvasElement>(null),imageRef=useRef<HTMLImageElement|null>(null),cleanedRef=useRef<HTMLImageElement|null>(null),urlRef=useRef(""),viewJob=useRef<number|null>(null);
 const inpainting=workspace?.status==="running",overlayBusy=overlay.phase==="selecting"||overlay.phase==="processing",busy=task.busy||inpainting||overlayBusy;
 const currentWorkspace=workspace&&workspace.id===viewJob.current?workspace:null;

 useEffect(()=>{let alive=true;void call<{thai:boolean;multi:boolean}>("paddle_models_status").then(v=>{if(alive)setPaddleReady(v.thai&&v.multi)}).catch(()=>{if(alive)setPaddleReady(false)});return()=>{alive=false}},[]);
 useEffect(()=>()=>{generation.current++;if(urlRef.current)URL.revokeObjectURL(urlRef.current)},[]);

 // Restore a normal OCR draft without storing images on disk. Inpaint jobs take priority.
 useEffect(()=>{
  if(getInpaintWorkspace()||imageRef.current)return;
  const draft=getOcrDraft();if(!draft)return;
  const url=URL.createObjectURL(draft.blob),revision=generation.current;let alive=true;
  void loadImage(url).then(img=>{if(!alive||generation.current!==revision||imageRef.current){URL.revokeObjectURL(url);return}
   urlRef.current=url;imageRef.current=img;setSource(url);setBlocks(draft.blocks);setLanguage(draft.language);setTarget(draft.target);updateOcrLanguages({language:draft.language,target:draft.target});setView(draft.view);
  }).catch(()=>URL.revokeObjectURL(url));
  return()=>{alive=false};
 },[]);

 // A running (or just-completed) job owns a session-only image snapshot. Reopen it automatically.
 useEffect(()=>{
  if(!workspace||imageRef.current)return;
  const id=workspace.id,revision=generation.current;let alive=true;
  void restoreInpaintImage(id,loadImage,()=>alive&&generation.current===revision&&!imageRef.current,(img,latest)=>{
   generation.current++;viewJob.current=id;imageRef.current=img;cleanedRef.current=null;
   setSource(latest.source);setBlocks(latest.blocks);setLanguage(latest.language);setTarget(latest.target);updateOcrLanguages({language:latest.language,target:latest.target});setView(latest.view);setCleanVersion(v=>v+1);
  }).catch(e=>{if(alive)task.setError(String(e))});
  return()=>{alive=false};
 },[workspace?.id]);

 // A changed mask invalidates the old inpaint result; keep the image and edits for a retry.
 useEffect(()=>{
  if(workspace?.id===viewJob.current&&workspace?.status==="needs-retry"&&cleanedRef.current){cleanedRef.current=null;setCleanVersion(v=>v+1)}
 },[workspace?.id,workspace?.status]);

 // Apply only the result belonging to the image currently displayed; text edits are retained.
 useEffect(()=>{
  if(!workspace||workspace.id!==viewJob.current||workspace.status!=="complete"||!workspace.cleaned)return;
  const id=workspace.id,cleaned=workspace.cleaned,revision=generation.current;let alive=true;
  void loadImage(cleaned).then(img=>{
   const latest=getInpaintWorkspace();
   if(!alive||generation.current!==revision||viewJob.current!==id||latest?.id!==id||latest.cleaned!==cleaned)return;
   cleanedRef.current=img;setCleanVersion(v=>v+1);
  }).catch(e=>{if(alive)task.setError(String(e))});
  return()=>{alive=false};
 },[workspace?.id,workspace?.status,workspace?.cleaned,source]);

 const translate=async(items:TextBlock[],id:number)=>{
  if(!items.length)return;
  const texts=items.map(b=>b.text.replace(/[\r\n]+/g," "));
  const provider=translation.provider;
  const result=provider==="google"?await call<string[]>("translate_google",{texts,target}):await call<string[]>("ocr_translate_ai",{request:{provider,apiKey:provider==="ollama"?"":credentials.keys[provider],model:translation.models[provider],baseUrl:translation.baseUrl,target,texts}});
  if(generation.current===id){const next=items.map((b,i)=>({...b,translation:result[i]??""}));setBlocks(next);updateOcrDraft({blocks:next});if(viewJob.current!==null)updateInpaintWorkspace(viewJob.current,{blocks:next})}
 };
 const process=async(blob:Blob)=>{
  if(getInpaintWorkspace()?.status==="running")throw new Error(t("รอให้ SDXL ทำงานเสร็จก่อนเปลี่ยนภาพ"));
  if(blob.size>24*1024*1024)throw new Error(t("ภาพใหญ่เกิน 24 MB"));
  setTab("work");
  const id=++generation.current,url=URL.createObjectURL(blob);
  let img:HTMLImageElement;try{img=await loadImage(url)}catch(e){URL.revokeObjectURL(url);throw e}
  if(img.naturalWidth*img.naturalHeight>16000000){URL.revokeObjectURL(url);throw new Error(t("ภาพใหญ่เกิน 16 ล้านพิกเซล"))}
  if(generation.current!==id){URL.revokeObjectURL(url);return}
  clearInpaintWorkspace();viewJob.current=null;if(urlRef.current)URL.revokeObjectURL(urlRef.current);
  urlRef.current=url;imageRef.current=img;cleanedRef.current=null;setOcrDraft({blob,blocks:[],language,target,view:true});setCleanVersion(v=>v+1);setSource(url);setBlocks([]);setView(true);
  const data=await readBase64(blob),result=await call<OcrResult[]>("paddle_ocr",{image:data,language});
  if(generation.current!==id)return;
  const items=result.map(b=>({...b,translation:"",color:"",border:""}));setBlocks(items);updateOcrDraft({blocks:items});
  if(!items.length){task.setMessage(t("ไม่พบข้อความในภาพ"));return}
  await translate(items,id);
 };
 useEffect(()=>{const handle=(event:ClipboardEvent)=>{
  if(busy)return;const el=event.target as HTMLElement;if(el?.closest("input, textarea, [contenteditable=true]"))return;
  const image=Array.from(event.clipboardData?.files??[]).find(f=>f.type.startsWith("image/"));if(image){event.preventDefault();void task.run(()=>process(image))}
 };window.addEventListener("paste",handle);return()=>window.removeEventListener("paste",handle)},[language,target,busy,translation,credentials]);
 useEffect(()=>{if(!imageRef.current||!canvasRef.current)return;const output=renderImage(imageRef.current,blocks,view,cleanedRef.current);const canvas=canvasRef.current;canvas.width=output.width;canvas.height=output.height;canvas.getContext("2d")?.drawImage(output,0,0)},[source,blocks,view,cleanVersion]);
 const fromClipboard=()=>task.run(async()=>{const bytes=await call<ArrayBuffer>("ocr_clipboard_png");await process(new Blob([bytes],{type:"image/png"}))});
 const screen=()=>task.run(async()=>{
  const seq=await call<number>("ocr_clipboard_sequence"),win=getCurrentWindow();setCapture(true);await win.hide();
  try {await call("launch_tool",{tool:"screen-capture"});let changed=false;
   for(let i=0;i<600;i++){await sleep(100);const [next,cancelled]=await call<[number,boolean]>("ocr_capture_status");if(cancelled)throw new Error(t("ยกเลิกการจับภาพแล้ว"));if(next!==seq){changed=true;break}}
   if(!changed)throw new Error(t("ไม่ได้จับภาพภายในเวลาที่กำหนด"));
   const bytes=await call<ArrayBuffer>("ocr_clipboard_png");await win.show();await win.setFocus();setCapture(false);await process(new Blob([bytes],{type:"image/png"}));
  }finally{setCapture(false);await win.show();await win.setFocus()}
 });
 const update=(i:number,patch:Partial<TextBlock>)=>{
  const next=blocks.map((b,n)=>n===i?{...b,...patch}:b);
  if(patch.translation!==undefined&&!!patch.translation.trim()!==!!blocks[i].translation.trim()){cleanedRef.current=null;setCleanVersion(v=>v+1)}
  setBlocks(next);updateOcrDraft({blocks:next});if(viewJob.current!==null)updateInpaintWorkspace(viewJob.current,{blocks:next});
 };
 const runInpaint=()=>{
  try{
   if(getInpaintWorkspace()?.status==="running")return;
   const img=imageRef.current;if(!img)throw new Error("No source image");
   const picture=document.createElement("canvas");picture.width=img.naturalWidth;picture.height=img.naturalHeight;const pc=picture.getContext("2d");if(!pc)throw new Error("Canvas unavailable");pc.drawImage(img,0,0);
   const mask=document.createElement("canvas");mask.width=picture.width;mask.height=picture.height;const mc=mask.getContext("2d");if(!mc)throw new Error("Canvas unavailable");mc.fillStyle="black";mc.fillRect(0,0,mask.width,mask.height);mc.fillStyle="white";mc.strokeStyle="white";mc.lineWidth=4;mc.lineJoin="round";
   blocks.filter(b=>b.translation.trim()).forEach(b=>{mc.beginPath();b.quad.forEach((p,i)=>i?mc.lineTo(p[0],p[1]):mc.moveTo(p[0],p[1]));mc.closePath();mc.fill();mc.stroke()});
   const pictureData=picture.toDataURL("image/png"),maskData=mask.toDataURL("image/png");
   const jobId=beginInpaintWorkspace({source:pictureData,blocks,language,target,view});viewJob.current=jobId;task.setError("");task.setMessage("");
   void invokeRaw<string>("sdxl_inpaint",{image:pictureData.split(",")[1],mask:maskData.split(",")[1]})
    .then(output=>completeInpaintWorkspace(jobId,`data:image/png;base64,${output}`))
    .catch(error=>failInpaintWorkspace(jobId,String(error)));
  }catch(e){task.setError(String(e))}
 };
 const download=()=>{if(!imageRef.current)return;renderImage(imageRef.current,blocks,true,cleanedRef.current).toBlob(blob=>{if(!blob)return;const url=URL.createObjectURL(blob),a=document.createElement("a");a.href=url;a.download="kutilities-translated.png";a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)},"image/png")};
 const changeLanguage=(value:string)=>{setLanguage(value);updateOcrLanguages({language:value});updateOcrDraft({language:value});if(viewJob.current!==null)updateInpaintWorkspace(viewJob.current,{language:value})};
 const changeTarget=(value:string)=>{setTarget(value);updateOcrLanguages({target:value});updateOcrDraft({target:value});if(viewJob.current!==null)updateInpaintWorkspace(viewJob.current,{target:value})};
 const toggleView=()=>{const next=!view;setView(next);updateOcrDraft({view:next});if(viewJob.current!==null)updateInpaintWorkspace(viewJob.current,{view:next})};
 const workspaceMessage=currentWorkspace?.status==="complete"?t("เติมพื้นหลังเสร็จแล้ว"):currentWorkspace?.status==="needs-retry"?t("ตำแหน่งข้อความเปลี่ยน กรุณาประมวลผล SDXL ใหม่"):"";
 const workspaceError=currentWorkspace?.status==="failed"?currentWorkspace.error:"";
 return <div className="ocr-workspace">
  <div className="ocr-tabs" role="tablist" aria-label={t("ส่วนของ OCR และการแปล")}>{([["work","แปลภาพ"],["provider","ตั้งค่าบริการแปล"],["models","โมเดลและเครื่องมือเสริม"]] as const).map(([id,label])=><button key={id} id={`ocr-tab-${id}`} role="tab" aria-selected={tab===id} aria-controls={`ocr-panel-${id}`} onClick={()=>setTab(id)}>{t(label)}</button>)}</div>
  {busy&&<p className="hint" role="status">{overlayBusy?t("กำลังแปลพื้นที่หน้าจอ…"):capture?t("เลือกพื้นที่ด้วยเครื่องมือจับภาพ Windows…"):inpainting?t("กำลังเติมพื้นหลังด้วย SDXL อาจใช้เวลาหลายนาที…"):t("กำลังอ่านข้อความและแปล…")}</p>}
  <PanelFeedback message={task.message||workspaceMessage} error={task.error||workspaceError||overlay.error}/>
  <section className="ocr-tab-panel" role="tabpanel" id="ocr-panel-work" aria-labelledby="ocr-tab-work" hidden={tab!=="work"}>
  <p className="hint">{t("วางภาพด้วย Ctrl+V เลือกไฟล์ หรือจับภาพหน้าจอ · อ่านภาพในเครื่องด้วย PaddleOCR และเลือกบริการแปลข้อความได้")}</p>
  <div className="ocr-toolbar"><button className="secondary" disabled={busy} onClick={()=>fileRef.current?.click()}><ImagePlus size={15}/>{t("เลือกภาพ")}</button><input ref={fileRef} type="file" accept="image/*" hidden onChange={e=>{const f=e.target.files?.[0];e.target.value="";if(f)void task.run(()=>process(f))}}/><button className="secondary" disabled={busy} onClick={()=>void fromClipboard()}><ClipboardPaste size={15}/>{t("วางภาพ")}</button><button className="secondary" disabled={busy} onClick={()=>void screen()}><Scan size={15}/>{t("จับภาพหน้าจอ")}</button><button className="secondary" disabled={busy} onClick={()=>void startScreenOverlay({language,target,translation})}><Languages size={15}/>{t("แปลทับหน้าจอ")}</button>{overlay.phase==="visible"&&<button className="secondary" onClick={()=>void closeOverlay()}>{t("ปิด overlay")}</button>}</div>
  <p className="hint">{t("ลากเลือกพื้นที่บนจอเพื่อแปลทับตำแหน่งเดิม · ใช้บริการแปลที่เลือก · ปิดหรือเลือกพื้นที่ใหม่ได้จากแถบ overlay")}</p>
  <p className="hint">{t("เลือกได้ครั้งละหนึ่งจอ · บางเกมโหมดเต็มจอหรือเนื้อหาที่ป้องกันอาจจับภาพไม่ได้")}</p>
  <div className="ocr-settings"><label>{t("ภาษาต้นฉบับ (OCR)")}<select value={language} disabled={busy} onChange={e=>changeLanguage(e.target.value)}><option value="multi">English / 日本語 / 中文</option><option value="thai">ไทย / English</option></select></label><label>{t("แปลเป็น")}<select value={target} disabled={busy} onChange={e=>changeTarget(e.target.value)}><option value="th">ไทย</option><option value="en">English</option><option value="ja">日本語</option><option value="zh-CN">中文</option><option value="ko">한국어</option><option value="fr">Français</option><option value="de">Deutsch</option><option value="es">Español</option></select></label><button className="primary" disabled={busy||!blocks.length} onClick={()=>void task.run(()=>translate(blocks,generation.current))}><Languages size={15}/>{t("แปลอีกครั้ง")}</button></div>
  <div className="ocr-provider-summary"><span>{t("บริการแปลที่ใช้อยู่")}: <strong>{({google:"Google Translate",openai:"OpenAI",gemini:"Gemini",groq:"Groq",openrouter:"OpenRouter",ollama:"Ollama",custom:"OpenAI-compatible"} as const)[translation.provider]}</strong></span><button className="secondary" onClick={()=>setTab("provider")}>{t("ตั้งค่า")}</button></div>
  {source?<><div className="ocr-preview-header"><strong>{t("ภาพตัวอย่าง")}</strong><div><button className="secondary" onClick={toggleView}>{view?t("ดูภาพต้นฉบับ"):t("ดูภาพแปล")}</button><button className="secondary" onClick={download}><Download size={14}/>{t("บันทึก PNG")}</button></div></div><div className="ocr-preview"><canvas ref={canvasRef}/></div><p className="hint">{t("ตำแหน่ง มุม สี และพื้นหลังเป็นค่าประมาณ ตรวจสอบและแก้ไขก่อนบันทึก")}</p></>:<div className="ocr-empty"><ImagePlus size={28}/><strong>{t("วางภาพที่นี่ด้วย Ctrl+V")}</strong><span>{t("หรือเลือกภาพ / จับภาพหน้าจอ")}</span></div>}
  {!!blocks.length&&<section className="ocr-blocks"><div className="ocr-preview-header"><strong>{t("ข้อความที่ตรวจพบ")} ({blocks.length})</strong><button className="secondary" onClick={()=>void call("write_clipboard",{text:blocks.map(b=>b.text).join("\n")})}><Copy size={14}/>{t("คัดลอกต้นฉบับ")}</button></div>{blocks.map((b,i)=><div className="ocr-block" key={i}><div className="ocr-block-original"><span>{i+1}</span><p>{b.text}</p><small>{Math.round(b.confidence*100)}%</small></div><div className="ocr-block-edit"><input value={b.translation} placeholder={t("ใส่คำแปล")} onChange={e=>update(i,{translation:e.target.value})}/><label title={t("สีตัวอักษร")}><input type="color" value={b.color||"#ffffff"} onChange={e=>update(i,{color:e.target.value})}/></label><label title={t("สีขอบตัวอักษร")}><input type="color" value={b.border||"#000000"} onChange={e=>update(i,{border:e.target.value})}/></label></div></div>)}</section>}
  </section>
  <section className="ocr-tab-panel" role="tabpanel" id="ocr-panel-provider" aria-labelledby="ocr-tab-provider" hidden={tab!=="provider"}><TranslationSettings config={translation} setConfig={setTranslation} busy={busy}/></section>
  <section className="ocr-tab-panel" role="tabpanel" id="ocr-panel-models" aria-labelledby="ocr-tab-models" hidden={tab!=="models"}>
   <DependencyNotice owner="ocr" items={[{id:"paddleocr",name:"PaddleOCR ONNX",purpose:"โมเดลอ่านข้อความในเครื่อง",installed:paddleReady}]}/>
   <SdxlSettings ready={!!source&&blocks.some(b=>!!b.translation.trim())} busy={busy} onInpaint={runInpaint}/>
  </section>
 </div>;
}
