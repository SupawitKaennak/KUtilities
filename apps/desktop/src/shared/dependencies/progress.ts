/** Progress reported by a single dependency task. Unknown totals stay indeterminate. */
export type RowProgress={running:boolean;blocked:boolean;stage?:string;downloaded?:number;total?:number};
export type SdxlSnapshot={running:boolean;operation:string;stage:string;downloaded:number;total:number;item_downloaded:number;item_total:number};
export function sdxlRows(status:SdxlSnapshot|null,pending:"setup"|"download"|null):Record<"pytorch"|"sdxl",RowProgress>{
 const operation=pending??(status?.running?status.operation:null);
 const blocked=operation!==null;
 return {
  pytorch:{running:operation==="setup",blocked:blocked&&operation!=="setup",stage:operation==="setup"?status?.stage:undefined,downloaded:status?.item_downloaded??0,total:status?.item_total??0},
  sdxl:{running:operation==="download",blocked:blocked&&operation!=="download",stage:operation==="download"?status?.stage:undefined,downloaded:status?.downloaded??0,total:status?.total??0},
 };
}
export function transferLabel(downloaded:number,total:number):string{
 const current=Math.max(0,Number.isFinite(downloaded)?downloaded:0),max=Math.max(0,Number.isFinite(total)?total:0);
 const unit=Math.max(current,max)>=1_000_000_000?1_000_000_000:1_000_000;
 const label=unit===1_000_000_000?"GB":"MB";
 return max>0?`${(Math.min(current,max)/unit).toFixed(2)} / ${(max/unit).toFixed(2)} ${label}`:`${(current/unit).toFixed(2)} ${label}`;
}
