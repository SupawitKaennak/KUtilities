import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

test("input tester renders the full keyboard and all mouse controls", async()=>{
 const oldDocument=globalThis.document,oldStorage=globalThis.localStorage;
 globalThis.document={documentElement:{lang:"",dataset:{}}};
 globalThis.localStorage={getItem:key=>key==="kutilities-language"?"en":null};
 const server=await createServer({configFile:false,server:{middlewareMode:true},appType:"custom",logLevel:"silent"});
 try {
  const {default:InputTester}=await server.ssrLoadModule("/src/features/automation/InputTester.tsx");
  const html=renderToStaticMarkup(React.createElement(InputTester,{active:true,disabled:false,onChange:()=>{}}));
  assert.equal((html.match(/class="macro-key /g)??[]).length,104);
  for(const label of ["Left","Right","Middle","X1","X2"])assert.match(html,new RegExp(`>${label}</span>`));
  assert.match(html,/ANSI keyboard/);
 } finally {await server.close();globalThis.document=oldDocument;globalThis.localStorage=oldStorage;}
});
