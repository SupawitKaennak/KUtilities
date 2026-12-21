import assert from "node:assert/strict";
import {projectMousePath} from "../src/features/automation/mouse-path.ts";
assert.equal(projectMousePath([]),null);
const single=projectMousePath([{x:-1920,y:40,ms:0,dragging:false}]);assert.equal(single.start.x,300);assert.equal(single.start.y,105);
const result=projectMousePath([{x:-100,y:20,ms:0,dragging:false},{x:100,y:120,ms:30,dragging:true},{x:150,y:120,ms:60,dragging:false}]);
assert.ok(result.dragging.startsWith("M"));assert.ok(result.moving.startsWith("M"));assert.equal(result.count,3);assert.equal(result.startPoint.x,-100);assert.equal(result.endPoint.x,150);
assert.ok(result.start.x>=20&&result.end.x<=580);
console.log("Mouse path projection tests passed");
