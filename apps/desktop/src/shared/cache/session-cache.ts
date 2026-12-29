/** Bounded, session-only data. Never use this store for user files or active jobs. */
type Entry = { owner:string; json:string; bytes:number; expires:number };
export type CacheSummary = { owner:string; entries:number; bytes:number };
const encoder=new TextEncoder();
const cacheKey=(owner:string,key:string)=>JSON.stringify([owner,key]);
export class SessionCache {
 private entries = new Map<string,Entry>();
 private used = 0;
 private readonly limit:number;
 private readonly now:()=>number;
 constructor(limit = 4 * 1024 * 1024, now = () => Date.now()) {this.limit=limit;this.now=now}
 private remove(key:string) { const old=this.entries.get(key); if(old){this.used-=old.bytes;this.entries.delete(key)} }
 get<T>(owner:string,key:string):T|undefined {
  const id=cacheKey(owner,key), item=this.entries.get(id);
  if(!item)return undefined;
  if(item.expires<=this.now()){this.remove(id);return undefined}
  this.entries.delete(id);this.entries.set(id,item);
  try{return JSON.parse(item.json) as T}catch{this.remove(id);return undefined}
 }
 set<T>(owner:string,key:string,value:T,ttlMs=30*60*1000):boolean {
  const id=cacheKey(owner,key);
  let json:string;try{json=JSON.stringify(value)}catch{return false}
  if(typeof json!=="string")return false;
  const bytes=encoder.encode(json).byteLength;
  if(bytes>this.limit||ttlMs<=0)return false;
  this.remove(id);
  if(this.used+bytes>this.limit){const now=this.now();for(const [key,item] of this.entries)if(item.expires<=now)this.remove(key)}
  while(this.used+bytes>this.limit){const oldest=this.entries.keys().next().value;if(oldest===undefined)break;this.remove(oldest)}
  this.entries.set(id,{owner,json,bytes,expires:this.now()+ttlMs});this.used+=bytes;return true;
 }
 clear(owner?:string){for(const [key,item] of this.entries)if(owner===undefined||item.owner===owner)this.remove(key)}
 summary():CacheSummary[]{
  const totals=new Map<string,CacheSummary>();
  for(const [key,item] of this.entries){if(item.expires<=this.now()){this.remove(key);continue}const total=totals.get(item.owner)??{owner:item.owner,entries:0,bytes:0};total.entries++;total.bytes+=item.bytes;totals.set(item.owner,total)}
  return [...totals.values()].sort((a,b)=>a.owner.localeCompare(b.owner));
 }
}
export const sessionCache=new SessionCache();
