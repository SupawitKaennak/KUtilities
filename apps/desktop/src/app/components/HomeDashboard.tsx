import { CacheManager } from "./CacheManager";
import { ThirdPartyCredits } from "../../shared/dependencies/ThirdPartyCredits";
import { Box, PanelTop, Sparkles } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import { PreferencesControls } from "../../shared/preferences/preferences";
import { activityLabel, toolActivity, type ToolId } from "../../shared/background/background-status";
import { useBackground } from "../../shared/background/background-context";
import { tools } from "../tool-catalog";
import { version } from "../../../package.json";
type Props={transitioning:boolean;barBusy:boolean;onOpen:(id:ToolId)=>void;onChangeBar:(mode:"vertical"|"horizontal"|null)=>Promise<void>;background:ReturnType<typeof useBackground>};
export function HomeDashboard({transitioning,barBusy,onOpen,onChangeBar,background}:Props){
 return <div className="shell mx-auto max-w-[1100px] px-6 pb-12 pt-8 md:px-12 md:pt-12">
      <header className="flex items-center justify-between gap-4 border-b border-white/[0.09] pb-7">
        <div className="flex items-center gap-3.5"><div className="brand-icon"><Box size={23} strokeWidth={1.8}/></div><div><div className="flex items-center gap-2"><h1 className="text-xl font-semibold tracking-tight">KUtilities</h1><span className="version">EARLY ACCESS</span></div><p className="mt-0.5 text-[13px] text-zinc-500">Rust-powered Windows productivity suite</p></div></div>
        <div className="home-window-controls"><button className="mini-enter" disabled={transitioning||barBusy} onClick={()=>void onChangeBar("horizontal")}><PanelTop size={16}/>{t("วงล้อเครื่องมือ")}</button><CacheManager/><PreferencesControls/></div>
      </header>
      <section className="intro"><div className="eyebrow"><Sparkles size={13}/> YOUR EVERYDAY TOOLKIT</div><h2>Everything you need,<br/><span>one place.</span></h2><p>{t("เครื่องมือเล็ก ๆ ที่ช่วยให้ทุกวันของคุณง่ายขึ้น")}</p></section>
      <div className="mb-4 flex items-end justify-between"><div><h3 className="text-sm font-semibold text-zinc-200">{t("เครื่องมือทั้งหมด")}</h3><p className="mt-1 text-xs text-zinc-500">{t("เลือกเครื่องมือเพื่อเริ่มใช้งาน")}</p></div><span className="text-xs text-zinc-600">{tools.length} utilities</span></div>
      {background.error&&<p className="background-status-error" role="alert">{t("ตรวจสถานะไม่สำเร็จ")}: {background.error}</p>}
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {tools.map(tool => {const status=toolActivity(background.state,tool.id);const failure=background.stopErrors[tool.id];const stopping=background.stopping.has(tool.id);const label=stopping?t("กำลังหยุด…"):failure?t("หยุดไม่สำเร็จ"):status?t(activityLabel(status.kind)):"";const detail=failure|| (status?`${label}: ${status.details.join(", ")}`:label);return <div key={tool.id} className={`tool-card group text-left ${status||failure||stopping?"has-status":""}`}>{label&&<span className={`tool-card-status ${failure?"failed":status?.kind??"running"}`} title={detail}><span aria-hidden="true"/>{label}</span>}<button className="tool-card-open" disabled={stopping} onClick={() => onOpen(tool.id)} title={detail||undefined} aria-label={`${tool.name}${tool.ready ? "" : t(" (อยู่ระหว่างพัฒนา)")}${detail?` · ${detail}`:""}`}><div className="flex items-start justify-between"><div className="tool-icon"><tool.icon size={20} strokeWidth={1.7}/></div>{!tool.ready && <span className="soon">SOON</span>}{tool.ready && <span className="card-arrow">↗</span>}</div><div className="mt-4 text-sm font-semibold text-zinc-100">{tool.name}</div><div className="mt-1 text-xs text-zinc-500">{t(tool.description)}</div></button>{(status||failure||stopping)&&<button className="tool-card-stop" disabled={stopping} onClick={()=>void background.stop(tool.id)} title={failure||t("หยุด {0}",tool.name)} aria-label={t("หยุด {0}",tool.name)}><span className="mini-stop-icon"/>{stopping?t("กำลังหยุด…"):t("หยุด")}</button>}{failure&&<span className="sr-only" role="alert">{failure}</span>}</div>})}
      </div>
      <ThirdPartyCredits/><footer className="mt-8 flex flex-wrap items-center justify-between gap-3 border-t border-white/[0.07] pt-5 text-xs text-zinc-600"><span>{t("สร้างด้วย Rust + Tauri")}</span><span>v{version} · Made for Windows</span></footer>
    </div>;
}
