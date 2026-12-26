import test from "node:test";
import assert from "node:assert/strict";
import { wheelPoint,childAngle } from "../src/app/components/wheel-layout.ts";
test("wheel and child tools fit around a shared centre",()=>{
  assert.deepEqual(wheelPoint(-90,27.5),{x:0,y:-27.5});
  assert.deepEqual(wheelPoint(0,27.5),{x:27.5,y:0});
  for(let i=0;i<14;i++){const p=wheelPoint(i*360/14,27.5);assert.ok(Math.abs(Math.hypot(p.x,p.y)-27.5)<0.001)}
  assert.deepEqual([0,1,2].map(i=>childAngle(30,i,3)),[12,30,48]);
  assert.deepEqual([0,1].map(i=>childAngle(0,i,2)),[-9,9]);
});
