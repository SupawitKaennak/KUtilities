import test from "node:test";
import assert from "node:assert/strict";
import { SessionCache } from "../src/shared/cache/session-cache.ts";

test("cache expires entries, returns copies and keeps owners independent",()=>{
 let now=100;const cache=new SessionCache(1000,()=>now);
 cache.set("one","draft",{text:"first"},50);cache.set("two","draft",{text:"second"},100);
 const draft=cache.get("one","draft");draft.text="changed";
 assert.equal(cache.get("one","draft").text,"first");
 now=150;assert.equal(cache.get("one","draft"),undefined);
 assert.equal(cache.get("two","draft").text,"second");
 cache.clear("one");assert.equal(cache.get("two","draft").text,"second");
});

test("cache evicts least recently used entries and rejects oversized values",()=>{
 const cache=new SessionCache(12,()=>0);
 cache.set("a","one","aa");cache.set("a","two","bb");cache.get("a","one");cache.set("b","three","cc");
 cache.set("b","four","dd");assert.equal(cache.get("a","two"),undefined);assert.equal(cache.get("a","one"),"aa");
 assert.equal(cache.set("b","large","this value is much too large"),false);
 assert.equal(cache.summary().reduce((n,row)=>n+row.bytes,0)<=12,true);
 cache.clear();assert.deepEqual(cache.summary(),[]);
});

test("distinct owner and key combinations cannot overwrite one another",()=>{
 const cache=new SessionCache(1000,()=>0);
 cache.set("one:two","three","first");cache.set("one","two:three","second");
 assert.equal(cache.get("one:two","three"),"first");assert.equal(cache.get("one","two:three"),"second");
 cache.set("","key","empty owner");cache.clear("");
 assert.equal(cache.get("","key"),undefined);assert.equal(cache.get("one:two","three"),"first");
});

test("rejected writes keep the previous value and expired entries do not evict live data",()=>{
 let now=0;const cache=new SessionCache(12,()=>now);
 cache.set("a","live","aa",100);cache.set("b","old","bb",5);cache.get("b","old");
 assert.equal(cache.set("a","live","a value too large"),false);
 assert.equal(cache.get("a","live"),"aa");
 cache.get("b","old"); // The expired item is newer than the live one.
 now=10;cache.set("c","new","12345",100);
 assert.equal(cache.get("a","live"),"aa");assert.equal(cache.get("b","old"),undefined);
});
