import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

test("one results list offers selectable files and folders",async()=>{
 const oldDocument=globalThis.document,oldStorage=globalThis.localStorage;
 globalThis.document={documentElement:{lang:"",dataset:{}}};
 globalThis.localStorage={getItem:key=>key==="kutilities-language"?"en":null};
 const server=await createServer({configFile:false,server:{middlewareMode:true},appType:"custom",logLevel:"silent"});
 try{
  const {default:TempResults}=await server.ssrLoadModule("/src/features/storage/TempResults.tsx");
  const entries=[{kind:"folder",id:0,path:"C:\\Temp\\folder-one",files:1,size:5,status:"ready",error:null},{kind:"file",id:0,path:"C:\\Temp\\file-one.tmp",size:5,modified_ms:1,status:"ready",error:null}];
  const html=renderToStaticMarkup(React.createElement(TempResults,{entries,selection:{all:false,items:new Map()},folderSelection:{all:false,items:new Map()},disabled:false,onToggle:()=>{},formatBytes:n=>`${n} B`}));
  assert.equal((html.match(/class="storage-list"/g)??[]).length,1);
  assert.match(html,/folder-one/);assert.match(html,/file-one\.tmp/);assert.equal((html.match(/type="checkbox"/g)??[]).length,2);assert.doesNotMatch(html,/Delete folder/);
 }finally{await server.close();globalThis.document=oldDocument;globalThis.localStorage=oldStorage}
});
