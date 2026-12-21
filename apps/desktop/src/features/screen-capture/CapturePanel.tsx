import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { usePanelTask } from "../../shared/ui/usePanelTask";
import { PanelFeedback } from "../../shared/ui/PanelFeedback";
import { Scan } from "lucide-react";
export default function CapturePanel({onOpenOcr}:{onOpenOcr:()=>void}){
 const call=useToolCall();const {busy,error,message,setMessage,run:action}=usePanelTask();
 return <div> <><p className="hint">{t("เปิดเครื่องมือจับภาพหน้าจอของ Windows แล้วเลือกบริเวณที่ต้องการจับภาพ")}</p><button className="primary" disabled={busy} onClick={() => void action(async () => { await call("launch_tool", {tool:"screen-capture"}); setMessage(t("ส่งคำสั่งเปิดเครื่องมือจับภาพแล้ว")); })}><Scan size={15}/>{t(" เปิด Screen Snipping")}</button><button className="secondary ml-2" onClick={()=>onOpenOcr()}>{t("อ่านข้อความจากภาพที่จับ")}</button></><PanelFeedback message={message} error={error}/></div>;
}
