import React from "react";
import { createRoot } from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import App from "./app/App";
import "./styles";
import { BackgroundProvider } from "./shared/background/background-context";
import { ToolbarSubmenu } from "./app/components/ToolbarSubmenu";
import { scheduleStartupReveal } from "./app/startup-ready";

function MainApplication(){
  React.useEffect(()=>{
    if(!isTauri())return;
    return scheduleStartupReveal({frame:cb=>window.requestAnimationFrame(cb),cancelFrame:id=>window.cancelAnimationFrame(id),timer:(cb,delay)=>window.setTimeout(cb,delay),cancelTimer:id=>window.clearTimeout(id)},()=>{
      void invoke("reveal_main_window").catch(error=>console.error("Could not display the main window",error));
    });
  },[]);
  return <BackgroundProvider><App/></BackgroundProvider>;
}

const submenu=new URLSearchParams(location.search).get("toolbar-submenu");
if(submenu)document.documentElement.classList.add("submenu-document");
createRoot(document.getElementById("root")!).render(<React.StrictMode>{submenu?<ToolbarSubmenu group={submenu}/>:<MainApplication/>}</React.StrictMode>);
