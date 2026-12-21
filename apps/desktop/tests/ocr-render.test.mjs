import { test } from "node:test";
import assert from "node:assert/strict";
import { sampleColors } from "../src/features/ocr/render.ts";

test("samples text and background independently of neighboring regions", () => {
 const width=80,height=50,data=new Uint8ClampedArray(width*height*4).fill(255);
 for(let y=18;y<28;y++)for(let x=22;x<48;x++){const i=(y*width+x)*4;data[i]=0;data[i+1]=0;data[i+2]=0;}
 const style=sampleColors({width,height,data}, {quad:[[15,12],[55,12],[55,34],[15,34]]});
 assert.equal(style.background,"rgb(255,255,255)");
 assert.equal(style.foreground,"rgb(0,0,0)");
});
test("clamps samples for text at an image edge",()=>{
 const image={width:2,height:2,data:new Uint8ClampedArray(16).fill(255)};
 assert.doesNotThrow(()=>sampleColors(image,{quad:[[0,0],[1,0],[1,1],[0,1]]}));
});
