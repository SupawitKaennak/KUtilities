import { test } from "node:test";
import assert from "node:assert/strict";
import { scheduleStartupReveal } from "../src/app/startup-ready.ts";

function fakeClock(){
 let next=0;
 const frames=new Map(),timers=new Map();
 const run=queue=>{const jobs=[...queue.values()];queue.clear();for(const job of jobs)job()};
 return {
  clock:{
   frame:fn=>{const id=++next;frames.set(id,fn);return id},
   cancelFrame:id=>frames.delete(id),
   timer:fn=>{const id=++next;timers.set(id,fn);return id},
   cancelTimer:id=>timers.delete(id),
  },
  frame:()=>run(frames), timeout:()=>run(timers),
 };
}

test("reveals once after the committed interface has had two frames",()=>{
 const fake=fakeClock();let count=0;
 scheduleStartupReveal(fake.clock,()=>count++);
 fake.frame();assert.equal(count,0);
 fake.frame();fake.timeout();assert.equal(count,1);
});

test("reveals even when hidden windows do not receive animation frames",()=>{
 const fake=fakeClock();let count=0;
 scheduleStartupReveal(fake.clock,()=>count++);
 fake.timeout();fake.frame();assert.equal(count,1);
});

test("cleanup cancels the reveal, including a pending second frame",()=>{
 const fake=fakeClock();let count=0;
 const cancel=scheduleStartupReveal(fake.clock,()=>count++);
 fake.frame();cancel();fake.frame();fake.timeout();assert.equal(count,0);
});
