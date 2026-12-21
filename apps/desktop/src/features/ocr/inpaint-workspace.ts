import type { TextBlock } from "./types";

export type InpaintState = "running"|"complete"|"failed"|"needs-retry";
export type InpaintWorkspace = {
 id:number; source:string; blocks:TextBlock[]; language:string; target:string; view:boolean;
 status:InpaintState; cleaned:string|null; error:string; requestedMask:string;
};
type WorkspaceInput=Pick<InpaintWorkspace,"source"|"blocks"|"language"|"target"|"view">;
type WorkspacePatch=Partial<Pick<InpaintWorkspace,"blocks"|"language"|"target"|"view">>;
let current:InpaintWorkspace|null=null;
let sequence=0;
const listeners=new Set<()=>void>();
const copyBlocks=(blocks:TextBlock[])=>blocks.map(block=>({...block,quad:block.quad.map(([x,y])=>[x,y] as [number,number])}));
const maskOf=(blocks:TextBlock[])=>blocks.map(block=>block.translation.trim()?"1":"0").join("");
const publish=()=>listeners.forEach(listener=>listener());
export function subscribeInpaintWorkspace(listener:()=>void){listeners.add(listener);return()=>{listeners.delete(listener)}}
export function getInpaintWorkspace(){return current}
export function beginInpaintWorkspace(value:WorkspaceInput){
 if(current?.status==="running")throw new Error("SDXL is already running");
 const blocks=copyBlocks(value.blocks);const id=++sequence;
 current={...value,blocks,id,status:"running",cleaned:null,error:"",requestedMask:maskOf(blocks)};
 publish();return id;
}
export function updateInpaintWorkspace(id:number,patch:WorkspacePatch){
 if(!current||current.id!==id)return;
 const blocks=patch.blocks?copyBlocks(patch.blocks):current.blocks;
 const invalidated=current.status==="complete"&&maskOf(blocks)!==current.requestedMask;
 current={...current,...patch,blocks,...(invalidated?{status:"needs-retry" as const,cleaned:null}: {})};publish();
}
export function completeInpaintWorkspace(id:number,cleaned:string){
 if(!current||current.id!==id||current.status!=="running")return;
 const valid=maskOf(current.blocks)===current.requestedMask;
 current={...current,status:valid?"complete":"needs-retry",cleaned:valid?cleaned:null,error:""};publish();
}
export function failInpaintWorkspace(id:number,error:string){
 if(!current||current.id!==id||current.status!=="running")return;
 current={...current,status:"failed",cleaned:null,error};publish();
}
export function clearInpaintWorkspace(){if(!current||current.status==="running")return false;current=null;publish();return true}
/** Restore only if this panel is still open and the job has not been replaced. */
export async function restoreInpaintImage<T>(id:number,load:(source:string)=>Promise<T>,canApply:()=>boolean,apply:(image:T,workspace:InpaintWorkspace)=>void){
 const initial=getInpaintWorkspace();
 if(!initial||initial.id!==id||!canApply())return false;
 const image=await load(initial.source),latest=getInpaintWorkspace();
 if(!canApply()||!latest||latest.id!==id||latest.source!==initial.source)return false;
 apply(image,latest);return true;
}
