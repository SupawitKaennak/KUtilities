import { Plus, X } from "lucide-react";
import { t } from "../../shared/preferences/preference-store";
import type { Shortcut } from "./pattern-model";
import { chordKeys, hidLabel, keyLabel, makeChord, shortcutChoices, shortcutGroups } from "./shortcut-keys";
import { ShortcutCaptureButton } from "./ShortcutCaptureButton";
export function ShortcutEditor({label,value,onChange,disabled,allowMouse=true}:{label:string;value:Shortcut|null;onChange:(s:Shortcut|null)=>void;disabled:boolean;allowMouse?:boolean}) {
 const selected=chordKeys(value), rows=selected.length?selected:[0];
 const groups=shortcutGroups.filter(group=>allowMouse||!group.label.startsWith("Mouse"));
 const count=groups.reduce((n,group)=>n+group.options.length,0);
 const update=(next:number[])=>onChange(next.length||value?.hid?makeChord(next.length===1&&next[0]===0&&value?.hid?[]:next,value?.hid):null);
 return <div className="shortcut-chord">{value?.hid&&<span className="shortcut-hid">{hidLabel(value.hid)}<button type="button" className="secondary shortcut-chord-remove" disabled={disabled} aria-label={t("ลบปุ่มลัด")} onClick={()=>onChange(selected.length?makeChord(selected):null)}><X size={13}/></button></span>}{rows.map((key,index)=><div className="shortcut-chord-item" key={index}>{index>0&&<span aria-hidden="true">+</span>}<select className="tool-select" aria-label={`${label} ${index+1}`} disabled={disabled} value={key} onChange={event=>{const next=[...rows];next[index]=Number(event.target.value);update(next.filter((v,i)=>v!==0||i===index));}}><option value={0}>{t("ไม่ใช้ปุ่มลัด")}</option>{key>0&&!shortcutChoices.includes(key)&&<option value={key}>{keyLabel(key)}</option>}{groups.map(group=><optgroup key={group.label} label={group.label}>{group.options.map(option=><option key={option.key} value={option.key} disabled={option.key!==key&&(selected.includes(option.key)||(option.key===256&&selected.includes(257))||(option.key===257&&selected.includes(256)))}>{option.label}</option>)}</optgroup>)}</select>{rows.length>1&&<button className="secondary shortcut-chord-remove" type="button" disabled={disabled} aria-label={`${t("ลบปุ่มลัด")} ${index+1}`} onClick={()=>update(rows.filter((_,i)=>i!==index))}><X size={13}/></button>}</div>)}<button className="secondary shortcut-chord-add" type="button" disabled={disabled||rows.includes(0)||rows.length>=count} aria-label={t("เพิ่มปุ่มลัด")} title={t("เพิ่มปุ่มลัด")} onClick={()=>update([...rows,0])}><Plus size={14}/></button><ShortcutCaptureButton disabled={disabled} onCapture={(keys,hid)=>onChange(makeChord(hid?[]:keys,hid??null))}/></div>;
}
export function ShortcutRow({label,value,onChange,disabled,allowMouse=true}:{label:string;value:Shortcut;onChange:(s:Shortcut)=>void;disabled:boolean;allowMouse?:boolean}) {
 return <div className="macro-shortcut-line"><span>{label}</span><ShortcutEditor label={label} value={value} disabled={disabled} allowMouse={allowMouse} onChange={s=>onChange(s??{key:0,modifiers:0})}/></div>;
}
