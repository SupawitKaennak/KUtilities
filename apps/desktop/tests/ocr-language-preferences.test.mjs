import test from "node:test";
import assert from "node:assert/strict";

test("OCR language choices persist for wheel overlay and reject invalid stored values", async () => {
 const previous=globalThis.localStorage,values=new Map();
 globalThis.localStorage={getItem:key=>values.get(key)??null,setItem:(key,value)=>values.set(key,value)};
 try{
  const first=await import("../src/features/ocr/language-preferences.ts?first");
  assert.deepEqual(first.readOcrLanguages(),{language:"multi",target:"th"});
  first.updateOcrLanguages({language:"thai"});first.updateOcrLanguages({target:"ja"});
  const reloaded=await import("../src/features/ocr/language-preferences.ts?reloaded");
  assert.deepEqual(reloaded.readOcrLanguages(),{language:"thai",target:"ja"});
  reloaded.updateOcrLanguages({language:"invalid",target:"invalid"});
  assert.deepEqual(reloaded.readOcrLanguages(),{language:"thai",target:"ja"});
  values.set("kutilities-ocr-languages",'{"language":"bad","target":"en"}');
  const invalid=await import("../src/features/ocr/language-preferences.ts?invalid");
  assert.deepEqual(invalid.readOcrLanguages(),{language:"multi",target:"en"});
 }finally{globalThis.localStorage=previous}
});

test("OCR language choices remain usable if browser storage is unavailable", async () => {
 const previous=globalThis.localStorage;
 globalThis.localStorage={getItem(){throw new Error("unavailable")},setItem(){throw new Error("unavailable")}};
 try{
  const prefs=await import("../src/features/ocr/language-preferences.ts?unavailable");
  prefs.updateOcrLanguages({language:"thai",target:"en"});
  assert.deepEqual(prefs.readOcrLanguages(),{language:"thai",target:"en"});
 }finally{globalThis.localStorage=previous}
});
