import test from "node:test";
import assert from "node:assert/strict";
import { CatalogLoader } from "../src/features/ai/catalog-loader.ts";
const tick=()=>new Promise(resolve=>setTimeout(resolve,10));

test("a replaced key cannot publish an older provider response",async()=>{
 const calls=[],updates=[];
 const loader=new CatalogLoader((provider,key)=>new Promise(resolve=>calls.push({provider,key,resolve})),v=>updates.push(v),0);
 loader.schedule("openai","first");await tick();loader.schedule("openai","second");await tick();
 calls[1].resolve([{id:"new",name:"New"}]);await tick();calls[0].resolve([{id:"old",name:"Old"}]);await tick();
 assert.equal(updates.at(-1).items[0].id,"new");assert.equal(updates.filter(v=>v.status==="ready").length,1);loader.dispose();
});
test("empty credentials do not request a catalog and disposed responses are ignored",async()=>{
 const calls=[],updates=[];const loader=new CatalogLoader((p,k)=>new Promise(resolve=>calls.push(resolve)),v=>updates.push(v),0);
 loader.schedule("gemini"," ");await tick();assert.equal(calls.length,0);assert.equal(updates.at(-1).status,"idle");
 loader.schedule("gemini","key");await tick();loader.dispose();calls[0]([{id:"x",name:"x"}]);await tick();assert.equal(updates.at(-1).status,"loading");
});
