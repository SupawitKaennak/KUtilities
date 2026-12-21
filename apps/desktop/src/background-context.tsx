import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { invoke as rawInvoke, isTauri } from "@tauri-apps/api/core";
import { emptyBackground, type BackgroundState, type ToolId } from "./background-status";
import { dispatchStopped, stopToolWith } from "./background-actions";

type BackgroundContextValue = { state:BackgroundState; stopping:ReadonlySet<ToolId>; error:string; stopErrors:Partial<Record<ToolId,string>>; stop:(tool:ToolId)=>Promise<void> };
const BackgroundContext=createContext<BackgroundContextValue|null>(null);
export async function stopAllBackground() {
  await rawInvoke("stop_automation");
  const results=await Promise.allSettled(["launcher","clicker","macro","monitor","disk","media","clean","recovery","ai","clipboard"].map(tool=>rawInvoke("deactivate_tool",{tool})));
  dispatchStopped("all");
  const errors=results.filter((r):r is PromiseRejectedResult=>r.status==="rejected");
  if(errors.length)throw new Error(errors.map(e=>String(e.reason)).join("; "));
}
export function BackgroundProvider({children}:{children:ReactNode}){
  const [state,setState]=useState<BackgroundState>(emptyBackground);
  const [stopping,setStopping]=useState<ReadonlySet<ToolId>>(new Set());
  const [pollError,setPollError]=useState("");
  const [stopErrors,setStopErrors]=useState<Partial<Record<ToolId,string>>>({});
  const sequence=useRef(0);const stoppingRef=useRef(new Set<ToolId>());
  const refresh=useCallback(async()=>{
    const request=++sequence.current;
    try{const value=await rawInvoke<BackgroundState>("background_status");if(request===sequence.current){setState(value);setPollError("")}}
    catch(e){if(request===sequence.current)setPollError(String(e))}
  },[]);
  useEffect(()=>{if(!isTauri())return;let alive=true;let timer:ReturnType<typeof setTimeout>;const tick=async()=>{await refresh();if(alive)timer=setTimeout(tick,700)};void tick();return()=>{alive=false;sequence.current++;clearTimeout(timer)}},[refresh]);
  const stop=useCallback(async(tool:ToolId)=>{
    if(stoppingRef.current.has(tool))return;
    stoppingRef.current.add(tool);setStopping(new Set(stoppingRef.current));
    setStopErrors(old=>{const next={...old};delete next[tool];return next});
    try{await stopToolWith((command,args)=>rawInvoke(command,args),tool,dispatchStopped)}
    catch(e){setStopErrors(old=>({...old,[tool]:String(e)}))}
    finally{stoppingRef.current.delete(tool);setStopping(new Set(stoppingRef.current));await refresh()}
  },[refresh]);
  return <BackgroundContext.Provider value={{state,stopping,error:pollError,stopErrors,stop}}>{children}</BackgroundContext.Provider>;
}
export function useBackground():BackgroundContextValue {
  const context=useContext(BackgroundContext);
  if(!context)throw new Error("BackgroundProvider is missing");
  return context;
}
