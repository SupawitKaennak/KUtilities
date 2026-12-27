import { Bot, Clipboard, FileCog, Folder, Grid2X2, HardDrive, Keyboard, ListTree, Languages, MemoryStick, Monitor, RotateCcw, Scan, Search, Trash2, Wifi, type LucideIcon } from "lucide-react";
import { toolDefinitions, type ToolDefinition, type ToolIcon } from "../shared/contracts/tool-definitions";
const icons:Record<ToolIcon,LucideIcon>={search:Search,clipboard:Clipboard,capture:Scan,disk:HardDrive,clean:Trash2,recovery:RotateCcw,folder:Folder,monitor:Monitor,ram:MemoryStick,process:ListTree,windows:Grid2X2,ocr:Languages,converter:FileCog,macro:Keyboard,network:Wifi,ai:Bot};
export type Tool = Omit<ToolDefinition,"icon"> & {icon:LucideIcon;ready:boolean};
export const tools:readonly Tool[]=toolDefinitions.filter(definition=>!definition.hidden).map(definition=>({...definition,icon:icons[definition.icon],ready:true}));
