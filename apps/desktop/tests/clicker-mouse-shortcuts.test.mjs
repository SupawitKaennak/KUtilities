import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";
test("Auto Clicker offers keyboard and all standard mouse shortcut buttons",async()=>{
 const oldDocument=globalThis.document,oldStorage=globalThis.localStorage;
 globalThis.document={documentElement:{lang:"",dataset:{}}};
 globalThis.localStorage={getItem:()=>null,setItem:()=>{}};
 const server=await createServer({configFile:false,server:{middlewareMode:true},appType:"custom",logLevel:"silent"});
 try{
  const {default:ClickerPanel}=await server.ssrLoadModule("/src/features/automation/ClickerPanel.tsx");
  const html=renderToStaticMarkup(React.createElement(ClickerPanel));
  for(const label of ["Mouse Left","Mouse Right","Mouse Middle","Mouse X1 (Back)","Mouse X2 (Forward)"])assert.ok(html.includes(label));
  assert.ok(html.includes("Function keys"));
 }finally{await server.close();globalThis.document=oldDocument;globalThis.localStorage=oldStorage}
});
