// Windows virtual keys. Mouse shortcuts use a low-level hook; F12 is reserved by Windows.
type KeyOption = { key:number; label:string; requiresModifier:boolean };
const keys=(start:number,end:number,label:(key:number)=>string,requiresModifier=false):KeyOption[]=>Array.from({length:end-start+1},(_,i)=>({key:start+i,label:label(start+i),requiresModifier}));
const named=(entries:[number,string][],requiresModifier=false):KeyOption[]=>entries.map(([key,label])=>({key,label,requiresModifier}));
export const shortcutGroups = [
 {label:"Mouse buttons",options:named([[1,"Mouse Left"],[2,"Mouse Right"],[4,"Mouse Middle"],[5,"Mouse X1 (Back)"],[6,"Mouse X2 (Forward)"]])},
 {label:"Mouse wheel",options:named([[256,"Scroll up"],[257,"Scroll down"]])},
 {label:"Modifiers",options:named([[17,"Ctrl"],[16,"Shift"],[18,"Alt"],[162,"Left Ctrl"],[163,"Right Ctrl"],[160,"Left Shift"],[161,"Right Shift"],[164,"Left Alt"],[165,"Right Alt"],[91,"Left Windows"],[92,"Right Windows"]])},
 {label:"Media and browser",options:named([[166,"Browser Back"],[167,"Browser Forward"],[168,"Browser Refresh"],[169,"Browser Stop"],[170,"Browser Search"],[171,"Browser Favorites"],[172,"Browser Home"],[173,"Mute"],[174,"Volume Down"],[175,"Volume Up"],[176,"Next Track"],[177,"Previous Track"],[178,"Stop Media"],[179,"Play / Pause"]])},
 {label:"Function keys",options:[...keys(112,122,k=>`F${k-111}`),...keys(124,135,k=>`F${k-111}`)]},
 {label:"Numpad",options:[...keys(96,105,k=>`Numpad ${k-96}`),...named([[106,"Numpad *"],[107,"Numpad +"],[109,"Numpad −"],[110,"Numpad ."],[111,"Numpad /"]])]},
 {label:"Navigation",options:named([[33,"Page Up"],[34,"Page Down"],[35,"End"],[36,"Home"],[37,"Arrow Left"],[38,"Arrow Up"],[39,"Arrow Right"],[40,"Arrow Down"],[45,"Insert"],[46,"Delete"]])},
 {label:"Letters",options:keys(65,90,k=>String.fromCharCode(k),true)},
 {label:"Number row",options:keys(48,57,k=>`${String.fromCharCode(k)} (number row)`,true)},
 {label:"Other",options:named([[8,"Backspace"],[9,"Tab"],[13,"Enter"],[27,"Escape"],[32,"Space"],[186,"; (ANSI)"],[187,"= (ANSI)"],[188,", (ANSI)"],[189,"- (ANSI)"],[190,". (ANSI)"],[191,"/ (ANSI)"],[192,"` (ANSI)"],[219,"[ (ANSI)"],[220,"\\ (ANSI)"],[221,"] (ANSI)"],[222,"' (ANSI)"]],true)},
] as const;
const byKey=new Map(shortcutGroups.flatMap(group=>group.options.map(option=>[option.key,option] as const)));
export const shortcutChoices=[...byKey.keys()];
export function isSupportedShortcut(key:number,modifiers:number):boolean {const option=byKey.get(key);return !!option&&Number.isInteger(modifiers)&&modifiers>=0&&modifiers<=7&&(!option.requiresModifier||modifiers!==0)}
export function shortcutLabel(key:number,modifiers:number):string {const label=byKey.get(key)?.label??`Key ${key}`;return [modifiers&2?"Ctrl":null,modifiers&4?"Shift":null,modifiers&1?"Alt":null,label].filter(Boolean).join(" + ")}

export function isMouseShortcut(key:number):boolean { return [1,2,4,5,6].includes(key); }

export type HidButton={vendorId:number;productId:number;collectionPage:number;collectionUsage:number;usagePage:number;usage:number;deviceId?:number|null;virtualKey?:number|null};
export type Chord = {key:number;modifiers:number;keys?:number[];hid?:HidButton|null};
export function hidLabel(h:HidButton):string {const hex=(n:number)=>n.toString(16).toUpperCase().padStart(4,"0");if(h.collectionPage===1&&h.collectionUsage===6&&h.deviceId!=null){const id=h.deviceId.toString(16).toUpperCase().padStart(8,"0");return `Keyboard ${id} · ${h.virtualKey?keyLabel(h.virtualKey):"Key"} · Scan ${hex(h.usage)}`;}return `HID ${hex(h.vendorId)}:${hex(h.productId)} · ${hex(h.usagePage)}:${hex(h.usage)}`;}
export function validHid(h:unknown):h is HidButton {if(!h||typeof h!=="object")return false;const v=h as HidButton;return [v.vendorId,v.productId,v.collectionPage,v.collectionUsage,v.usagePage,v.usage].every(n=>Number.isInteger(n)&&n>=0&&n<=65535)&&v.usage>0&&(v.deviceId==null||(Number.isInteger(v.deviceId)&&v.deviceId>=0&&v.deviceId<=4294967295))&&(v.virtualKey==null||(Number.isInteger(v.virtualKey)&&v.virtualKey>=0&&v.virtualKey<=255));}
export function chordKeys(shortcut:Chord|null):number[] {
 if (!shortcut) return [];
 if (Array.isArray(shortcut.keys)) return shortcut.keys;
 return [shortcut.modifiers&2?17:0,shortcut.modifiers&4?16:0,shortcut.modifiers&1?18:0,shortcut.key].filter(Boolean);
}
export function makeChord(keys:number[],hid?:HidButton|null):Chord {
 const modifiers=(keys.includes(17)?2:0)|(keys.includes(16)?4:0)|(keys.includes(18)?1:0);
 return {key:[...keys].reverse().find(k=>k!==0&&![16,17,18].includes(k))??keys.find(Boolean)??0,modifiers,keys,hid:hid??null};
}
export function isValidChord(value:Chord):boolean {
 if(value.hid&&!validHid(value.hid))return false;
 if (!Array.isArray(value.keys)) return value.hid?true:isSupportedShortcut(value.key,value.modifiers);
 return (value.keys.length>0||!!value.hid)&&value.keys.every(k=>Number.isInteger(k)&&k>0&&k<=257&&k!==7)&&new Set(value.keys).size===value.keys.length&&!(value.keys.includes(256)&&value.keys.includes(257));
}
export function chordIdentity(value:Chord):string {return [...chordKeys(value)].sort((a,b)=>a-b).join(":")+"|"+(value.hid?JSON.stringify([value.hid.vendorId,value.hid.productId,value.hid.collectionPage,value.hid.collectionUsage,value.hid.usagePage,value.hid.usage,value.hid.deviceId??null]):"")}
export function keyLabel(key:number):string {return byKey.get(key)?.label??`Key 0x${key.toString(16).toUpperCase().padStart(2,"0")}`;}
export function chordLabel(value:Chord):string {return [...chordKeys(value).map(keyLabel),...(value.hid?[hidLabel(value.hid)]:[])].join(" + ")}
