import { sessionCache } from "../../shared/cache/session-cache";
import {useEffect,useRef,useState,type RefObject} from "react";
import type {ToolInvoke} from "../../shared/runtime/tool-runtime";
type Candidate={path:string|null;pid:number;creation_time:string|null};
type Task={key:string;pid:number;token:string};
/** Load only visible executable icons, deduplicate paths and limit native work. */
export function useProcessIcons(call:ToolInvoke,rows:Candidate[],table:RefObject<HTMLDivElement>){
 const [icons,setIcons]=useState<Record<string,string|null>>({});
 const failedAt=useRef(new Map<string,number>());const requested=useRef(new Set<string>());const queue=useRef<Task[]>([]);const running=useRef(0);const alive=useRef(false);const callRef=useRef(call);callRef.current=call;
 useEffect(()=>{alive.current=true;return()=>{alive.current=false;for(const task of queue.current)requested.current.delete(task.key);queue.current=[]}},[]);
 useEffect(()=>{
  const root=table.current;if(!root)return;
  const pump=()=>{while(alive.current&&running.current<4&&queue.current.length){const task=queue.current.shift()!;running.current++;void callRef.current<string|null>("process_icon",{pid:task.pid,creationTime:task.token}).then(url=>{if(!alive.current)return;if(url){sessionCache.set("Process Manager",task.key,url,5*60*1000);failedAt.current.delete(task.key)}else failedAt.current.set(task.key,Date.now());setIcons(old=>({...old,[task.key]:url}))}).catch(()=>{if(alive.current){failedAt.current.set(task.key,Date.now());setIcons(old=>({...old,[task.key]:null}))}}).finally(()=>{running.current--;requested.current.delete(task.key);pump()})}};
  const observer=new IntersectionObserver(entries=>{for(const entry of entries){if(!entry.isIntersecting)continue;const el=entry.target as HTMLElement;const key=el.dataset.iconKey,token=el.dataset.iconToken,pid=Number(el.dataset.iconPid);if(!key||!token||!Number.isInteger(pid)||requested.current.has(key)||(failedAt.current.has(key)&&Date.now()-failedAt.current.get(key)!<15000))continue;const cached=sessionCache.get<string>("Process Manager",key);if(cached){setIcons(old=>old[key]===cached?old:{...old,[key]:cached});continue}requested.current.add(key);queue.current.push({key,pid,token});}pump()},{root,rootMargin:"100px 0px"});
  root.querySelectorAll<HTMLElement>("[data-icon-key]").forEach(el=>observer.observe(el));
  return()=>observer.disconnect();
 },[rows,table]);
 return icons;
}
