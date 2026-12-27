import { toolDefinitions, type ToolId } from "../contracts/tool-definitions.ts";
export type { ToolId } from "../contracts/tool-definitions.ts";
export type BackgroundState = { activities:string[]; clicker:unknown|null; macro_keys:unknown|null; patterns:boolean; keyboard?:boolean; launcher:boolean };
export const emptyBackground:BackgroundState={activities:[],clicker:null,macro_keys:null,patterns:false,launcher:false};
export type ToolActivity={kind:"running"|"recording"|"playing"|"clicking"|"shortcut"; details:string[]};
const activityTools:Record<string,ToolId>=Object.fromEntries(toolDefinitions.flatMap(tool=>tool.activities.map(activity=>[activity,tool.parent??tool.id])));
export function toolActivity(state:BackgroundState, tool:ToolId):ToolActivity|null {
  const running=state.activities.filter(name=>activityTools[name]===tool);
  const shortcuts:string[]=[];
  if(tool==="macro"){
    if(state.clicker)shortcuts.push("Auto Clicker");
    if(state.macro_keys)shortcuts.push("Macro");
    if(state.patterns)shortcuts.push("Pattern");
    if(state.keyboard)shortcuts.push("Keyboard");
  }
  if(tool==="launcher"&&state.launcher)shortcuts.push("Launcher");
  if(running.length){
    const kind=tool!=="macro"?"running":running.includes("Mouse Recorder")?"recording":running.includes("Macro")?"playing":"clicking";
    return {kind,details:[...new Set([...running,...shortcuts])]};
  }
  if(shortcuts.length)return {kind:"shortcut",details:shortcuts};
  return null;
}
export function hasBackground(state:BackgroundState):boolean {
  return state.activities.length>0||!!state.clicker||!!state.macro_keys||state.patterns||!!state.keyboard||state.launcher;
}

export function activityLabel(kind:ToolActivity["kind"]):string {
 switch(kind){
  case "recording":return "กำลังบันทึก";
  case "playing":return "กำลังเล่น";
  case "clicking":return "กำลังคลิก";
  case "running":return "กำลังทำงาน";
  case "shortcut":return "ปุ่มลัดพร้อมใช้งาน";
 }
}
