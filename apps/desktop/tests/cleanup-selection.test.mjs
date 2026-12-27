import test from "node:test";
import assert from "node:assert/strict";
import {allSelection,emptySelection,isSelected,selectionTotals,toggleSelection} from "../src/features/storage/cleanup-selection.ts";
test("selecting files across pages preserves counts and sizes",()=>{
 let s=emptySelection();s=toggleSelection(s,1,10);s=toggleSelection(s,201,20);
 assert.deepEqual(selectionTotals(s,500,5000),{count:2,bytes:30});assert.equal(isSelected(s,201),true);
 s=toggleSelection(s,1,10);assert.deepEqual(selectionTotals(s,500,5000),{count:1,bytes:20});
});
test("select all includes every page and individual exclusions",()=>{
 let s=allSelection();assert.equal(isSelected(s,700),true);s=toggleSelection(s,700,40);
 assert.equal(isSelected(s,700),false);assert.deepEqual(selectionTotals(s,1000,10000),{count:999,bytes:9960});
 s=toggleSelection(s,700,40);assert.deepEqual(selectionTotals(s,1000,10000),{count:1000,bytes:10000});
});
