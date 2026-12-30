import test from "node:test";
import assert from "node:assert/strict";
import { waitForWheelPaint, waitForWheelViewport } from "../src/app/window/wheel-paint.ts";

function fakeWindow(){
 const listeners=new Set();let frames=0;
 return {innerWidth:72,innerHeight:72,setTimeout,clearTimeout,
  requestAnimationFrame:fn=>setTimeout(()=>{frames++;fn()},0),cancelAnimationFrame:clearTimeout,
  addEventListener:(name,fn)=>{if(name==="resize")listeners.add(fn)},
  removeEventListener:(name,fn)=>{if(name==="resize")listeners.delete(fn)},
  resize(width,height){this.innerWidth=width;this.innerHeight=height;for(const fn of [...listeners])fn()},
  get frames(){return frames},get listeners(){return listeners.size}
 };
}

test("keeps the wheel hidden until resize and two paint frames",async()=>{
 const original=globalThis.window,window=fakeWindow();globalThis.window=window;
 try{
  let finished=false;const wait=waitForWheelViewport({width:72,height:72}).then(()=>{finished=true});
  await new Promise(resolve=>setTimeout(resolve,10));assert.equal(finished,false);
  window.resize(600,600);await wait;
  assert.equal(window.frames,2);assert.equal(window.listeners,0);
 }finally{globalThis.window=original}
});

test("settles even when the viewport does not resize or frames are throttled",async()=>{
 const original=globalThis.window,window=fakeWindow();globalThis.window=window;
 try{
  await waitForWheelViewport({width:72,height:72});
  assert.equal(window.listeners,0);assert.equal(window.frames,2);
  window.requestAnimationFrame=()=>1;
  await waitForWheelPaint();
 }finally{globalThis.window=original}
});
