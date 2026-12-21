import { useCallback, useEffect, useRef, useState, type FocusEvent, type PointerEvent } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

type TargetEvent = PointerEvent<HTMLElement> | FocusEvent<HTMLElement>;
export function useToolbarTooltip(vertical:boolean){
  const [native,setNative]=useState(isTauri());
  const sequence=useRef(Date.now()*1000);const timer=useRef<ReturnType<typeof setTimeout>|null>(null);
  const hide=useCallback(()=>{
    if(timer.current!==null){clearTimeout(timer.current);timer.current=null}
    const request=sequence.current=Math.max(sequence.current+1,Date.now()*1000);
    if(isTauri())void invoke("hide_toolbar_tooltip",{sequence:request}).catch(()=>{});
  },[]);
  const show=useCallback((event:TargetEvent,label:string)=>{
    if(!native)return;
    if(timer.current!==null)clearTimeout(timer.current);
    const bounds=event.currentTarget.getBoundingClientRect();
    const rect={x:bounds.left,y:bounds.top,width:bounds.width,height:bounds.height};
    const request=sequence.current=Math.max(sequence.current+1,Date.now()*1000);
    timer.current=setTimeout(()=>{timer.current=null;void invoke("show_toolbar_tooltip",{sequence:request,text:label,rect,vertical}).catch(()=>setNative(false))},200);
  },[native,vertical]);
  useEffect(()=>{window.addEventListener("blur",hide);return()=>{window.removeEventListener("blur",hide);hide()}},[hide]);
  const bind=(label:string)=>({title:native?undefined:label,onPointerEnter:(e:PointerEvent<HTMLElement>)=>show(e,label),onPointerLeave:hide,onFocus:(e:FocusEvent<HTMLElement>)=>show(e,label),onBlur:hide});
  return {bind,hide};
}
