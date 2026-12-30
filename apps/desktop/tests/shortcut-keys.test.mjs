import test from "node:test";
import assert from "node:assert/strict";
import {shortcutGroups,shortcutLabel,isSupportedShortcut} from "../src/features/automation/shortcut-keys.ts";
import {isShortcut} from "../src/features/automation/pattern-model.ts";
test("shortcut groups distinguish numpad, number row and navigation keys",()=>{
 const all=shortcutGroups.flatMap(g=>g.options);assert.equal(new Set(all.map(x=>x.key)).size,all.length);
 assert.equal(shortcutLabel(96,0),"Numpad 0");assert.equal(shortcutLabel(48,2),"Ctrl + 0 (number row)");assert.equal(shortcutLabel(38,0),"Arrow Up");assert.equal(shortcutLabel(135,0),"F24");
 assert.ok(isShortcut({key:96,modifiers:0}));assert.ok(isShortcut({key:38,modifiers:0}));assert.ok(isShortcut({key:135,modifiers:0}));assert.ok(!isSupportedShortcut(123,0));assert.ok(!isSupportedShortcut(48,0));assert.ok(isSupportedShortcut(48,2));assert.ok(!isSupportedShortcut(186,0));assert.ok(isSupportedShortcut(186,1));
});

test("macro shortcuts support mouse buttons independently of keyboard modifiers",()=>{
 for(const [key,label] of [[1,"Mouse Left"],[2,"Mouse Right"],[4,"Mouse Middle"],[5,"Mouse X1 (Back)"],[6,"Mouse X2 (Forward)"]]){
  assert.ok(isShortcut({key,modifiers:0}));assert.equal(shortcutLabel(key,0),label);assert.ok(isShortcut({key,modifiers:2}));
 }
});
