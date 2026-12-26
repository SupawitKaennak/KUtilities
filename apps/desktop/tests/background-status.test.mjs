import test from "node:test";
import assert from "node:assert/strict";
import { activityLabel, emptyBackground, hasBackground, toolActivity } from "../src/shared/background/background-status.ts";

test("maps independent background jobs to the matching menu only",()=>{
  const state={...emptyBackground,activities:["Disk Analyzer","File Converter","Clipboard"]};
  assert.deepEqual(toolActivity(state,"files"),{kind:"running",details:["Disk Analyzer"]});
  assert.equal(toolActivity(state,"disk"),null);
  assert.deepEqual(toolActivity(state,"media"),{kind:"running",details:["File Converter"]});
  assert.deepEqual(toolActivity(state,"clipboard"),{kind:"running",details:["Clipboard"]});
  assert.equal(toolActivity(state,"macro"),null);
  assert.equal(toolActivity(state,"clean"),null);
});
test("places the clicker and macro shortcuts on Macro Recorder",()=>{
  const state={...emptyBackground,clicker:{key:117},macro_keys:{},patterns:true,launcher:true};
  assert.deepEqual(toolActivity(state,"macro"),{kind:"shortcut",details:["Auto Clicker","Macro","Pattern"]});
  assert.deepEqual(toolActivity(state,"launcher"),{kind:"shortcut",details:["Launcher"]});
  assert.equal(toolActivity(state,"clicker"),null);
  assert.equal(hasBackground(state),true);
});
test("running activity takes precedence while retaining shortcut details",()=>{
  const state={...emptyBackground,activities:["Auto Clicker"],clicker:{key:117},patterns:true};
  assert.deepEqual(toolActivity(state,"macro"),{kind:"clicking",details:["Auto Clicker","Pattern"]});
  assert.equal(hasBackground(emptyBackground),false);
});
test("detects an unmapped job without assigning it to another menu",()=>{
  const state={...emptyBackground,activities:["Future worker"]};
  assert.equal(hasBackground(state),true);
  assert.equal(toolActivity(state,"disk"),null);
});


test("Macro recording, playback and clicker have distinct labels and states",()=>{
 const recording={...emptyBackground,activities:["Mouse Recorder"],macro_keys:{}};
 const playing={...emptyBackground,activities:["Macro"],clicker:{key:117}};
 const clicking={...emptyBackground,activities:["Auto Clicker"]};
 assert.equal(toolActivity(recording,"macro").kind,"recording");
 assert.equal(toolActivity(playing,"macro").kind,"playing");
 assert.equal(toolActivity(clicking,"macro").kind,"clicking");
 assert.equal(activityLabel("recording"),"กำลังบันทึก");
 assert.equal(activityLabel("playing"),"กำลังเล่น");
 assert.equal(activityLabel("clicking"),"กำลังคลิก");
 assert.equal(activityLabel("shortcut"),"ปุ่มลัดพร้อมใช้งาน");
});

test("process priority activity belongs to Process Manager",()=>{
 const state={...emptyBackground,activities:["Performance Mode"]};
 assert.deepEqual(toolActivity(state,"process"),{kind:"running",details:["Performance Mode"]});
 assert.equal(toolActivity(state,"monitor"),null);
});

test("SDXL activity belongs to OCR and has a separate stop target",()=>{
 const state={...emptyBackground,activities:["OCR & Translate"]};
 assert.deepEqual(toolActivity(state,"ocr"),{kind:"running",details:["OCR & Translate"]});
 assert.equal(toolActivity(state,"media"),null);
});
test("NVIDIA installation status belongs only to System Monitor",()=>{
 const state={...emptyBackground,activities:["NVIDIA setup"]};
 assert.deepEqual(toolActivity(state,"monitor"),{kind:"running",details:["NVIDIA setup"]});
 assert.equal(toolActivity(state,"process"),null);
});
