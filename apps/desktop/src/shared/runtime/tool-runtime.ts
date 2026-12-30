import { useCallback, useState } from "react";
import { invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";
import { toolGate } from "./tool-gate";
export type ToolInvoke=<T>(command:string,args?:Record<string,unknown>)=>Promise<T>;
export function createToolInvoke():ToolInvoke {
 const session=toolGate.current();
 return <T,>(command:string,args?:Record<string,unknown>)=>toolGate.track(()=>tauriInvoke<T>(command,args),session);
}
export function useToolInvoke():ToolInvoke {
 const [invoke]=useState<ToolInvoke>(()=>createToolInvoke());
 return invoke;
}
export function useToolCall():ToolInvoke {
 const invoke=useToolInvoke();
 return useCallback(<T,>(command:string,args?:Record<string,unknown>)=>{
  if(!isTauri())return Promise.reject(new Error("เปิดผ่านแอป KUtilities บน Windows"));
  return invoke<T>(command,args);
 },[invoke]);
}
