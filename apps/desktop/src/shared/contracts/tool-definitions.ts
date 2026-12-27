/** Stable IDs form the contract between the desktop shell and native commands. */
export type ToolId = "launcher" | "clipboard" | "capture" | "files" | "monitor" | "ram" | "process" | "clicker" | "windows" | "ocr" | "media" | "macro" | "network" | "ai" | "disk" | "clean" | "recovery";
export type ToolIcon = "search"|"clipboard"|"capture"|"disk"|"clean"|"recovery"|"folder"|"monitor"|"ram"|"process"|"windows"|"ocr"|"converter"|"macro"|"network"|"ai";
export type ToolDefinition = {id:ToolId;name:string;description:string;icon:ToolIcon;popup:"standard"|"wide"|"macro";activities:readonly string[];stopTargets:readonly string[];hidden?:boolean;parent?:ToolId};
/** Declarative metadata shared by navigation, background status and stop actions. */
export const toolDefinitions:readonly ToolDefinition[]=[
 {id:"launcher",name:"Quick Launcher",description:"เปิดแอปที่ใช้บ่อย",icon:"search",popup:"standard",activities:[],stopTargets:["launcher"]},
 {id:"clipboard",name:"Clipboard",description:"อ่านข้อความและคัดลอก",icon:"clipboard",popup:"standard",activities:["Clipboard"],stopTargets:["clipboard"]},
 {id:"capture",name:"Screen Capture",description:"เปิดเครื่องมือจับภาพของ Windows",icon:"capture",popup:"standard",activities:[],stopTargets:[]},
 {id:"disk",hidden:true,parent:"files",name:"Disk Analyzer",description:"ตรวจพื้นที่และค้นหาไฟล์ขนาดใหญ่",icon:"disk",popup:"wide",activities:["Disk Analyzer"],stopTargets:["disk"]},
 {id:"clean",hidden:true,parent:"files",name:"Disk Cleanup",description:"ตรวจและลบไฟล์ชั่วคราว",icon:"clean",popup:"wide",activities:["Disk Cleanup"],stopTargets:["clean"]},
 {id:"recovery",hidden:true,parent:"files",name:"File Recovery",description:"กู้ไฟล์จาก Recycle Bin",icon:"recovery",popup:"wide",activities:["File Recovery"],stopTargets:["recovery"]},
 {id:"files",name:"Disk Management & File Tools",description:"วิเคราะห์ ล้าง และกู้คืนไฟล์",icon:"disk",popup:"wide",activities:[],stopTargets:["disk","clean","recovery"]},
 {id:"monitor",name:"System Monitor",description:"ดูการใช้งาน CPU และหน่วยความจำ",icon:"monitor",popup:"wide",activities:["NVIDIA setup"],stopTargets:["gpu-driver"]},
 {id:"ram",name:"RAM Cleanup",description:"ตรวจสอบและจัดการหน่วยความจำ",icon:"ram",popup:"wide",activities:[],stopTargets:[]},
 {id:"process",name:"Process Manager",description:"ดูและจัดการโปรเซส",icon:"process",popup:"wide",activities:["Performance Mode"],stopTargets:["monitor"]},
 {id:"windows",name:"Window Manager",description:"จัดการหน้าต่าง",icon:"windows",popup:"wide",activities:[],stopTargets:[]},
 {id:"ocr",name:"OCR & Translate",description:"อ่านข้อความจากภาพ",icon:"ocr",popup:"wide",activities:["OCR & Translate"],stopTargets:["ocr"]},
 {id:"media",name:"Universal File Converter",description:"แปลงภาพ วิดีโอ เสียง และเอกสาร",icon:"converter",popup:"wide",activities:["File Converter"],stopTargets:["media"]},
 {id:"macro",name:"Macro Recorder",description:"บันทึกและเล่นชุดคำสั่ง",icon:"macro",popup:"macro",activities:["Auto Clicker","Mouse Recorder","Macro"],stopTargets:["clicker","macro"]},
 {id:"network",name:"Network Tools",description:"เครื่องมือเครือข่าย",icon:"network",popup:"standard",activities:[],stopTargets:[]},
 {id:"ai",name:"AI Assistant",description:"ผู้ช่วยอัจฉริยะ",icon:"ai",popup:"standard",activities:["AI Assistant"],stopTargets:["ai"]},
];
export function findTool(id:ToolId):ToolDefinition|undefined{return toolDefinitions.find(tool=>tool.id===id)}

export const allStopTargets:readonly string[]=[...new Set(toolDefinitions.flatMap(tool=>tool.stopTargets))];
