import { HardDrive, Trash2, RotateCcw, Wifi, Shield, Keyboard, MousePointer2, Mouse, ImagePlus, ScanText, type LucideIcon } from "lucide-react";
export type ToolbarGroup = "files" | "network" | "macro" | "ocr";
export type ToolbarSection = "disk" | "clean" | "recovery" | "diagnostics" | "firewall" | "keyboard" | "mouse" | "auto-clicker" | "ocr-image" | "ocr-overlay";
export type ToolbarItem = { id: ToolbarSection; label: string; icon: LucideIcon };
export const toolbarGroups: Record<ToolbarGroup, readonly ToolbarItem[]> = {
  files: [{id:"disk",label:"Disk Analyzer",icon:HardDrive},{id:"clean",label:"Disk Cleanup",icon:Trash2},{id:"recovery",label:"File Recovery",icon:RotateCcw}],
  network: [{id:"diagnostics",label:"ตรวจสอบเครือข่าย",icon:Wifi},{id:"firewall",label:"Firewall",icon:Shield}],
  macro: [{id:"keyboard",label:"Keyboard Patterns",icon:Keyboard},{id:"mouse",label:"Mouse Recorder",icon:MousePointer2},{id:"auto-clicker",label:"Auto Clicker",icon:Mouse}],
  ocr: [{id:"ocr-image",label:"แปลภาพ",icon:ImagePlus},{id:"ocr-overlay",label:"แปลทับหน้าจอ",icon:ScanText}],
};
export function isToolbarGroup(id:string):id is ToolbarGroup { return Object.prototype.hasOwnProperty.call(toolbarGroups,id); }
export function isToolbarSelection(group:string, section:string): section is ToolbarSection {
  return isToolbarGroup(group) && toolbarGroups[group].some(item=>item.id===section);
}
