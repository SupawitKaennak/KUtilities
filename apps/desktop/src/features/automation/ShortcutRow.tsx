import { t } from "../../shared/preferences/preference-store";
import { type Shortcut } from "./pattern-model";
import { shortcutGroups } from "./shortcut-keys";
export function ShortcutRow({label,value,onChange,disabled}:{label:string;value:Shortcut;onChange:(s:Shortcut)=>void;disabled:boolean}){
 return <div className="macro-shortcut-line"><span>{label}</span><div className="macro-shortcut-controls">{([[2,"Ctrl"],[4,"Shift"],[1,"Alt"]] as const).map(([flag,name])=><label key={name}><input type="checkbox" disabled={disabled} checked={!!(value.modifiers&flag)} aria-label={`${label} ${name}`} onChange={e=>onChange({...value,modifiers:e.target.checked?value.modifiers|flag:value.modifiers&~flag})}/>{name}</label>)}<select className="tool-select" aria-label={t("ปุ่มลัด{0}",label)} disabled={disabled} value={value.key} onChange={e=>onChange({...value,key:Number(e.target.value)})}><option value={0}>{t("ไม่ใช้ปุ่มลัด")}</option>{shortcutGroups.map(group=><optgroup key={group.label} label={group.label}>{group.options.map(option=><option key={option.key} value={option.key}>{option.label}</option>)}</optgroup>)}</select></div></div>;
}
