import test from "node:test";
import assert from "node:assert/strict";
import {compilePatterns} from "../src/features/automation/pattern-model.ts";
const p=(keys,delay="0",hold="100")=>({id:"one",keys,delay,hold,shortcut:null});
test("a pattern may contain the same key repeatedly",()=>{assert.deepEqual(compilePatterns([p([162,65,65])])[0].keys,[162,65,65])});
test("duration counts repeated chords and reserved keys are rejected",()=>{assert.throws(()=>compilePatterns([p([65,65,65,65,65,65],"0","60000")]));assert.throws(()=>compilePatterns([p([65,65])],[65]))});

test("held first key has per-key timing and cannot occur twice",()=>{const pattern={...p([65,66,67]),holdFirst:true,steps:[{delay:"5",hold:"10"},{delay:"20",hold:"30"},{delay:"40",hold:"50"}]};const result=compilePatterns([pattern])[0];assert.equal(result.holdFirst,true);assert.deepEqual(result.steps[1],{delayMs:20,holdMs:30});assert.throws(()=>compilePatterns([{...pattern,keys:[65,66,65]}]));assert.throws(()=>compilePatterns([{...pattern,steps:[{delay:"-1",hold:"1"}]}]));});
