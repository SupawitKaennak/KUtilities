import { useEffect, useState } from "react";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { loadClickerSettings, loadSavedClickerSettings } from "./clicker-settings";
import { isShortcut, type Shortcut } from "./pattern-model";
import { useAutoHotkey } from "./use-auto-hotkey";
import { ShortcutRow } from "./ShortcutRow";
type Status={mode:string;completed:number;error:string|null};
export default function ClickerPanel({testing=false,onActiveChange}:{testing?:boolean;onActiveChange?:(active:boolean)=>void}){
 const call=useToolCall(),[initial]=useState(loadClickerSettings),[shortcut,setShortcut]=useState<Shortcut>({key:loadSavedClickerSettings()?initial.key:0,modifiers:initial.modifiers,keys:initial.keys,hid:initial.hid});
 const [interval,setIntervalValue]=useState(String(initial.intervalMs)),[count,setCount]=useState(String(initial.count)),[button,setButton]=useState(initial.button),[status,setStatus]=useState<Status>({mode:"idle",completed:0,error:null});
 const ms=Number(interval),n=Number(count),valid=interval.trim()&&Number.isInteger(ms)&&ms>=1&&ms<=60000&&count.trim()&&Number.isInteger(n)&&n>=1&&n<=10000&&isShortcut(shortcut);
 const hotkey=useAutoHotkey("configure_clicker_hotkey","disable_clicker_hotkey",{settings:{...shortcut,intervalMs:valid?ms:1,count:valid?n:1,button}},(testing?t("ปุ่มลัดหยุดชั่วคราวระหว่างทดสอบ"):valid?"":t("ตรวจสอบปุ่มลัด ระยะห่าง และจำนวนครั้ง")),status.mode==="idle");
 useEffect(()=>{onActiveChange?.(hotkey.active)},[hotkey.active,onActiveChange]);
 useEffect(()=>{let done=false;let timer:ReturnType<typeof setTimeout>;const tick=async()=>{try{const v=await call<Status>("automation_status");if(!done)setStatus(v)}catch{}if(!done)timer=setTimeout(tick,400)};void tick();return()=>{done=true;clearTimeout(timer)}},[]);
 useEffect(()=>{try{localStorage.setItem("kutilities-clicker-settings",JSON.stringify({...shortcut,intervalMs:ms,count:n,button}))}catch{}},[shortcut,interval,count,button]);
 const disabled=status.mode!=="idle";
 return <div className="macro-config-columns"><section><h3>Auto Clicker</h3><label>{t("ระยะห่าง (1–60,000 มิลลิวินาที)")}<input className="field" type="number" value={interval} disabled={disabled} onChange={e=>setIntervalValue(e.target.value)}/></label><label>{t("จำนวนครั้ง (1–10,000)")}<input className="field" type="number" value={count} disabled={disabled} onChange={e=>setCount(e.target.value)}/></label><label>{t("ปุ่มเมาส์")}<select className="tool-select" value={button} disabled={disabled} onChange={e=>setButton(e.target.value)}><option value="left">{t("ซ้าย")}</option><option value="right">{t("ขวา")}</option></select></label><p className="hint">{t("สถานะ: ")}{status.mode==="clicking"?t("กำลังคลิก"):t("พร้อมใช้งาน")} · {status.completed.toLocaleString()} {t("ครั้ง")}</p></section><section><h3>{t("ปุ่มลัด Auto Clicker")}</h3><ShortcutRow label={t("เริ่ม / หยุด")} value={shortcut} disabled={disabled} onChange={setShortcut}/><p className="hint">{t("ปุ่มเมาส์ที่ใช้เป็นปุ่มลัดยังคลิกตามปกติ แนะนำใช้ปุ่มข้าง X1/X2")}</p><p className="hint">{hotkey.error||(hotkey.active?t("ตั้งค่าอัตโนมัติแล้ว"):t("กำลังตั้งค่าปุ่มลัด"))}</p></section></div>;
}
