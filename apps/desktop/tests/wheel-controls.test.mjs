import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

test("expanded wheel offers an accessible quit control and disables it during transitions",async()=>{
 const oldDocument=globalThis.document,oldStorage=globalThis.localStorage;
 globalThis.document={documentElement:{lang:"",dataset:{}}};
 globalThis.localStorage={getItem:key=>key==="kutilities-language"?"en":null};
 const server=await createServer({configFile:false,server:{middlewareMode:true},appType:"custom",logLevel:"silent"});
 try{
  const {MiniToolbar}=await server.ssrLoadModule("/src/app/components/MiniToolbar.tsx");
  const props={expanded:true,group:null,setGroup:()=>{},closing:false,resizing:false,barBusy:false,transitioning:false,pinned:false,error:"",setError:()=>{},onOpenFromBar:async()=>{},onChangeBar:async()=>{},onToggleWheel:async()=>{},onTogglePin:async()=>{},onExit:()=>{},onDragBar:()=>{},tooltip:{bind:()=>({})},background:{state:{activities:[],clicker:null,macro_keys:null,patterns:false,launcher:false},stopping:new Set(),stopErrors:{},error:"",stop:async()=>{}}};
  const render=extra=>renderToStaticMarkup(React.createElement(MiniToolbar,{...props,...extra}));
  assert.match(render({}),/aria-label="Popup Toolbar"/);
  assert.match(render({resizing:true}),/wheel-stage[^\"]*is-resizing/);
  assert.match(render({}),/aria-label="Close Popup Toolbar"/);
  assert.match(render({expanded:false}),/aria-label="Open Popup Toolbar"/);
  assert.match(render({}),/aria-label="Quit KUtilities"/);
  assert.doesNotMatch(render({expanded:false}),/aria-label="Quit KUtilities"/);
  assert.match(render({transitioning:true}),/aria-label="Quit KUtilities" disabled=""/);
  assert.match(render({group:"ocr"}),/aria-label="Back"/);
 }finally{await server.close();globalThis.document=oldDocument;globalThis.localStorage=oldStorage}
});
