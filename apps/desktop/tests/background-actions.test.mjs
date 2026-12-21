import test from "node:test";
import assert from "node:assert/strict";
import { stopToolWith, stoppedTool } from "../src/shared/background/background-actions.ts";

test("stopping disk sends only the disk deactivation and notifies only disk",async()=>{
 const calls=[],events=[];
 await stopToolWith(async(command,args)=>calls.push([command,args.tool]),"disk",tool=>events.push(tool));
 assert.deepEqual(calls,[["deactivate_tool","disk"]]);
 assert.deepEqual(events,["disk"]);
 assert.equal(stoppedTool({detail:{tool:"disk"}},"clean"),false);
 assert.equal(stoppedTool({detail:{tool:"disk"}},"disk"),true);
});
test("stopping Macro disables both recorder and its integrated clicker",async()=>{
 const calls=[],events=[];
 await stopToolWith(async(command,args)=>calls.push([command,args.tool]),"macro",tool=>events.push(tool));
 assert.deepEqual(calls,[["deactivate_tool","clicker"],["deactivate_tool","macro"]]);
 assert.deepEqual(events,["macro"]);
});
test("independent tools stay independent even when stopped together",async()=>{
 const calls=[];
 await Promise.all(["clipboard","media","clean"].map(tool=>stopToolWith(async(command,args)=>calls.push(args.tool),tool,()=>{})));
 assert.deepEqual(calls.sort(),["clean","clipboard","media"]);
});
test("a failed stop stays visible without falsely resetting that tool",async()=>{
 const events=[];
 await assert.rejects(stopToolWith(async()=>{throw new Error("cannot stop")},"disk",tool=>events.push(tool)),/cannot stop/);
 assert.deepEqual(events,[]);
 await assert.rejects(stopToolWith(async()=>{},"windows",()=>{}),/No background task/);
});
test("partial macro failure still refreshes its shared controls",async()=>{
 const events=[];
 await assert.rejects(stopToolWith(async(_,args)=>{if(args.tool==="macro")throw new Error("macro failed")},"macro",tool=>events.push(tool)),/macro failed/);
 assert.deepEqual(events,["macro"]);
 assert.equal(stoppedTool({detail:{tool:"all"}},"disk"),true);
 assert.equal(stoppedTool({detail:{tool:"macro"}},"clipboard"),false);
});
test("stopping NVIDIA setup and Process Manager uses separate targets",async()=>{
 const calls=[];
 await stopToolWith(async(_,args)=>calls.push(args.tool),"monitor",()=>{});
 await stopToolWith(async(_,args)=>calls.push(args.tool),"process",()=>{});
 assert.deepEqual(calls,["gpu-driver","monitor"]);
});
