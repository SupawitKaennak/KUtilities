import test from "node:test";
import assert from "node:assert/strict";
import {ThumbnailQueue} from "../src/features/clipboard/clipboard-thumbnails.ts";

test("limits concurrent image work and skips cancelled queued images",async()=>{
 const queue=new ThumbnailQueue(2);let running=0,max=0;const started=[],resolvers=[];
 const task=id=>()=>new Promise(resolve=>{started.push(id);running++;max=Math.max(max,running);resolvers.push(()=>{running--;resolve()})});
 queue.schedule(task(1));queue.schedule(task(2));const cancel=queue.schedule(task(3));queue.schedule(task(4));cancel();
 await new Promise(resolve=>setTimeout(resolve,0));assert.deepEqual(started,[1,2]);
 resolvers.shift()();await new Promise(resolve=>setTimeout(resolve,0));assert.deepEqual(started,[1,2,4]);assert.equal(max,2);
 for(const resolve of resolvers)resolve();await new Promise(resolve=>setTimeout(resolve,0));assert.equal(running,0);
});
