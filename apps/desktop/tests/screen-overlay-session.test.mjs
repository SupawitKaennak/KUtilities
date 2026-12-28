import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";

test("closing during OCR prevents translation; the overlay can then be selected again", async () => {
 const oldWindow=globalThis.window, oldTauri=globalThis.isTauri;
 const calls=[],callbacks=new Map();let nextCallback=0, resolveOcr, captures=0, holdOcr=true;
 globalThis.isTauri=true;
 globalThis.window={__TAURI_INTERNALS__:{metadata:{currentWindow:{label:"main"}},transformCallback(fn){const id=++nextCallback;callbacks.set(id,fn);return id},async invoke(command,args={}){
  calls.push([command,args]);
  if(command==="plugin:event|listen")return 1;
  if(command==="ocr_overlay_capture")return {image:"test-image",session:++captures};
  if(command==="paddle_ocr")return holdOcr?new Promise(resolve=>{resolveOcr=resolve}):[];
  if(command==="translate_google"||command==="ocr_overlay_show")throw new Error("Cancelled work must not translate or display");
  return null;
 }}};
 const server=await createServer({configFile:false,server:{middlewareMode:true},appType:"custom",logLevel:"silent"});
 const waitFor=async predicate=>{for(let i=0;i<100;i++){if(predicate())return;await new Promise(resolve=>setTimeout(resolve,10))}throw new Error("Timed out waiting for overlay state")};
 try{
  const session=await server.ssrLoadModule("/src/features/ocr/screen-overlay-session.ts");
  const config={language:"multi",target:"th",translation:{provider:"google",models:{},baseUrl:""}};
  const first=session.startScreenOverlay(config);
  await waitFor(()=>typeof resolveOcr==="function");
  assert.equal(session.overlaySnapshot().phase,"processing");
  const listenerId=calls.find(([name])=>name==="plugin:event|listen")[1].handler;
  callbacks.get(listenerId)({payload:"close"});
  await waitFor(()=>calls.some(([name])=>name==="plugin:window|show"));
  resolveOcr([{text:"private screen text",quad:[[0,0],[10,0],[10,10],[0,10]],confidence:1}]);
  await first;
  assert.equal(session.overlaySnapshot().phase,"idle");
  assert.equal(calls.some(([name])=>name==="translate_google"),false);
  assert.equal(calls.some(([name])=>name==="ocr_overlay_show"),false);
  assert.equal(calls.some(([name])=>name.includes("clipboard")),false);

  holdOcr=false;
  await session.startScreenOverlay(config);
  assert.equal(session.overlaySnapshot().phase,"visible");
  assert.ok(calls.some(([name,args])=>name==="ocr_overlay_status"&&args.status==="empty"));
  callbacks.get(listenerId)({payload:"retry"});
  await waitFor(()=>captures===3&&session.overlaySnapshot().phase==="visible");
  assert.equal(captures,3);
 }finally{await server.close();globalThis.window=oldWindow;globalThis.isTauri=oldTauri}
});
