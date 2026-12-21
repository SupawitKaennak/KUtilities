import type { MouseEventHandler, ReactNode } from "react";
import { Sparkles, X } from "lucide-react";
import { useState } from "react";
import AssistantPanel from "../../features/ai/AssistantPanel";
import { t } from "../../shared/preferences/preference-store";
import { PreferencesControls } from "../../shared/preferences/preferences";
import type { ToolId } from "../../shared/contracts/tool-definitions";
import type { Tool } from "../tool-catalog";
type Props={selected:Tool;active:ToolId|null;onClose:()=>void;onDragPopup:MouseEventHandler<HTMLDivElement>;children:ReactNode};
export function ToolDialog({selected,active,onClose,onDragPopup,children}:Props){
 const [showAssistant,setShowAssistant]=useState(false);
 return <div className="overlay" onMouseDown={e=>{if(e.target===e.currentTarget)onClose()}}><section className={selected.popup==="macro"?"dialog macro-dialog":selected.popup==="wide"?"dialog workspace-dialog":"dialog"} role="dialog" aria-modal="true" aria-labelledby="dialog-title"><div className="popup-titlebar flex items-start justify-between gap-4 border-b border-white/[0.08] pb-5" onMouseDown={onDragPopup}><div className="flex items-center gap-3"><div className="tool-icon"><selected.icon size={20}/></div><div><h2 id="dialog-title" className="font-semibold">{selected.name}</h2><p className="mt-1 text-xs text-zinc-500">{t(selected.description)}</p></div></div><div className="dialog-actions">{selected.id!=="ai"&&<button className="preference-button" onClick={()=>setShowAssistant(v=>!v)} aria-expanded={showAssistant} aria-label={t("ผู้ช่วย AI")} title={t("ผู้ช่วย AI")}><Sparkles size={15}/><span>AI</span></button>}<PreferencesControls tool={active??undefined}/><button className="close" onClick={onClose} aria-label={t("ปิด")}><X size={18}/></button></div></div>{showAssistant&&selected.id!=="ai"&&<AssistantPanel tool={selected.id}/>}{children}</section></div>;
}
