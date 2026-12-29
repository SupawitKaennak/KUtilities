export type DiskEntry = {id:number;name:string;directory:boolean;size:number;files:number;directories:number};
export type DiskTile = DiskEntry & {children:DiskEntry[]};
export type DiskPage = {current:DiskEntry;path:string;ancestors:DiskEntry[];children:DiskEntry[];total:number;offset:number;tiles:DiskTile[]};

/** Append table results without replacing the treemap returned by the first page. */
export function mergeDiskPage(previous:DiskPage|null,next:DiskPage,append:boolean):DiskPage {
 if(!append||previous?.current.id!==next.current.id)return next;
 return {...next,tiles:previous.tiles,children:[...previous.children,...next.children]};
}
