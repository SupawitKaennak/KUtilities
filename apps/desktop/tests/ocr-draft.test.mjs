import test from "node:test";
import assert from "node:assert/strict";
import { clearOcrDraft, getOcrDraft, setOcrDraft, updateOcrDraft } from "../src/features/ocr/draft-workspace.ts";

test("OCR draft keeps the original image and edits only for the current session",()=>{
 clearOcrDraft();const blob=new Blob(["image"]);
 setOcrDraft({blob,blocks:[],language:"multi",target:"th",view:true});
 updateOcrDraft({target:"en",view:false});
 assert.equal(getOcrDraft().blob,blob);assert.equal(getOcrDraft().target,"en");assert.equal(getOcrDraft().view,false);
 clearOcrDraft();assert.equal(getOcrDraft(),null);
});
