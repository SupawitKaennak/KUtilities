import type { ComponentType } from "react";
import type { ToolId } from "../shared/contracts/tool-definitions";
import { DiskCleanup, FileRecovery } from "../features/storage/StorageTools";
import DiskAnalyzer from "../features/storage/DiskAnalyzer";
import UniversalConverter from "../features/converter/UniversalConverter";
import SystemMonitor from "../features/system-monitor/SystemMonitor";
import ProcessManager from "../features/process/ProcessManager";
import ZoneEditor from "../features/window-manager/ZoneEditor";
import LauncherPanel from "../features/launcher/LauncherPanel";
import StorageHub from "../features/storage/StorageHub";
import CapturePanel from "../features/screen-capture/CapturePanel";
import OcrPanel from "../features/ocr/OcrPanel";
import NetworkPanel from "../features/network/NetworkPanel";
import AiPanel from "../features/ai/AiPanel";
import ClipboardPanel from "../features/clipboard/ClipboardPanel";
import MacroPanel from "../features/automation/MacroPanel";
import type { ToolbarSection } from "./toolbar-groups";

type Props={id:ToolId;drive:string;section?:ToolbarSection;onClose:()=>void;onOpen:(id:ToolId)=>void;onStorage:(id:"clean"|"recovery",drive:string)=>void};
type PanelProps=Omit<Props,"id">;
/** Adapters isolate feature-specific props from the desktop shell. */
const panels:Partial<Record<ToolId,ComponentType<PanelProps>>>= {
 monitor:({onClose})=><SystemMonitor onClose={onClose}/>,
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
export function ToolContent({id,...props}:Props){const Panel=panels[id];return Panel?<Panel {...props}/>:null}
