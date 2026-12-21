import { useState } from "react";
/** Isolated async action state for one tool panel. */
export function usePanelTask(){
 const [busy,setBusy]=useState(false);const [error,setError]=useState("");const [message,setMessage]=useState("");
 const run=async(fn:()=>Promise<void>)=>{setBusy(true);setError("");setMessage("");try{await fn()}catch(e){setError(String(e))}finally{setBusy(false)}};
 return {busy,error,setError,message,setMessage,run};
}
