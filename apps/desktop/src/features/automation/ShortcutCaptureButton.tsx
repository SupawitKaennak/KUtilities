import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { ScanLine } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import { hidLabel, keyLabel, type HidButton } from "./shortcut-keys";
type Snapshot={keys:number[];hid?:HidButton|null;complete:boolean;expired:boolean};
export function ShortcutCaptureButton({disabled,onCapture}:{disabled:boolean;onCapture:(keys:number[],hid?:HidButton|null)=>void}){
 const [id,setId]=useState<number|null>(null),[rawMode,setRawMode]=useState(false),[snapshot,setSnapshot]=useState<Snapshot|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState("");
 const current=useRef<number|null>(null),generation=useRef(0),mounted=useRef(true),callback=useRef(onCapture);callback.current=onCapture;
 const stop=async(token:number)=>{if(current.current===token)current.current=null;try{await invoke("end_shortcut_capture",{id:token})}catch(e){console.error("Unable to stop shortcut capture",e)}};
 useEffect(()=>{mounted.current=true;return()=>{mounted.current=false;generation.current++;const token=current.current;current.current=null;if(token!==null)void stop(token)}},[]);
 useEffect(()=>{if(id===null)return;let disposed=false;let timer:ReturnType<typeof setTimeout>;
  const poll=async()=>{try{const value=await invoke<Snapshot>("poll_shortcut_capture",{id});if(disposed)return;setSnapshot(value);if(value.expired){setError(t("หมดเวลาตรวจจับ กรุณาลองใหม่"));await stop(id);if(!disposed)setId(null);return}}catch(e){if(!disposed){setError(String(e));await stop(id);setId(null)}return}if(!disposed)timer=setTimeout(poll,100)};
  void poll();return()=>{disposed=true;clearTimeout(timer)};
 },[id]);
 const start=async(raw:boolean)=>{if(!isTauri()){setError(t("ใช้ได้ในโปรแกรม Windows"));return}const serial=++generation.current;setRawMode(raw);setBusy(true);setError("");setSnapshot(null);
  try{const token=await invoke<number>("begin_shortcut_capture",{raw});if(!mounted.current||serial!==generation.current){await stop(token);return}current.current=token;setId(token)}catch(e){if(mounted.current&&serial===generation.current)setError(String(e))}finally{if(mounted.current&&serial===generation.current)setBusy(false)}
 };
 const finish=async(apply:boolean)=>{const token=current.current;if(token===null)return;const keys=snapshot?.keys??[],hid=snapshot?.hid;generation.current++;setBusy(true);await stop(token);if(!mounted.current)return;setId(null);setSnapshot(null);setBusy(false);if(apply&&(keys.length||hid))callback.current(keys,hid)};
 return <div className="shortcut-capture"><button className="secondary shortcut-detect" type="button" disabled={disabled||busy||id!==null} onClick={()=>void start(false)}><ScanLine size={14}/>{t("ตรวจจับปุ่ม")}</button><button className="secondary shortcut-detect" type="button" disabled={disabled||busy||id!==null} onClick={()=>void start(true)}>{t("ตรวจจับ HID เมาส์ / คีย์บอร์ด")}</button>{id!==null&&<div className="shortcut-capture-panel" role="status"><strong>{t(snapshot?.complete?"ตรวจสอบปุ่มลัด":"กดปุ่มที่ต้องการพร้อมกัน")}</strong><span>{snapshot?.hid?hidLabel(snapshot.hid):snapshot?.keys.length?snapshot.keys.map(keyLabel).join(" + "):t(rawMode?"กดแล้วปล่อยปุ่มบนคีย์บอร์ดหรือ Raw HID":"รองรับปุ่มคีย์บอร์ด เมาส์ และล้อเลื่อน")}</span><div>{snapshot?.complete&&<button type="button" className="primary" disabled={busy} onClick={()=>void finish(true)}>{t("ใช้ปุ่มนี้")}</button>}<button type="button" className="secondary" disabled={busy} onClick={()=>void finish(false)}>{t("ยกเลิก")}</button></div><small>{t("ปุ่มลัด Macro หยุดชั่วคราวระหว่างตรวจจับ · หมดเวลาใน 30 วินาที")}<br/>{t("เมื่อยืนยัน ชุดปุ่มใหม่จะแทนที่ชุดเดิม")}</small></div>}{error&&<span className="feedback error" role="alert">{error}</span>}</div>;
}
