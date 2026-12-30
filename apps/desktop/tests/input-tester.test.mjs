import test from "node:test";
import assert from "node:assert/strict";
import { physicalKeyId, mouseButtonName } from "../src/features/automation/input-tester-model.ts";
test("tester distinguishes keyboard locations and numpad keys",()=>{
 assert.equal(physicalKeyId("ControlLeft"),"ctrl-left");assert.equal(physicalKeyId("ControlRight"),"ctrl-right");
 assert.equal(physicalKeyId("Enter"),"enter");assert.equal(physicalKeyId("NumpadEnter"),"num-enter");
 assert.equal(physicalKeyId("Digit1"),"digit-1");assert.equal(physicalKeyId("Numpad1"),"num1");
 assert.equal(physicalKeyId("KeyA"),"key-A");assert.equal(physicalKeyId("F12"),"f12");assert.equal(physicalKeyId("Unidentified"),null);
});
test("tester maps all five standard mouse buttons",()=>{
 assert.deepEqual([0,1,2,3,4,5].map(mouseButtonName),["left","middle","right","back","forward",null]);
});
