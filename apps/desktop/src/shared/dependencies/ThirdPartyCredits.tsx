import { useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { t } from "../preferences/preference-store";
export function ThirdPartyCredits(){
 const [text,setText]=useState(""),[error,setError]=useState(""),[full,setFull]=useState(false);
 const load=async(all:boolean)=>{try{if(!isTauri())throw new Error("Open KUtilities to view credits");setText(await invoke<string>("third_party_credits",{full:all}));setFull(all);setError("")}catch(e){setError(String(e))}};
 return <details className="third-party-credits" onToggle={e=>{if(e.currentTarget.open&&!text)void load(false)}}><summary>{t("เครดิตและไลเซนส์")}</summary><p className="hint">{t("เครดิต โมเดล และไลเซนส์ของซอฟต์แวร์ภายนอก")}</p><button className="secondary" onClick={()=>void load(!full)}>{full?t("แสดงเครดิตหลัก"):t("แสดง dependency ทั้งหมด")}</button>{error&&<p className="feedback error">{error}</p>}<pre>{text}</pre></details>;
}
