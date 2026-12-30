import test from "node:test";
import assert from "node:assert/strict";
import { WheelGroupHistory } from "../src/app/navigation-history.ts";

test("switching groups replaces the previous group instead of storing it",()=>{
 const groups=new WheelGroupHistory();
 assert.equal(groups.select("files"),"files");
 assert.equal(groups.select("ocr"),"ocr");
 assert.equal(groups.select("network"),"network");
 assert.equal(groups.back(),null);
 assert.equal(groups.back(),null);
});

test("closing a group and resetting wheel mode never restores an older group",()=>{
 const groups=new WheelGroupHistory();
 groups.select("files");groups.select("network");
 assert.equal(groups.select(null),null);
 assert.equal(groups.back(),null);
 groups.select("ocr");groups.clear();assert.equal(groups.back(),null);
});
