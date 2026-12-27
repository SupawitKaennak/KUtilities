import { Component, lazy, Suspense, type ComponentType, type ReactNode } from "react";
import type { ToolId } from "../shared/contracts/tool-definitions";
import type { ToolbarSection } from "./toolbar-groups";
import { t } from "../shared/preferences/preference-store";

const DiskCleanup=lazy(()=>import("../features/storage/StorageTools").then(m=>({default:m.DiskCleanup})));
const FileRecovery=lazy(()=>import("../features/storage/StorageTools").then(m=>({default:m.FileRecovery})));
const DiskAnalyzer=lazy(()=>import("../features/storage/DiskAnalyzer"));
const UniversalConverter=lazy(()=>import("../features/converter/UniversalConverter"));
const SystemMonitor=lazy(()=>import("../features/system-monitor/SystemMonitor"));
const RamCleanup=lazy(()=>import("../features/memory-cleanup/RamCleanup"));
const ProcessManager=lazy(()=>import("../features/process/ProcessManager"));
const ZoneEditor=lazy(()=>import("../features/window-manager/ZoneEditor"));
const LauncherPanel=lazy(()=>import("../features/launcher/LauncherPanel"));
const StorageHub=lazy(()=>import("../features/storage/StorageHub"));
const CapturePanel=lazy(()=>import("../features/screen-capture/CapturePanel"));
const OcrPanel=lazy(()=>import("../features/ocr/OcrPanel"));
const NetworkPanel=lazy(()=>import("../features/network/NetworkPanel"));
const AiPanel=lazy(()=>import("../features/ai/AiPanel"));
const ClipboardPanel=lazy(()=>import("../features/clipboard/ClipboardPanel"));
const MacroPanel=lazy(()=>import("../features/automation/MacroPanel"));

type Props={id:ToolId;drive:string;section?:ToolbarSection;onClose:()=>void;onOpen:(id:ToolId)=>void;onStorage:(id:"clean"|"recovery",drive:string)=>void};
type PanelProps=Omit<Props,"id">;
/** Adapters isolate feature-specific props from the desktop shell. */
const panels:Partial<Record<ToolId,ComponentType<PanelProps>>>= {
 monitor:({onClose})=><SystemMonitor onClose={onClose}/>,
 ram:()=> <RamCleanup/>,
 process:()=> <ProcessManager/>,
 media:({onClose})=><UniversalConverter onClose={onClose}/>,
 clean:({drive,onClose})=><DiskCleanup drive={drive} onClose={onClose}/>,
 recovery:({drive,onClose})=><FileRecovery drive={drive} onClose={onClose}/>,
 disk:({onClose,onStorage})=><DiskAnalyzer onClose={onClose} onStorage={onStorage}/>,
 windows:({onClose})=><ZoneEditor onClose={onClose}/>,
 launcher:()=> <LauncherPanel/>,clipboard:()=> <ClipboardPanel/>,macro:({section})=> <MacroPanel initialSection={section==="mouse"||section==="auto-clicker"?section:"keyboard"}/>,
 ocr:()=> <OcrPanel/>,network:({section})=> <NetworkPanel initialTab={section==="firewall"?"firewall":"diagnostics"}/>,ai:()=> <AiPanel/>,
 capture:({onOpen})=><CapturePanel onOpenOcr={()=>onOpen("ocr")}/>,files:({onClose,section})=> <StorageHub onClose={onClose} initialTab={section==="clean"||section==="recovery"?section:"disk"}/>,
};
class ToolLoadBoundary extends Component<{children:ReactNode},{failed:boolean}>{
 state={failed:false};
 static getDerivedStateFromError(){return {failed:true}}
 render(){return this.state.failed?<p role="alert">{t("โหลดเครื่องมือไม่สำเร็จ กรุณาปิดแล้วเปิด KUtilities ใหม่")}</p>:this.props.children}
}
export function ToolContent({id,...props}:Props){const Panel=panels[id];return Panel?<ToolLoadBoundary key={id}><Suspense fallback={<p role="status">{t("กำลังโหลดเครื่องมือ…")}</p>}><Panel {...props}/></Suspense></ToolLoadBoundary>:null}
