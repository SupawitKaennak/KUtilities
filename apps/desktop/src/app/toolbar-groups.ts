import { HardDrive, Trash2, RotateCcw, Wifi, Shield, Keyboard, MousePointer2, Mouse, type LucideIcon } from "lucide-react";
export type ToolbarGroup = "files" | "network" | "macro";
export type ToolbarSection = "disk" | "clean" | "recovery" | "diagnostics" | "firewall" | "keyboard" | "mouse" | "auto-clicker";
export type ToolbarItem = { id: ToolbarSection; label: string; icon: LucideIcon };
export const toolbarGroups: Record<ToolbarGroup, readonly ToolbarItem[]> = {
  files: [{id:"disk",label:"Disk Analyzer",icon:HardDrive},{id:"clean",label:"Disk Cleanup",icon:Trash2},{id:"recovery",label:"File Recovery",icon:RotateCcw}],
  network: [{id:"diagnostics",label:"ตรวจสอบเครือข่าย",icon:Wifi},{id:"firewall",label:"Firewall",icon:Shield}],
  macro: [{id:"keyboard",label:"Keyboard Patterns",icon:Keyboard},{id:"mouse",label:"Mouse Recorder",icon:MousePointer2},{id:"auto-clicker",label:"Auto Clicker",icon:Mouse}],
};
export function isToolbarGroup(id:string):id is ToolbarGroup { return Object.prototype.hasOwnProperty.call(toolbarGroups,id); }
export function isToolbarSelection(group:string, section:string): section is ToolbarSection {
  return isToolbarGroup(group) && toolbarGroups[group].some(item=>item.id===section);
}
