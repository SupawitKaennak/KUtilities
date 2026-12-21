import { stoppedTool } from "../../shared/background/background-actions";
import { useEffect, useState, type ReactNode } from "react";
import { ArrowDown, ArrowUp, Keyboard, Plus, Trash2 } from "lucide-react";
import { ansiKeys, keyboardHeight, keyboardWidth, selectableKeyCodes } from "./keyboard-layout";
import { t } from "../../shared/preferences/preference-store";
import { useToolCall } from "../../shared/runtime/tool-runtime";
import { shortcutLabel } from "./clicker-settings";

type Shortcut = { key: number; modifiers: number };
type Pattern = { id: string; keys: number[]; delay: string; hold: string; shortcut: Shortcut | null };
const shortcutChoices = [...Array.from({length:11},(_,i)=>112+i), ...Array.from({length:26},(_,i)=>65+i), ...Array.from({length:10},(_,i)=>48+i)];
export type PatternInput = { keys: number[]; delayMs: number; holdMs: number };
const storageKey = "kutilities-macro-patterns";
const makePattern = (): Pattern => ({ id: `${Date.now()}-${Math.random().toString(36).slice(2)}`, keys: [], delay: "0", hold: "100", shortcut: null });
function loadPatterns(): Pattern[] {
  try {
    const data: unknown = JSON.parse(localStorage.getItem(storageKey) ?? "null");
    if (Array.isArray(data) && data.length > 0 && data.length <= 100) {
      const allowed = new Set(selectableKeyCodes);
      if (data.every(p => p && typeof p.id === "string" && Array.isArray(p.keys) && p.keys.length <= 20 && p.keys.every((k:unknown) => typeof k === "number" && allowed.has(k)) && new Set(p.keys).size === p.keys.length && typeof p.delay === "string" && typeof p.hold === "string")) return data.map(p => ({...p, shortcut: p.shortcut && shortcutChoices.includes(p.shortcut.key) && Number.isInteger(p.shortcut.modifiers) && p.shortcut.modifiers >= 0 && p.shortcut.modifiers <= 7 ? p.shortcut : null})) as Pattern[];
    }
  } catch { /* Start with an empty pattern if storage is unavailable. */ }
  return [makePattern()];
}
function keyName(code: number): string {
  const key = ansiKeys.find(item => item.code === code);
  if (!key) return String(code);
  if (key.id.endsWith("-left")) return `L ${key.label}`;
  if (key.id.endsWith("-right")) return `R ${key.label}`;
  if (key.id.startsWith("num")) return `Num ${key.label}`;
  return key.label;
}
export default function PatternEditor({ disabled: outerDisabled, reserved, revision, apply, renderSequenceControls }: { disabled: boolean; reserved: number[]; revision: number; apply: (patterns: PatternInput[]) => Promise<number>; renderSequenceControls: (ready: boolean) => ReactNode }) {
  const call = useToolCall();
  const [applying, setApplying] = useState(false);
  const [shortcutsActive, setShortcutsActive] = useState(false);
  useEffect(()=>{let alive=true;const refresh=()=>void call<{patterns:boolean}>("background_status").then(v=>{if(alive)setShortcutsActive(v.patterns)}).catch(()=>{});refresh();const onStopped=(event:Event)=>{if(stoppedTool(event,"macro"))refresh()};window.addEventListener("kutilities-background-stopped",onStopped);return()=>{alive=false;window.removeEventListener("kutilities-background-stopped",onStopped)}},[]);
  const disabled = outerDisabled || applying;
  const editingDisabled = disabled || shortcutsActive;
  const [patterns, setPatterns] = useState<Pattern[]>(loadPatterns);
  const [active, setActive] = useState(() => patterns[0].id);
  const [applied, setApplied] = useState("");
  const [appliedRevision, setAppliedRevision] = useState<number | null>(null);
  const [error, setError] = useState("");
  const current = patterns.find(p => p.id === active) ?? patterns[0];
  const selected = new Set(current.keys);
  const blocked = new Set(reserved);
  const signature = JSON.stringify(patterns);
  useEffect(() => { try { localStorage.setItem(storageKey, JSON.stringify(patterns)); } catch { /* Editing still works for this session. */ } }, [patterns]);
  const update = (patch: Partial<Pattern>) => { setPatterns(old => old.map(p => p.id === current.id ? { ...p, ...patch } : p)); setError(""); };
  const move = (index: number, direction: number) => {
    const next = index + direction;
    if (next < 0 || next >= patterns.length) return;
    setPatterns(old => { const copy = [...old]; [copy[index], copy[next]] = [copy[next], copy[index]]; return copy; });
  };
  const compile = (): PatternInput[] => {
    let duration = 0;
    const result = patterns.map((pattern, index) => {
      const delayMs = Number(pattern.delay), holdMs = Number(pattern.hold);
      if (!pattern.keys.length || pattern.keys.some(k => blocked.has(k))) throw new Error(t("แพตเทิร์น {0}: เลือกปุ่มอย่างน้อยหนึ่งปุ่มและไม่ใช้ปุ่มลัดที่เปิดอยู่", index + 1));
      if (!pattern.delay.trim() || !Number.isInteger(delayMs) || delayMs < 0 || delayMs > 60000 || !pattern.hold.trim() || !Number.isInteger(holdMs) || holdMs < 1 || holdMs > 60000) throw new Error(t("แพตเทิร์น {0}: ตรวจสอบเวลาหน่วงและเวลากดค้าง", index + 1));
      duration += delayMs + holdMs;
      return { keys: pattern.keys, delayMs, holdMs };
    });
    if (duration > 300000) throw new Error(t("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที"));
    return result;
  };
  const toggleShortcuts = async () => {
    try {
      setApplying(true); setError("");
      if (shortcutsActive) { await call("disable_pattern_shortcuts"); setShortcutsActive(false); }
      else {
        const bindings = patterns.flatMap((pattern, index) => {
          if (!pattern.shortcut) return [];
          const delayMs = Number(pattern.delay), holdMs = Number(pattern.hold);
          if (!pattern.keys.length || pattern.keys.some(key => blocked.has(key))) throw new Error(t("แพตเทิร์น {0}: เลือกปุ่มอย่างน้อยหนึ่งปุ่มและไม่ใช้ปุ่มลัดที่เปิดอยู่", index + 1));
          if (!pattern.delay.trim() || !Number.isInteger(delayMs) || delayMs < 0 || delayMs > 60000 || !pattern.hold.trim() || !Number.isInteger(holdMs) || holdMs < 1 || holdMs > 60000) throw new Error(t("แพตเทิร์น {0}: ตรวจสอบเวลาหน่วงและเวลากดค้าง", index + 1));
          return [{shortcut: pattern.shortcut, pattern:{keys:pattern.keys,delayMs,holdMs}}];
        });
        if (!bindings.length) throw new Error(t("เลือกปุ่มลัดให้ Pattern อย่างน้อยหนึ่งชุด"));
        await call("enable_pattern_shortcuts", {bindings}); setShortcutsActive(true);
      }
    } catch (e) { setError(String(e)); }
    finally { setApplying(false); }
  };
  const submit = async () => {
    try { const data = compile(); setError(""); setApplying(true); const rev = await apply(data); setApplied(signature); setAppliedRevision(rev); }
    catch (e) { setError(String(e)); }
    finally { setApplying(false); }
  };
  return <section className="pattern-editor macro-group">
    <div className="macro-section-head"><div><h3><Keyboard size={16}/>{t("สร้างแพตเทิร์นคีย์บอร์ด")}</h3><p>{t("แต่ละชุดกดหลายปุ่มพร้อมกันได้ และเล่นตามลำดับจากบนลงล่าง")}</p></div><button type="button" className="secondary" disabled={editingDisabled || patterns.length >= 100} onClick={() => { const next = makePattern(); setPatterns(old => [...old, next]); setActive(next.id); }}><Plus size={14}/>{t("เพิ่มแพตเทิร์น")}</button></div>
    <div className="pattern-list">{patterns.map((pattern, index) => <div className={`pattern-row ${pattern.id === current.id ? "pattern-row-active" : ""}`} key={pattern.id}>
      <button type="button" className="pattern-pick" aria-pressed={pattern.id === current.id} disabled={disabled} onClick={() => { setActive(pattern.id); setError(""); }}><strong>{t("ชุดที่ {0}", index + 1)}</strong><span>{pattern.keys.length ? pattern.keys.map(keyName).join(" + ") : t("ยังไม่ได้เลือกปุ่ม")}</span><small>{t("หน่วง {0} ms · ค้าง {1} ms", pattern.delay || "—", pattern.hold || "—")}{pattern.shortcut ? ` · ${shortcutLabel(pattern.shortcut.key,pattern.shortcut.modifiers)}` : ""}</small></button>
      <div className="pattern-row-actions"><button type="button" className="secondary" disabled={editingDisabled || index === 0} aria-label={t("เลื่อนชุดที่ {0} ขึ้น", index + 1)} onClick={() => move(index, -1)}><ArrowUp size={14}/></button><button type="button" className="secondary" disabled={editingDisabled || index === patterns.length - 1} aria-label={t("เลื่อนชุดที่ {0} ลง", index + 1)} onClick={() => move(index, 1)}><ArrowDown size={14}/></button><button type="button" className="secondary" disabled={editingDisabled || patterns.length === 1} aria-label={t("ลบชุดที่ {0}", index + 1)} onClick={() => { setPatterns(old => old.filter(p => p.id !== pattern.id)); if (active === pattern.id) setActive(patterns[index === 0 ? 1 : index - 1].id); }}><Trash2 size={14}/></button></div>
    </div>)}</div>
    <div className="pattern-settings"><div className="pattern-settings-title"><strong>{t("ตั้งค่าชุดที่ {0}", patterns.findIndex(p => p.id === current.id) + 1)}</strong><span>{t("เลือกแล้ว {0} / 20 ปุ่ม", current.keys.length)}</span></div><p className="hint">{t("คลิกปุ่มบนคีย์บอร์ดเพื่อเลือกหลายปุ่มสำหรับชุดนี้ · สีม่วงคือปุ่มที่เลือก")}</p>
      <div className="pattern-shortcut"><div><strong>{t("ปุ่มลัดสำหรับชุดนี้")}</strong><p>{t("ตั้งแยกแต่ละชุด แล้วกดเปิดปุ่มลัดเพื่อใช้งาน")}</p></div><div className="pattern-shortcut-controls">{([[2,"Ctrl"],[4,"Shift"],[1,"Alt"]] as const).map(([flag,name]) => <label key={flag}><input type="checkbox" disabled={editingDisabled || !current.shortcut} checked={!!current.shortcut && !!(current.shortcut.modifiers & flag)} onChange={e => current.shortcut && update({shortcut:{...current.shortcut,modifiers:e.target.checked ? current.shortcut.modifiers | flag : current.shortcut.modifiers & ~flag}})}/>{name}</label>)}<select className="tool-select" aria-label={t("เลือกปุ่มลัดสำหรับชุดนี้")} value={current.shortcut?.key ?? 0} disabled={editingDisabled} onChange={e => update({shortcut:Number(e.target.value) ? {key:Number(e.target.value),modifiers:current.shortcut?.modifiers ?? 0} : null})}><option value={0}>{t("ไม่ใช้ปุ่มลัด")}</option>{shortcutChoices.map(key => <option key={key} value={key}>{shortcutLabel(key,0)}</option>)}</select></div></div>
      <div className="tool-grid"><label>{t("หน่วงก่อนเริ่มชุด (0–60,000 ms)")}<input className="field" type="number" min="0" max="60000" value={current.delay} disabled={editingDisabled} onChange={e => update({delay:e.target.value})}/></label><label>{t("กดค้าง (1–60,000 ms)")}<input className="field" type="number" min="1" max="60000" value={current.hold} disabled={editingDisabled} onChange={e => update({hold:e.target.value})}/></label></div>
      <div className="macro-keyboard-wrap"><div className="macro-keyboard-full" role="group" aria-label={t("เลือกปุ่มสำหรับแพตเทิร์นคีย์บอร์ด")}>{ansiKeys.map(({id,label,code,x,y,width,height}) => { const isBlocked=blocked.has(code); return <button type="button" key={id} style={{left:`calc(${x/keyboardWidth*100}% + 2px)`,top:`calc(${y/keyboardHeight*100}% + 2px)`,width:`calc(${width/keyboardWidth*100}% - 4px)`,height:`calc(${height/keyboardHeight*100}% - 4px)`}} className={`macro-key ${selected.has(code)?"selected":""} ${isBlocked?"reserved":""}`} disabled={editingDisabled||(isBlocked&&!selected.has(code))||(!selected.has(code)&&current.keys.length>=20)} aria-pressed={selected.has(code)} aria-label={`${keyName(code)} · ${isBlocked?t("ใช้เป็นปุ่มลัด"):selected.has(code)?t("เลือกแล้ว"):t("ยังไม่ได้เลือกปุ่ม")}`} onClick={() => update({keys:selected.has(code)?current.keys.filter(k=>k!==code):[...current.keys,code]})}>{label}</button>; })}</div></div>
      <p className="pattern-note">{t("หน่วงก่อนเริ่มแต่ละชุด แล้วกดปุ่มทั้งหมดค้างตามเวลาที่กำหนด ก่อนปล่อยและไปชุดถัดไป · ปุ่มลัดที่เปิดใช้อยู่เลือกไม่ได้")}</p>
      <div className="pattern-shortcut-actions"><button type="button" className="secondary" disabled={disabled} onClick={() => void toggleShortcuts()}>{shortcutsActive ? t("ปิดปุ่มลัด Pattern") : t("เปิดปุ่มลัด Pattern")}</button><span className={`macro-shortcut-status ${shortcutsActive ? "enabled" : ""}`}>{shortcutsActive ? t("เปิดใช้งาน") : t("ยังไม่เปิดใช้งาน")}</span><span>{shortcutsActive ? t("ปิดปุ่มลัดก่อนแก้ไข Pattern · กดปุ่มลัดเพื่อเล่นเฉพาะชุดนั้น") : t("ปุ่มลัดทำงานได้เมื่อปิดหน้า Macro")}</span></div>
      <div className="pattern-apply"><button type="button" className="primary" disabled={disabled} onClick={() => void submit()}>{t("ใช้แพตเทิร์นเป็น Macro")}</button><span>{applied === signature && appliedRevision === revision ? t("ใช้แพตเทิร์นนี้แล้ว") : t("กดใช้แพตเทิร์นก่อนเล่น Macro")}</span></div>
      {error && <p className="feedback error" role="alert">{error}</p>}
    </div>
    {renderSequenceControls(applied === signature && appliedRevision === revision)}
  </section>;
}
