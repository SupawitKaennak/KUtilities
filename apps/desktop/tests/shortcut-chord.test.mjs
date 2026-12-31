import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import {renderToStaticMarkup} from "react-dom/server";
import {createServer} from "vite";
import {chordKeys,makeChord,isValidChord,chordIdentity} from "../src/features/automation/shortcut-keys.ts";
test("chords migrate old settings and reject duplicates and partial selections",()=>{
 assert.deepEqual(chordKeys({key:65,modifiers:3}),[17,18,65]);
 const chord=makeChord([17,5,65]); assert.deepEqual(chordKeys(chord),[17,5,65]);assert.ok(isValidChord(chord));
 assert.equal(chordIdentity(chord),chordIdentity(makeChord([65,17,5])));
 assert.ok(!isValidChord(makeChord([17,17])));assert.ok(!isValidChord(makeChord([17,0])));
});
test("selected shortcut options are disabled in other dropdowns",async()=>{
 const oldDocument=globalThis.document,oldStorage=globalThis.localStorage;
 globalThis.document={documentElement:{lang:"",dataset:{}}};globalThis.localStorage={getItem:()=>null,setItem:()=>{}};
 const server=await createServer({configFile:false,server:{middlewareMode:true},appType:"custom",logLevel:"silent"});
 try {const {ShortcutEditor}=await server.ssrLoadModule("/src/features/automation/ShortcutRow.tsx");
  const html=renderToStaticMarkup(React.createElement(ShortcutEditor,{label:"shortcut",value:makeChord([17,5,65]),disabled:false,onChange:()=>{}}));
  assert.equal((html.match(/<select /g)||[]).length,3);
  assert.equal((html.match(/value="17" disabled=""/g)||[]).length,2);
  assert.equal((html.match(/value="5" disabled=""/g)||[]).length,2);
  assert.ok(html.includes("Mouse X1 (Back)"));assert.ok(html.includes("ตรวจจับ HID เมาส์ / คีย์บอร์ด")||html.includes("Detect HID Mouse / Keyboard"));
 }finally{await server.close();globalThis.document=oldDocument;globalThis.localStorage=oldStorage}
});

test("wheel and detected virtual keys survive storage while opposite directions are rejected",()=>{
 const chord=makeChord([162,256]);const restored=JSON.parse(JSON.stringify(chord));
 assert.ok(isValidChord(restored));assert.deepEqual(chordKeys(restored),[162,256]);
 assert.ok(isValidChord(makeChord([179])));assert.ok(isValidChord(makeChord([123])));
 assert.ok(!isValidChord(makeChord([256,257])));assert.ok(!isValidChord(makeChord([7])));
});

test("raw HID bindings roundtrip alongside keyboard shortcuts",()=>{
 const hid={vendorId:1234,productId:5678,collectionPage:65280,collectionUsage:1,usagePage:9,usage:3};
 const chord=makeChord([17],hid);const restored=JSON.parse(JSON.stringify(chord));assert.ok(isValidChord(restored));assert.deepEqual(restored.hid,hid);
 assert.ok(isValidChord(makeChord([],hid)));assert.ok(!isValidChord(makeChord([],{...hid,usage:0})));
});

test("raw keyboard identities persist with readable names",async()=>{
 const {hidLabel}=await import("../src/features/automation/shortcut-keys.ts");
 const k={vendorId:0,productId:0,collectionPage:1,collectionUsage:6,usagePage:7,usage:30,deviceId:123,virtualKey:65};
 const value=JSON.parse(JSON.stringify(makeChord([],k)));assert.ok(isValidChord(value));assert.match(hidLabel(value.hid),/Keyboard.*A.*Scan/);
});
