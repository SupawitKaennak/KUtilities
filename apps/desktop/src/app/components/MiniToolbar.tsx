import { useRef, type CSSProperties, type MouseEventHandler } from "react";
import { Box, Maximize2, Pin, Power } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { t } from "../../shared/preferences/preference-store";
import { activityLabel, toolActivity, type ToolId } from "../../shared/background/background-status";
import { findTool } from "../../shared/contracts/tool-definitions";
import { useBackground } from "../../shared/background/background-context";
import { useToolbarTooltip } from "../window/toolbar-tooltip";
import { tools } from "../tool-catalog";
import { isToolbarGroup, toolbarGroups, type ToolbarGroup, type ToolbarSection } from "../toolbar-groups";
import { wheelPoint, childAngle } from "./wheel-layout";
import { createWheelDrag } from "./wheel-drag";
import "./wheel.css";

type Props={expanded:boolean;group:ToolbarGroup|null;setGroup:(group:ToolbarGroup|null)=>void;closing:boolean;resizing:boolean;barBusy:boolean;transitioning:boolean;pinned:boolean;error:string;setError:(value:string)=>void;onOpenFromBar:(id:ToolId,section?:ToolbarSection)=>Promise<void>;onChangeBar:(mode:"vertical"|"horizontal"|null)=>Promise<void>;onToggleWheel:()=>Promise<void>;onTogglePin:()=>Promise<void>;onExit:()=>void;onDragBar:MouseEventHandler<HTMLElement>;tooltip:ReturnType<typeof useToolbarTooltip>;background:ReturnType<typeof useBackground>};
export function MiniToolbar({expanded,group,setGroup,closing,resizing,barBusy,transitioning,pinned,error,setError,onOpenFromBar,onChangeBar,onToggleWheel,onTogglePin,onExit,onDragBar,tooltip,background}:Props){
 const dragActions=useRef({onToggleWheel,setError,tooltip});
 dragActions.current={onToggleWheel,setError,tooltip};
 const drag=useRef<ReturnType<typeof createWheelDrag>|null>(null);
 if(!drag.current)drag.current=createWheelDrag({canDrag:isTauri,hideTooltip:()=>dragActions.current.tooltip.hide(),startDragging:()=>getCurrentWindow().startDragging(),onError:err=>dragActions.current.setError(t("ลากหน้าต่างไม่สำเร็จ: {0}",String(err))),onToggle:()=>void dragActions.current.onToggleWheel()});
 const busy=barBusy||transitioning;
 const statuses=tools.map(tool=>toolActivity(background.state,tool.id)).filter((status):status is NonNullable<typeof status>=>!!status); const summaryStatus=statuses.find(status=>status.kind==="recording")??statuses.find(status=>status.kind!=="shortcut")??statuses[0];
 const position=(angle:number,radius:number):CSSProperties=>{const point=wheelPoint(angle,radius);return {"--wheel-x":`${point.x}vmin`,"--wheel-y":`${point.y}vmin`} as CSSProperties};
 const groupIndex=group?tools.findIndex(tool=>tool.id===group):-1;
 const groupAngle=groupIndex<0?0:groupIndex*360/tools.length-90;
 return <main className={`wheel-stage ${expanded?"is-expanded":""} ${closing?"is-closing":""} ${resizing?"is-resizing":""}`} onMouseDown={onDragBar} aria-label={t("Popup Toolbar")}>
  {expanded&&<><div className="wheel-guide" aria-hidden="true"/><div className="wheel-tools" role="toolbar" aria-label={t("เครื่องมือทั้งหมด")}>
   {tools.map((tool,index)=>{const status=toolActivity(background.state,tool.id);const stopping=background.stopping.has(tool.id);const failure=background.stopErrors[tool.id];const detail=failure||(status?`${t(activityLabel(status.kind))}: ${status.details.join(", ")}`:"");const label=detail?`${tool.name} · ${detail}`:tool.name;return <div key={tool.id} className={`wheel-item ${group===tool.id?"is-selected":""}`} style={{...position(index*360/tools.length-90,27.5),animationDelay:`${index*12}ms`}}>
    <button className="wheel-node" {...tooltip.bind(label)} disabled={busy||stopping} aria-label={label} aria-haspopup={isToolbarGroup(tool.id)?"menu":undefined} aria-expanded={isToolbarGroup(tool.id)?group===tool.id:undefined} onClick={()=>{if(isToolbarGroup(tool.id)){setGroup(group===tool.id?null:tool.id)}else void onOpenFromBar(tool.id)}}><tool.icon size={20}/>{status&&<span className={`wheel-status ${status.kind}`} aria-hidden="true"/>}{isToolbarGroup(tool.id)&&<span className="wheel-more" aria-hidden="true">·</span>}</button>
    {(!isToolbarGroup(tool.id)||tool.id==="macro"||tool.id==="ocr")&&(status||failure||stopping)&&<button className="wheel-stop" {...tooltip.bind(failure||t("หยุด {0}",tool.name))} aria-label={t("หยุด {0}",tool.name)} disabled={stopping} onClick={()=>void background.stop(tool.id)}><span/></button>}
   </div>})}
  </div>{group&&<><div className="wheel-outer-guide" aria-hidden="true"/><div role="menu" aria-label={tools.find(tool=>tool.id===group)?.name??group}>
   {toolbarGroups[group].map((item,index)=>{const own=findTool(item.id as ToolId);const active=own?.activities.some(name=>background.state.activities.includes(name))??false;const stopping=background.stopping.has(item.id as ToolId);return <div className="wheel-item wheel-child" key={item.id} style={{...position(childAngle(groupAngle,index,toolbarGroups[group].length),41),animationDelay:`${index*30}ms`}}><button className="wheel-node" role="menuitem" {...tooltip.bind(t(item.label))} aria-label={t(item.label)} disabled={busy||stopping} onClick={()=>void onOpenFromBar(group,item.id)}><item.icon size={20}/>{active&&<span className="wheel-status running" aria-hidden="true"/>}</button>{active&&<button className="wheel-stop" {...tooltip.bind(t("หยุด {0}",item.label))} aria-label={t("หยุด {0}",item.label)} disabled={stopping} onClick={()=>void background.stop(item.id as ToolId)}><span/></button>}</div>})}
  </div></>}
  <div className="wheel-controls"><button {...tooltip.bind(t(pinned?"เลิกปักหมุด":"ปักหมุด"))} aria-label={t(pinned?"เลิกปักหมุด":"ปักหมุด")} aria-pressed={pinned} className={pinned?"active":""} disabled={busy} onClick={()=>void onTogglePin()}><Pin size={16}/></button><button {...tooltip.bind(t("กลับสู่หน้าต่างปกติ"))} aria-label={t("กลับสู่หน้าต่างปกติ")} disabled={busy} onClick={()=>void onChangeBar(null)}><Maximize2 size={16}/></button><button {...tooltip.bind(t("ปิดโปรแกรม KUtilities"))} aria-label={t("ปิดโปรแกรม KUtilities")} disabled={busy} onClick={onExit}><Power size={16}/></button></div></>}
  <button className="wheel-center" {...tooltip.bind("KUtilities")} aria-label={expanded?t(group?"ย้อนกลับ":"ปิด Popup Toolbar"):t("เปิด Popup Toolbar")} aria-expanded={expanded} disabled={busy} onPointerDown={drag.current.pointerDown} onPointerMove={drag.current.pointerMove} onPointerCancel={drag.current.pointerCancel} onClick={event=>drag.current?.click(event.detail)}><span className="wheel-center-mark"><Box size={25}/></span>{!expanded&&summaryStatus&&<span className={`wheel-status ${summaryStatus.kind}`} aria-hidden="true"/>}</button>
  {(error||background.error)&&<div className="wheel-error" role="alert" title={error||background.error}><span>!</span><button onClick={()=>setError("")} aria-label={t("ปิดข้อความ")}>×</button></div>}
 </main>;
}
