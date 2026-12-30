// Windows virtual keys. Mouse shortcuts use a low-level hook; F12 is reserved by Windows.
type KeyOption = { key:number; label:string; requiresModifier:boolean };
const keys=(start:number,end:number,label:(key:number)=>string,requiresModifier=false):KeyOption[]=>Array.from({length:end-start+1},(_,i)=>({key:start+i,label:label(start+i),requiresModifier}));
const named=(entries:[number,string][],requiresModifier=false):KeyOption[]=>entries.map(([key,label])=>({key,label,requiresModifier}));
export const shortcutGroups = [
 {label:"Mouse buttons",options:named([[1,"Mouse Left"],[2,"Mouse Right"],[4,"Mouse Middle"],[5,"Mouse X1 (Back)"],[6,"Mouse X2 (Forward)"]])},
 {label:"Function keys",options:[...keys(112,122,k=>`F${k-111}`),...keys(124,135,k=>`F${k-111}`)]},
 {label:"Numpad",options:[...keys(96,105,k=>`Numpad ${k-96}`),...named([[106,"Numpad *"],[107,"Numpad +"],[109,"Numpad −"],[110,"Numpad ."],[111,"Numpad /"]])]},
 {label:"Navigation",options:named([[33,"Page Up"],[34,"Page Down"],[35,"End"],[36,"Home"],[37,"Arrow Left"],[38,"Arrow Up"],[39,"Arrow Right"],[40,"Arrow Down"],[45,"Insert"],[46,"Delete"]])},
 {label:"Letters · modifier required",options:keys(65,90,k=>String.fromCharCode(k),true)},
 {label:"Number row · modifier required",options:keys(48,57,k=>`${String.fromCharCode(k)} (number row)`,true)},
 {label:"Other · modifier required",options:named([[8,"Backspace"],[9,"Tab"],[13,"Enter"],[27,"Escape"],[32,"Space"],[186,"; (ANSI)"],[187,"= (ANSI)"],[188,", (ANSI)"],[189,"- (ANSI)"],[190,". (ANSI)"],[191,"/ (ANSI)"],[192,"` (ANSI)"],[219,"[ (ANSI)"],[220,"\\ (ANSI)"],[221,"] (ANSI)"],[222,"' (ANSI)"]],true)},
] as const;
const byKey=new Map(shortcutGroups.flatMap(group=>group.options.map(option=>[option.key,option] as const)));
export const shortcutChoices=[...byKey.keys()];
export function isSupportedShortcut(key:number,modifiers:number):boolean {const option=byKey.get(key);return !!option&&Number.isInteger(modifiers)&&modifiers>=0&&modifiers<=7&&(!option.requiresModifier||modifiers!==0)}
export function shortcutLabel(key:number,modifiers:number):string {const label=byKey.get(key)?.label??`Key ${key}`;return [modifiers&2?"Ctrl":null,modifiers&4?"Shift":null,modifiers&1?"Alt":null,label].filter(Boolean).join(" + ")}

export function isMouseShortcut(key:number):boolean { return [1,2,4,5,6].includes(key); }
