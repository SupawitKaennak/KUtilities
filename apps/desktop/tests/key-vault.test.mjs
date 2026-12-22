import test from "node:test";
import assert from "node:assert/strict";
import {KeyVault} from "../src/features/ai/key-vault.ts";
test("a late credential read cannot replace a newly entered key",async()=>{
 let resolveLoad;const writes=[];const vault=new KeyVault((cmd,args)=>cmd==="ai_key_load"?new Promise(r=>resolveLoad=r):(writes.push(args),Promise.resolve()));
 const loading=vault.load("openai");await vault.save("openai","new-key");resolveLoad("old-key");assert.equal(await loading,undefined);assert.equal(writes.at(-1).key,"new-key");
});
test("rapid saves and deletion finish in order",async()=>{
 const writes=[];let release;const vault=new KeyVault((_,args)=>{writes.push(args.key);return args.key==="first"?new Promise(r=>release=r):Promise.resolve()});
 const first=vault.save("gemini","first");await new Promise(resolve=>setImmediate(resolve));const next=vault.save("gemini","second");const deleted=vault.save("gemini","");release();await Promise.all([first,next,deleted,vault.flush()]);assert.deepEqual(writes,["first",""]);
});
