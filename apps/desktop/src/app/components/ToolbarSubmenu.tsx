import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { t } from "../../shared/preferences/preference-store";
import { isToolbarGroup, toolbarGroups } from "../toolbar-groups";
import { isDirection, radialPosition, type Direction } from "./radial-layout";
import "./toolbar-submenu.css";

export function ToolbarSubmenu({group}:{group:string}) {
  const [error,setError]=useState("");
  const [direction,setDirection]=useState<Direction>(()=>{const value=new URLSearchParams(window.location.search).get("direction")??"up";return isDirection(value)?value:"up"});
  useEffect(()=>{const sync=()=>{document.documentElement.dataset.theme=localStorage.getItem("kutilities-theme")==="light"?"light":"dark"};window.addEventListener("storage",sync);sync();return()=>window.removeEventListener("storage",sync)},[]);
  useEffect(()=>{const dismiss=(e:KeyboardEvent)=>{if(e.key==="Escape")void invoke("toolbar_submenu_dismiss").catch(error=>setError(String(error)))};window.addEventListener("keydown",dismiss);return()=>window.removeEventListener("keydown",dismiss)},[]);
  useEffect(()=>{let disposed=false;let unlisten:undefined|(()=>void);void listen<string>("toolbar-submenu-layout",event=>{if(isDirection(event.payload))setDirection(event.payload)}).then(stop=>{if(disposed)stop();else unlisten=stop}).catch(()=>{});return()=>{disposed=true;unlisten?.()}},[]);
  if(!isToolbarGroup(group))return null;
  return <main className="toolbar-submenu" role="menu" aria-label={group==="files"?"Disk Management & File Tools":"Network Tools"}>
    {toolbarGroups[group].map((item,index)=><button key={item.id} style={radialPosition(index,toolbarGroups[group].length,direction)} role="menuitem" title={t(item.label)} aria-label={t(item.label)} onClick={()=>void invoke("toolbar_submenu_select",{group,section:item.id}).catch(e=>setError(String(e)))}><item.icon size={21}/></button>)}
    {error&&<span role="alert">{error}</span>}
  </main>;
}
