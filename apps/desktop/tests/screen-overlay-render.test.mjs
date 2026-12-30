import test from "node:test";
import assert from "node:assert/strict";
import { renderImage } from "../src/features/ocr/render.ts";

test("screen overlay leaves non-text areas transparent and covers only translated blocks", () => {
 const original=globalThis.document,calls=[];
 const context={drawImage:(...args)=>calls.push(["draw",...args]),getImageData:()=>({width:100,height:60,data:new Uint8ClampedArray(100*60*4)}),clearRect:(...args)=>calls.push(["clear",...args]),save(){},restore(){},translate(){},rotate(){},fillRect:(...args)=>calls.push(["fill",...args]),measureText:()=>({width:10}),strokeText(){},fillText(){}};
 const canvas={width:0,height:0,getContext:()=>context};
 globalThis.document={createElement:()=>canvas};
 try{
  const block={quad:[[10,10],[30,10],[30,20],[10,20]],text:"source",translation:"translated",confidence:1,color:"",border:""};
  const result=renderImage({naturalWidth:100,naturalHeight:60},[block],true,null,true);
  assert.equal(result,canvas);
  assert.deepEqual(calls.filter(([name])=>name==="clear"),[["clear",0,0,100,60]]);
  assert.deepEqual(calls.filter(([name])=>name==="fill"),[["fill",-1,-1,22,12]]);
  assert.ok(calls.findIndex(([name])=>name==="clear")<calls.findIndex(([name])=>name==="fill"));
 }finally{globalThis.document=original}
});
