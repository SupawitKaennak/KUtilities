import test from "node:test";
import assert from "node:assert/strict";
import { saveCompletedInpaint, peekCompletedInpaint, takeCompletedInpaint } from "../src/features/ocr/completed-inpaint.ts";

test("keeps an inpaint result until the OCR menu restores it",()=>{
 globalThis.window=new EventTarget();let notified=0;window.addEventListener("kutilities-sdxl-complete",()=>notified++);
 const result={source:"original",cleaned:"inpainted",blocks:[]};
 saveCompletedInpaint(result);assert.equal(notified,1);assert.equal(peekCompletedInpaint(),result);
 assert.equal(takeCompletedInpaint(),result);assert.equal(peekCompletedInpaint(),null);
});
