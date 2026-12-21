import { ansiKeys, selectableKeyCodes, keyboardWidth, keyboardHeight } from "../src/features/automation/keyboard-layout.ts";
import assert from "node:assert/strict";
assert.equal(ansiKeys.length,104);
assert.equal(new Set(ansiKeys.map(key=>key.id)).size,104);
assert.equal(selectableKeyCodes.length,103);
assert.ok(selectableKeyCodes.includes(119), "F8 must be selectable");
assert.equal(ansiKeys.find(key=>key.id==="num-enter")?.code,ansiKeys.find(key=>key.id==="enter")?.code);
for(const [i,a] of ansiKeys.entries()){
 assert.ok(a.x>=0&&a.y>=0&&a.x+a.width<=keyboardWidth&&a.y+a.height<=keyboardHeight,`${a.id} outside keyboard`);
 for(const b of ansiKeys.slice(i+1))assert.ok(a.x+a.width<=b.x||b.x+b.width<=a.x||a.y+a.height<=b.y||b.y+b.height<=a.y,`${a.id} overlaps ${b.id}`);
}
console.log("104-key ANSI layout tests passed");
