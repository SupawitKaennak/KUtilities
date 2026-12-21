import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import postcss from "postcss";
function cssFiles(dir){return fs.readdirSync(dir,{withFileTypes:true}).flatMap(e=>e.isDirectory()?cssFiles(path.join(dir,e.name)):e.name.endsWith(".css")?[path.join(dir,e.name)]:[])}
test("theme styles use neutral hexadecimal colors",()=>{
 const bad=[];
 for(const file of cssFiles("src").filter(file=>!file.endsWith("semantic-colors.css")))postcss.parse(fs.readFileSync(file,"utf8"),{from:file}).walkDecls(d=>{
  for(const raw of d.value.match(/#[0-9a-fA-F]{3,8}\b/g)??[]){let h=raw.slice(1);if(h.length===3||h.length===4)h=[...h].map(c=>c+c).join("");if((h.length===6||h.length===8)&&(h.slice(0,2).toLowerCase()!==h.slice(2,4).toLowerCase()||h.slice(2,4).toLowerCase()!==h.slice(4,6).toLowerCase()))bad.push(`${file}: ${raw}`)}
 });
 assert.deepEqual(bad,[]);
});

test("semantic colors are defined separately for status and charts",()=>{
 const css=fs.readFileSync("src/shared/preferences/semantic-colors.css","utf8");
 for(const key of ["--chart-cpu","--chart-memory","--chart-disk","--chart-network","--chart-gpu",".mini-tool-status.shortcut",".mini-tool-status.recording",".tool-card-status.failed"])assert.ok(css.includes(key),`Missing ${key}`);
});
