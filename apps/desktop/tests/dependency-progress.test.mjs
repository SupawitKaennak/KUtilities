import test from "node:test";
import assert from "node:assert/strict";
import { sdxlRows, transferLabel } from "../src/shared/dependencies/progress.ts";
const base={running:true,operation:"download",stage:"model_download",downloaded:320,total:1000,item_downloaded:0,item_total:0};
test("a model download animates only its own row",()=>{
 const rows=sdxlRows(base,null);
 assert.equal(rows.sdxl.running,true);assert.equal(rows.pytorch.running,false);
 assert.equal(rows.pytorch.blocked,true);assert.equal(rows.sdxl.downloaded,320);
});
test("runtime setup and pending requests never animate the model row",()=>{
 const rows=sdxlRows({...base,operation:"setup",stage:"torch",item_downloaded:30,item_total:50},null);
 assert.equal(rows.pytorch.running,true);assert.equal(rows.pytorch.downloaded,30);assert.equal(rows.pytorch.total,50);
 assert.equal(rows.sdxl.running,false);assert.equal(rows.sdxl.blocked,true);
 assert.equal(sdxlRows(null,"setup").pytorch.running,true);
 assert.equal(sdxlRows(null,"download").sdxl.running,true);
});
test("inpainting blocks downloads without showing either download as running",()=>{
 const rows=sdxlRows({...base,operation:"inpaint"},null);
 assert.equal(rows.pytorch.running,false);assert.equal(rows.sdxl.running,false);
 assert.equal(rows.pytorch.blocked,true);assert.equal(rows.sdxl.blocked,true);
});
test("transfer amounts clamp to known totals and retain unknown totals",()=>{
 assert.equal(transferLabel(5_000_000,10_000_000),"5.00 / 10.00 MB");
 assert.equal(transferLabel(12_000_000,10_000_000),"10.00 / 10.00 MB");
 assert.equal(transferLabel(2_000_000_000,0),"2.00 GB");
});
