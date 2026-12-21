import test from "node:test";
import assert from "node:assert/strict";
import {beginInpaintWorkspace,clearInpaintWorkspace,completeInpaintWorkspace,failInpaintWorkspace,getInpaintWorkspace,restoreInpaintImage,subscribeInpaintWorkspace,updateInpaintWorkspace} from "../src/features/ocr/inpaint-workspace.ts";
const block=(translation="แปลแล้ว")=>({quad:[[0,0],[10,0],[10,10],[0,10]],text:"original",confidence:.9,translation,color:"#ffffff",border:"#000000"});
const input=()=>({source:"data:image/png;base64,source",blocks:[block()],language:"multi",target:"th",view:true});
const reset=()=>{const current=getInpaintWorkspace();if(current?.status==="running")failInpaintWorkspace(current.id,"test cleanup");clearInpaintWorkspace()};

test("closing and reopening while running retains the image, translation and settings",()=>{
 reset();let firstViewNotifications=0;const unsubscribe=subscribeInpaintWorkspace(()=>firstViewNotifications++);
 const original=input(),id=beginInpaintWorkspace(original);assert.equal(firstViewNotifications,1);
 original.blocks[0].translation="mutated outside store";unsubscribe();
 const reopened=getInpaintWorkspace();assert.equal(reopened.id,id);assert.equal(reopened.status,"running");assert.equal(reopened.source,input().source);assert.equal(reopened.blocks[0].translation,"แปลแล้ว");assert.equal(reopened.target,"th");
 let reopenedNotifications=0;const closeAgain=subscribeInpaintWorkspace(()=>reopenedNotifications++);
 updateInpaintWorkspace(id,{blocks:[block("แก้คำแปล")],view:false});assert.equal(reopenedNotifications,1);closeAgain();
 assert.equal(getInpaintWorkspace().blocks[0].translation,"แก้คำแปล");assert.equal(getInpaintWorkspace().view,false);
 completeInpaintWorkspace(id,"data:image/png;base64,cleaned");
 const afterFinish=getInpaintWorkspace();assert.equal(afterFinish.status,"complete");assert.equal(afterFinish.cleaned,"data:image/png;base64,cleaned");assert.equal(afterFinish.blocks[0].translation,"แก้คำแปล");reset();
});

test("changing which text is masked keeps edits and requires a fresh inpaint",()=>{
 reset();const id=beginInpaintWorkspace(input());updateInpaintWorkspace(id,{blocks:[block("")]});completeInpaintWorkspace(id,"old-result");
 assert.equal(getInpaintWorkspace().status,"needs-retry");assert.equal(getInpaintWorkspace().cleaned,null);assert.equal(getInpaintWorkspace().blocks[0].translation,"");reset();
});

test("a failed or stopped job keeps the image and stale jobs cannot replace a new one",()=>{
 reset();const first=beginInpaintWorkspace(input());assert.equal(clearInpaintWorkspace(),false);assert.throws(()=>beginInpaintWorkspace(input()),/already running/);
 failInpaintWorkspace(first,"Stopped");assert.equal(getInpaintWorkspace().source,input().source);assert.equal(getInpaintWorkspace().error,"Stopped");
 const second=beginInpaintWorkspace({...input(),source:"new image"});completeInpaintWorkspace(first,"stale result");
 assert.equal(getInpaintWorkspace().id,second);assert.equal(getInpaintWorkspace().source,"new image");assert.equal(getInpaintWorkspace().status,"running");
 completeInpaintWorkspace(second,"new result");updateInpaintWorkspace(second,{blocks:[block("")]});assert.equal(getInpaintWorkspace().status,"needs-retry");assert.equal(getInpaintWorkspace().cleaned,null);reset();
});


test("closing during image decoding cannot overwrite the reopened view",async()=>{
 reset();const id=beginInpaintWorkspace(input());let resolveOld;let open=true,applied=false;
 const oldView=restoreInpaintImage(id,()=>new Promise(resolve=>{resolveOld=resolve}),()=>open,()=>{applied=true});
 open=false;resolveOld("old decoded image");assert.equal(await oldView,false);assert.equal(applied,false);
 let resolveNew;const newView=restoreInpaintImage(id,()=>new Promise(resolve=>{resolveNew=resolve}),()=>true,(image,snapshot)=>{applied={image,snapshot}});
 updateInpaintWorkspace(id,{blocks:[block("แก้ไขระหว่างรอ")]});completeInpaintWorkspace(id,"cleaned");resolveNew("decoded image");
 assert.equal(await newView,true);assert.equal(applied.image,"decoded image");assert.equal(applied.snapshot.status,"complete");assert.equal(applied.snapshot.blocks[0].translation,"แก้ไขระหว่างรอ");reset();
});

test("a late decode from an older job cannot replace a newer job",async()=>{
 reset();const first=beginInpaintWorkspace(input());let resolveImage,applied=false;
 const pending=restoreInpaintImage(first,()=>new Promise(resolve=>{resolveImage=resolve}),()=>true,()=>{applied=true});
 failInpaintWorkspace(first,"Stopped");const second=beginInpaintWorkspace({...input(),source:"new image"});
 resolveImage("old decoded image");assert.equal(await pending,false);assert.equal(applied,false);assert.equal(getInpaintWorkspace().id,second);reset();
});
