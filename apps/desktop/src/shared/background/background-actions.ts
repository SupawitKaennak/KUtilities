import { allStopTargets, findTool, type ToolId } from "../contracts/tool-definitions.ts";
export type DeactivateInvoke=(command:string,args:{tool:string})=>Promise<unknown>;
export async function stopToolWith(invoke:DeactivateInvoke,tool:ToolId,notify:(tool:ToolId)=>void):Promise<void>{
  const tools=findTool(tool)?.stopTargets;
  if(!tools?.length)throw new Error(`No background task for ${tool}`);
  const results=await Promise.allSettled(tools.map(target=>invoke("deactivate_tool",{tool:target})));
  if(results.some(result=>result.status==="fulfilled"))notify(tool);
  const failures=results.filter((result):result is PromiseRejectedResult=>result.status==="rejected");
  if(failures.length)throw new Error(failures.map(failure=>String(failure.reason)).join("; "));
}
/** Attempt every stop even if an earlier operation fails; never report all stopped on partial failure. */
export async function stopAllWith(invoke:(command:string,args?:{tool:string})=>Promise<unknown>,notify:(tool:"all")=>void):Promise<void>{
  const operations=[Promise.resolve().then(()=>invoke("stop_automation")),...allStopTargets.map(tool=>Promise.resolve().then(()=>invoke("deactivate_tool",{tool})))];
  const results=await Promise.allSettled(operations);
  const failures=results.filter((result):result is PromiseRejectedResult=>result.status==="rejected");
  if(failures.length)throw new Error(failures.map(failure=>String(failure.reason)).join("; "));
  notify("all");
}
export function stoppedTool(event:Event,tool:ToolId):boolean {
  const detail=(event as CustomEvent<{tool?:ToolId|"all"}>).detail;
  return detail?.tool===tool||detail?.tool==="all";
}
export function dispatchStopped(tool:ToolId|"all"):void {
  window.dispatchEvent(new CustomEvent("kutilities-background-stopped",{detail:{tool}}));
}
