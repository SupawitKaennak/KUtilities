import { useEffect, useRef } from "react";
import { ShieldAlert } from "lucide-react";
import { t } from "../preferences/preference-store";
import "./admin-permission.css";

export type PermissionNotice = "required" | "access" | "cleanup" | "uac" | "memory-uac" | "memory-uac-cancelled";
export function AdminPermissionNotice({notice,reveal=false}:{notice:PermissionNotice|null;reveal?:boolean}) {
 const ref=useRef<HTMLDivElement>(null);
 useEffect(()=>{if(notice&&reveal)ref.current?.scrollIntoView({block:"nearest",behavior:"smooth"})},[notice,reveal]);
 if(!notice)return null;
 const message=notice==="memory-uac"?t("คำสั่งล้าง RAM ต้องใช้สิทธิ์ผู้ดูแลระบบ"):notice==="memory-uac-cancelled"?t("ยังไม่ได้อนุมัติสิทธิ์สำหรับคำสั่งล้าง RAM"):notice==="required"?t("คำสั่งนี้ต้องใช้สิทธิ์ผู้ดูแลระบบ"):notice==="cleanup"?t("บางหมวดของ Windows Disk Cleanup อาจต้องใช้สิทธิ์ผู้ดูแลระบบ"):notice==="uac"?t("Windows ไม่ได้รับการอนุมัติ หรือไม่สามารถเปลี่ยนค่า Firewall ได้"):t("Windows ปฏิเสธการเข้าถึงสำหรับคำสั่งนี้");
 const advice=notice==="memory-uac"||notice==="memory-uac-cancelled"?t("กดคำสั่งล้าง ยืนยันการทำงาน แล้วอนุมัติหน้าต่าง Windows UAC เพื่อดำเนินการ"):notice==="access"?t("ตรวจสอบสิทธิ์ของไฟล์หรือโปรเซส และนโยบายของเครื่อง"):notice==="uac"?t("ลองอีกครั้งและอนุมัติหน้าต่าง Windows UAC หากยังไม่สำเร็จ ให้ตรวจสอบสิทธิ์หรือนโยบายของเครื่อง"):t("ปิด KUtilities รวมถึงใน system tray แล้วคลิกขวาที่ไฟล์โปรแกรมและเลือก Run as administrator จากนั้นลองอีกครั้ง");
 return <div className="admin-permission-notice" role="status" ref={ref}>
  <ShieldAlert size={19} aria-hidden="true"/><div><strong>{t("สิทธิ์ผู้ดูแลระบบ")}</strong><p>{message}</p><p>{advice}</p>
  {notice==="access"&&<p>{t("บางโปรเซสหรือไฟล์ได้รับการป้องกันโดย Windows หรือนโยบายองค์กร แม้เปิดแบบผู้ดูแลระบบก็อาจเข้าถึงไม่ได้")}</p>}</div>
 </div>;
}
