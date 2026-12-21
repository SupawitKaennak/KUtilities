import { t } from "../../shared/preferences/preference-store";
import { usePanelTask } from "../../shared/ui/usePanelTask";
import { PanelFeedback } from "../../shared/ui/PanelFeedback";
import { useSessionState } from "../../shared/cache/use-session-state";
import { getLanguage } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { Field, Output } from "../../shared/ui/FormControls";
export default function NetworkPanel(){
 const call=useToolCall();const {busy,error,message,run}=usePanelTask();
 const [result,setResult]=useSessionState<{text:string;at:number;host:string;operation:string}|null>("Network Tools","result",null);const [host,setHost]=useSessionState("Network Tools","host","localhost");const [port,setPort]=useSessionState("Network Tools","port","80");
 return <div><><p className="hint">{t("ตรวจสอบ DNS, Ping หรือการเชื่อมต่อ TCP ไปยังเครื่องที่ระบุ")}</p><label className="tool-label">{t("ชื่อโฮสต์หรือ IP")}</label><Field value={host} onChange={setHost} placeholder="localhost"/><label className="tool-label mt-3">{t("พอร์ตสำหรับ TCP")}</label><Field value={port} onChange={setPort} type="number"/><div className="mt-3 flex flex-wrap gap-2">{[["dns","DNS lookup"],["ping","Ping"],["tcp",t("ทดสอบ TCP")]].map(([op,label])=><button key={op} className="secondary" disabled={busy||!host} onClick={()=>void run(async()=>setResult({text:await call<string>("network_check",{host,operation:op,port:Number(port)}),at:Date.now(),host,operation:op}))}>{busy?t("กำลังตรวจสอบ..."):label}</button>)}</div>{result&&<><p className="hint mt-3">{getLanguage()==="th"?"ผลตรวจครั้งล่าสุด":"Last check"} · {result.operation.toUpperCase()} · {result.host} · {new Date(result.at).toLocaleTimeString()}</p><Output text={result.text}/></>}</><PanelFeedback message={message} error={error}/></div>;
}
