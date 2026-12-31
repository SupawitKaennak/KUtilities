import { selectableKeyCodes } from "./keyboard-layout.ts";
import { isValidChord, type HidButton } from "./shortcut-keys.ts";
export type Shortcut={key:number;modifiers:number;keys?:number[];hid?:HidButton|null};
export type StepTiming={delay:string;hold:string};
export type Pattern={id:string;name?:string;icon?:string|null;keys:number[];delay:string;hold:string;shortcut:Shortcut|null;holdFirst?:boolean;steps?:StepTiming[]};
export type PatternInput={keys:number[];delayMs:number;holdMs:number;holdFirst:boolean;steps:{delayMs:number;holdMs:number}[]};
export type SavedPattern=PatternInput&{shortcut:Shortcut|null;name?:string;icon?:string|null};
export const newPattern=():Pattern=>({id:`${Date.now()}-${Math.random().toString(36).slice(2)}`,name:"",icon:null,keys:[],delay:"0",hold:"100",shortcut:null,holdFirst:false,steps:[]});
export function isPatternIcon(value:unknown):value is string{return typeof value==="string"&&value.length<=32768&&/^data:image\/png;base64,[A-Za-z0-9+/]+={0,2}$/.test(value)}
export function patternMetadata(value:{name?:unknown;icon?:unknown}):{name:string;icon:string|null}{return {name:typeof value.name==="string"?Array.from(value.name).slice(0,80).join(""):"",icon:isPatternIcon(value.icon)?value.icon:null}}
export const isShortcut=(v:unknown):v is Shortcut=>{const s=v as Shortcut;return !!s&&Number.isInteger(s.key)&&isValidChord(s)};
export function compilePatterns(patterns:Pattern[],reserved:number[]=[]):PatternInput[]{
 if(!patterns.length||patterns.length>100)throw new Error("ต้องมีแพตเทิร์น 1–100 ชุด");
 const allowed=new Set(selectableKeyCodes);let total=0;
 return patterns.map((pattern,index)=>{
  const delayMs=Number(pattern.delay),holdMs=Number(pattern.hold);
  if(!pattern.keys.length||pattern.keys.length>20||pattern.keys.some(k=>!allowed.has(k)||reserved.includes(k)))throw new Error(`แพตเทิร์น ${index+1}: เลือกปุ่มที่รองรับและไม่ใช้ปุ่มลัด`);
  if(!pattern.delay.trim()||!Number.isInteger(delayMs)||delayMs<0||delayMs>60000||!pattern.hold.trim()||!Number.isInteger(holdMs)||holdMs<1||holdMs>60000)throw new Error(`แพตเทิร์น ${index+1}: ตรวจสอบเวลาหน่วงและเวลากดค้าง`);
  const holdFirst=pattern.holdFirst===true;
  let steps:{delayMs:number;holdMs:number}[]=[];
  if(holdFirst){
   if(pattern.keys.slice(1).includes(pattern.keys[0]))throw new Error(`แพตเทิร์น ${index+1}: ปุ่มแรกที่กดค้างต้องไม่ซ้ำ`);
   steps=pattern.keys.map((_,i)=>{const step=pattern.steps?.[i]??{delay:"0",hold:pattern.hold};const delayMs=Number(step.delay),holdMs=Number(step.hold);if(!step.delay.trim()||!step.hold.trim()||!Number.isInteger(delayMs)||delayMs<0||delayMs>60000||!Number.isInteger(holdMs)||holdMs<1||holdMs>60000)throw new Error(`แพตเทิร์น ${index+1}: ตรวจสอบเวลาของแต่ละปุ่ม`);return {delayMs,holdMs}});
   const first=steps[0],tail=steps.slice(1).reduce((sum,step)=>sum+step.delayMs+step.holdMs,0);
   total+=delayMs+first.delayMs+Math.max(first.holdMs,tail);if(total>300000)throw new Error("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที");
   return {keys:pattern.keys,delayMs,holdMs,holdFirst,steps};
  }
  let chords=1;let current=new Set<number>(),modifiers:number[]=[];
  for(const key of pattern.keys){if(current.has(key)){chords++;current=new Set(modifiers)}if((key===91||key===92||(key>=160&&key<=165))&&!modifiers.includes(key))modifiers.push(key);current.add(key)}
  total+=delayMs+holdMs*chords;if(total>300000)throw new Error("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที");
  return {keys:pattern.keys,delayMs,holdMs,holdFirst,steps};
 });
}
export function loadPatterns():Pattern[]{
 try{const data:unknown=JSON.parse(localStorage.getItem("kutilities-macro-patterns")??"null");const allowed=new Set(selectableKeyCodes);if(Array.isArray(data)&&data.length>0&&data.length<=100&&data.every(p=>p&&typeof p.id==="string"&&Array.isArray(p.keys)&&p.keys.length<=20&&p.keys.every((k:unknown)=>typeof k==="number"&&allowed.has(k))&&typeof p.delay==="string"&&typeof p.hold==="string"))return data.map(p=>({...p,...patternMetadata(p),shortcut:isShortcut(p.shortcut)?p.shortcut:null,holdFirst:p.holdFirst===true,steps:Array.isArray(p.steps)&&p.steps.length===p.keys.length&&p.steps.every((step:unknown)=>typeof step==="object"&&step!==null&&typeof (step as StepTiming).delay==="string"&&typeof (step as StepTiming).hold==="string")?p.steps:[]})) as Pattern[]}catch{}return [newPattern()];
}
