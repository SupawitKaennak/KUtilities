import type { ToolId } from "./background-status";
export type DeactivateInvoke=(command:string,args:{tool:string})=>Promise<unknown>;
const targets:Partial<Record<ToolId,readonly string[]>>={
  launcher:["launcher"],clipboard:["clipboard"],monitor:["monitor"],macro:["clicker","macro"],
  disk:["disk"],clean:["clean"],recovery:["recovery"],media:["media"],ai:["ai"],
};
export async function stopToolWith(invoke:DeactivateInvoke,tool:ToolId,notify:(tool:ToolId)=>void):Promise<void>{
  const tools=targets[tool];
  if(!tools)throw new Error(`No background task for ${tool}`);
  const results=await Promise.allSettled(tools.map(target=>invoke("deactivate_tool",{tool:target})));
  if(results.some(result=>result.status==="fulfilled"))notify(tool);
  const failures=results.filter((result):result is PromiseRejectedResult=>result.status==="rejected");
  if(failures.length)throw new Error(failures.map(failure=>String(failure.reason)).join("; "));
}
export function stoppedTool(event:Event,tool:ToolId):boolean {
  const detail=(event as CustomEvent<{tool?:ToolId|"all"}>).detail;
  return detail?.tool===tool||detail?.tool==="all";
}
export function dispatchStopped(tool:ToolId|"all"):void {
  window.dispatchEvent(new CustomEvent("kutilities-background-stopped",{detail:{tool}}));
}
