export type Selection={all:boolean;items:Map<number,number>};
export const emptySelection=():Selection=>({all:false,items:new Map()});
export const allSelection=():Selection=>({all:true,items:new Map()});
export const isSelected=(selection:Selection,id:number)=>selection.all?!selection.items.has(id):selection.items.has(id);
export function toggleSelection(selection:Selection,id:number,size:number):Selection{
 const items=new Map(selection.items);if(items.has(id))items.delete(id);else items.set(id,size);return {all:selection.all,items};
}
export function selectionTotals(selection:Selection,readyCount:number,readyBytes:number){
 const bytes=[...selection.items.values()].reduce((sum,n)=>sum+n,0);
 return selection.all?{count:Math.max(0,readyCount-selection.items.size),bytes:Math.max(0,readyBytes-bytes)}:{count:selection.items.size,bytes};
}
