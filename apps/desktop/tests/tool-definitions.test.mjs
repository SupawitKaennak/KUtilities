import test from "node:test";
import assert from "node:assert/strict";
import {toolDefinitions,findTool,allStopTargets} from "../src/shared/contracts/tool-definitions.ts";
test("tool definitions have unique IDs, activity owners and valid stop targets",()=>{
 assert.equal(new Set(toolDefinitions.map(tool=>tool.id)).size,toolDefinitions.length);
 const activities=toolDefinitions.flatMap(tool=>tool.activities);
 assert.equal(new Set(activities).size,activities.length);
 for(const tool of toolDefinitions){assert.equal(findTool(tool.id),tool);if(tool.activities.length)assert.ok(tool.stopTargets.length);}
 assert.deepEqual(findTool("macro").stopTargets,["clicker","macro"]);
 assert.equal(findTool("disk").popup,"wide");
 assert.deepEqual([...allStopTargets].sort(),["launcher","clicker","macro","monitor","disk","media","clean","recovery","ai","clipboard","ocr","gpu-driver"].sort());
});
