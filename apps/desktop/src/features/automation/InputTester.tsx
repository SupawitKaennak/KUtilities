import { useEffect, useState } from "react";
import { Keyboard, MousePointer2 } from "lucide-react";
import { ansiKeys, keyboardHeight, keyboardWidth } from "./keyboard-layout";
import { mouseButtonName, physicalKeyId } from "./input-tester-model";
import { t } from "../../shared/preferences/preference-store";
import "./input-tester.css";

type Props = { active: boolean; disabled: boolean; onChange: (active: boolean) => void };
export default function InputTester({active, disabled, onChange}:Props) {
  const [heldKeys,setHeldKeys]=useState<Set<string>>(()=>new Set());
  const [heldMouse,setHeldMouse]=useState<Set<string>>(()=>new Set());
  const [wheel,setWheel]=useState("");
  useEffect(()=>{
    if(!active)return;
    let wheelTimer:ReturnType<typeof setTimeout>|undefined;
    const key=(event:KeyboardEvent)=>{
      const id=physicalKeyId(event.code); if(!id)return;
      if(event.code!=="Tab")event.preventDefault();
      setHeldKeys(previous=>{const next=new Set(previous);if(event.type==="keydown")next.add(id);else next.delete(id);return next});
    };
    const mouse=(event:MouseEvent)=>{
      const name=mouseButtonName(event.button);if(!name)return;
      if(event.button>1)event.preventDefault();
      setHeldMouse(previous=>{const next=new Set(previous);if(event.type==="mousedown")next.add(name);else next.delete(name);return next});
    };
    const scroll=(event:WheelEvent)=>{setWheel(event.deltaY<0?"up":"down");clearTimeout(wheelTimer);wheelTimer=setTimeout(()=>setWheel(""),300)};
    const reset=()=>{setHeldKeys(new Set());setHeldMouse(new Set());setWheel("")};
    const context=(event:MouseEvent)=>event.preventDefault();
    window.addEventListener("keydown",key,true);window.addEventListener("keyup",key,true);
    window.addEventListener("mousedown",mouse,true);window.addEventListener("mouseup",mouse,true);
    window.addEventListener("wheel",scroll,true);window.addEventListener("blur",reset);window.addEventListener("contextmenu",context,true);
    return()=>{clearTimeout(wheelTimer);window.removeEventListener("keydown",key,true);window.removeEventListener("keyup",key,true);window.removeEventListener("mousedown",mouse,true);window.removeEventListener("mouseup",mouse,true);window.removeEventListener("wheel",scroll,true);window.removeEventListener("blur",reset);window.removeEventListener("contextmenu",context,true);reset()};
  },[active]);
  return <section className="macro-group input-tester"><div className="macro-section-head"><div><h3><Keyboard size={16}/><MousePointer2 size={16}/> {t("ทดสอบ Keyboard และ Mouse")}</h3><p>{t("แสดงปุ่มที่กำลังกดเมื่อหน้าต่างโปรแกรมอยู่ด้านหน้า")}</p></div><button type="button" className={active?"primary":"secondary"} disabled={disabled} onClick={()=>onChange(!active)}>{t(active?"ออกจากโหมดทดสอบ":"เริ่มทดสอบ")}</button></div>
    {active&&<><p className="hint">{t("ปุ่มลัด Macro และ Auto Clicker หยุดชั่วคราวระหว่างทดสอบ")}</p><div className="macro-keyboard-wrap"><div className="macro-keyboard-full input-tester-keyboard" role="img" aria-label={t("แป้นพิมพ์ ANSI แสดงปุ่มที่กด")}>
      {ansiKeys.map(({id,label,x,y,width,height})=><span key={id} style={{left:`calc(${x/keyboardWidth*100}% + 2px)`,top:`calc(${y/keyboardHeight*100}% + 2px)`,width:`calc(${width/keyboardWidth*100}% - 4px)`,height:`calc(${height/keyboardHeight*100}% - 4px)`}} className={`macro-key ${heldKeys.has(id)?"selected":""}`}>{label}</span>)}
    </div></div><div className="input-tester-mouse"><strong>Mouse</strong><div className="input-tester-mouse-map" aria-label={t("ปุ่มเมาส์ที่กด")}>
      {[["left","Left"],["middle","Middle"],["right","Right"],["back","X1"],["forward","X2"]].map(([name,label])=><span key={name} className={`input-tester-mouse-button ${name} ${heldMouse.has(name)?"selected":""}`}>{label}</span>)}
      <span className={`input-tester-wheel ${wheel?"selected":""}`}>{wheel==="up"?"↑":wheel==="down"?"↓":"↕"}</span>
    </div><p className="hint">{t("กดปุ่มหรือหมุนล้อเพื่อทดสอบ · ผลจะแสดงขณะหน้าต่างนี้มีโฟกัส")}</p></div></>}
  </section>;
}
