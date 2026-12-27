import test from "node:test";
import assert from "node:assert/strict";
import { isDirection,radialPosition } from "../src/app/components/radial-layout.ts";
test("radial submenu mirrors the same arc on every side",()=>{
  assert.deepEqual(radialPosition(1,3,"up"),{left:"50%",top:"25%"});
  assert.deepEqual(radialPosition(1,3,"down"),{left:"50%",top:"75%"});
  assert.deepEqual(radialPosition(1,3,"right"),{left:"75%",top:"50%"});
  assert.deepEqual(radialPosition(1,3,"left"),{left:"25%",top:"50%"});
  assert.notDeepEqual(radialPosition(0,2,"up"),radialPosition(1,2,"up"));
  assert.equal(isDirection("diagonal"),false);
});
