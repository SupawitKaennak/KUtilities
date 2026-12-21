import type { CSSProperties, MouseEventHandler, ReactNode } from "react";
import { Box, PanelTop, PanelLeft, Maximize2, Pin } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import { activityLabel, toolActivity, type ToolId } from "../../shared/background/background-status";
import { useBackground } from "../../shared/background/background-context";
import { useToolbarTooltip } from "../window/toolbar-tooltip";
import { tools } from "../tool-catalog";
type Props={barMode:"vertical"|"horizontal";barBusy:boolean;transitioning:boolean;pinned:boolean;error:string;setError:(value:string)=>void;onOpenFromBar:(id:ToolId)=>Promise<void>;onChangeBar:(mode:"vertical"|"horizontal"|null)=>Promise<void>;onTogglePin:()=>Promise<void>;onDragBar:MouseEventHandler<HTMLElement>;transitionNotice:ReactNode;tooltip:ReturnType<typeof useToolbarTooltip>;background:ReturnType<typeof useBackground>};
export function MiniToolbar({barMode,barBusy,transitioning,pinned,error,setError,onOpenFromBar,onChangeBar,onTogglePin,onDragBar,transitionNotice,tooltip,background}:Props){
return <main className={`mini-bar mini-bar-${barMode}`} style={{"--mini-rows":tools.length+(background.error?4:3)+1} as CSSProperties} aria-label={t("แถบเครื่องมือขนาดเล็ก")} onMouseDown={onDragBar}>
    <div className="mini-brand" {...tooltip.bind("KUtilities")}><Box size={18}/><span>K</span></div>
    <div className="mini-tools" role="toolbar" aria-label={t("เครื่องมือทั้งหมด")} aria-orientation={barMode}>
      {tools.map(tool=>{const status=toolActivity(background.state,tool.id);const failure=background.stopErrors[tool.id];const stopping=background.stopping.has(tool.id);const detail=status?`${t(activityLabel(status.kind))}: ${status.details.join(", ")}`:"";const label=detail?`${tool.name} · ${detail}`:tool.name;return <div className={`mini-tool-entry ${status||failure||stopping?"has-stop":""}`} key={tool.id}><button {...tooltip.bind(tool.name)} disabled={barBusy||transitioning||stopping} onClick={()=>void onOpenFromBar(tool.id)} aria-label={label}><tool.icon size={19}/>{status&&<span className={`mini-tool-status ${status.kind}`} aria-hidden="true"/>}</button>{(status||failure||stopping)&&<button {...tooltip.bind(failure||t("หยุด {0}",tool.name))} className="mini-tool-stop" disabled={stopping} onClick={()=>void background.stop(tool.id)} aria-label={t("หยุด {0}",tool.name)}><span className="mini-stop-icon"/></button>}{failure&&<span className="sr-only" role="alert">{failure}</span>}</div>})}
    </div>
    <div className="mini-controls">
      {background.error&&<span className="mini-status-error" title={background.error} role="alert" aria-label={`${t("ตรวจสถานะไม่สำเร็จ")}: ${background.error}`}>!</span>}
      <button {...tooltip.bind(t(barMode==="vertical"?"เปลี่ยนเป็นแนวนอน":"เปลี่ยนเป็นแนวตั้ง"))} disabled={barBusy||transitioning} onClick={()=>void onChangeBar(barMode==="vertical"?"horizontal":"vertical")} aria-label={t(barMode==="vertical"?"เปลี่ยนเป็นแนวนอน":"เปลี่ยนเป็นแนวตั้ง")}>{barMode==="vertical"?<PanelTop size={17}/>:<PanelLeft size={17}/>}</button>
      <button {...tooltip.bind(t("แสดงทับหน้าต่างอื่น"))} disabled={barBusy||transitioning} className={pinned?"active":""} aria-pressed={pinned} onClick={()=>void onTogglePin()} aria-label={t("แสดงทับหน้าต่างอื่น")}><Pin size={16}/></button>
      <button {...tooltip.bind(t("กลับสู่หน้าต่างปกติ"))} disabled={barBusy||transitioning} onClick={()=>void onChangeBar(null)} aria-label={t("กลับสู่หน้าต่างปกติ")}><Maximize2 size={16}/></button>
    </div>{error&&<div className="mini-error" role="alert" title={error}><span>{error}</span><button onClick={()=>setError("")} aria-label={t("ปิดข้อความ")}>×</button></div>}{transitionNotice}
  </main>;
}
