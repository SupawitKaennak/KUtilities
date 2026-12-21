import { useSessionState } from "../../shared/cache/use-session-state";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { usePanelTask } from "../../shared/ui/usePanelTask";
import { PanelFeedback } from "../../shared/ui/PanelFeedback";
import { FileText } from "lucide-react";
import { FileCleanup } from "./FileCleanup";
type Stats={characters:number;words:number;lines:number;bytes:number};
export default function FileToolsPanel(){
 const call=useToolCall();const {busy,error,message,run:action}=usePanelTask();const [text,setText]=useSessionState("File Tools","text","");const [stats,setStats]=useSessionState<{text:string;value:Stats}|null>("File Tools","stats-v2",null);
 return <div> <><p className="hint">{t("วางข้อความเพื่อนับจำนวนอักขระ คำ บรรทัด และไบต์ UTF-8")}</p><textarea className="input" value={text} onChange={e => { setText(e.target.value); setStats(null); }} placeholder={t("วางหรือพิมพ์ข้อความที่นี่...")}/><button className="primary mt-3" disabled={busy} onClick={() => void action(async () => setStats({text,value:await call<Stats>("analyze_text", {text})}))}><FileText size={15}/>{t(" วิเคราะห์ข้อความ")}</button>{stats?.text===text && <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">{[[t("อักขระ"),stats.value.characters],[t("คำ"),stats.value.words],[t("บรรทัด"),stats.value.lines],[t("ไบต์"),stats.value.bytes]].map(([label,value]) => <div className="stat" key={label}><div className="text-xs text-zinc-500">{label}</div><div className="mt-1 text-lg font-semibold">{value}</div></div>)}</div>}<p className="mt-3 text-xs leading-relaxed text-zinc-600">{t("นับคำโดยแบ่งตามช่องว่าง จึงอาจไม่ตรงกับการตัดคำภาษาไทย")}</p><FileCleanup/></><PanelFeedback message={message} error={error}/></div>;
}
