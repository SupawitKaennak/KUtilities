import { useEffect, useState } from "react";
import { sessionCache } from "./session-cache";

/** Restore a disposable draft while the app is open; never start background work. */
export function useSessionState<T>(owner:string,key:string,initial:T,ttlMs?:number){
 const [value,setValue]=useState<T>(()=>sessionCache.get<T>(owner,key)??initial);
 useEffect(()=>{sessionCache.set(owner,key,value,ttlMs)},[owner,key,value,ttlMs]);
 return [value,setValue] as const;
}
