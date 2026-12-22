import {useEffect,useRef,useState} from "react";
import {isTauri} from "@tauri-apps/api/core";
import {stoppedTool} from "../../shared/background/background-actions";
import {useToolCall} from "../../shared/runtime/tool-runtime";

/** Serialize updates and invalidate delayed work after the menu is stopped. */
export function useAutoHotkey(command:string,disable:string,args:Record<string,unknown>,validation:string,idle:boolean){
 const call=useToolCall(),callRef=useRef(call);callRef.current=call;
 const [error,setError]=useState(""),[active,setActive]=useState(false);
 const queue=useRef<Promise<void>>(Promise.resolve()),revision=useRef(0),suspended=useRef<string|null>(null),mounted=useRef(false);
 const signature=JSON.stringify({args,validation});
 useEffect(()=>{mounted.current=true;const stop=(e:Event)=>{if(!stoppedTool(e,"macro"))return;revision.current++;suspended.current=signature;setActive(false);queue.current=queue.current.catch(()=>{}).then(async()=>{try{await callRef.current(disable)}catch{}})};window.addEventListener("kutilities-background-stopped",stop);return()=>{mounted.current=false;revision.current++;window.removeEventListener("kutilities-background-stopped",stop)}},[signature,disable]);
 useEffect(()=>{
  if(!isTauri()||!idle||suspended.current===signature)return;
  suspended.current=null;const serial=++revision.current;
  const timer=setTimeout(()=>{queue.current=queue.current.catch(()=>{}).then(async()=>{
   if(serial!==revision.current||!mounted.current)return;
   try{if(validation){await callRef.current(disable);if(serial===revision.current){setActive(false);setError(validation)}}else{await callRef.current(command,args);if(serial===revision.current){setError("");setActive(true)}}}
   catch(e){if(serial===revision.current){try{await callRef.current(disable)}catch{}if(serial===revision.current){setActive(false);setError(String(e))}}}
  })},250);
  return()=>{clearTimeout(timer);revision.current++};
 },[signature,idle,command,disable]);
 return {active,error};
}
