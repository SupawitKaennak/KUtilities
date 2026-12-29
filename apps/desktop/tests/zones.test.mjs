import { strict as assert } from "node:assert";
import { generate, templates, windowsSnapPresets, extraSnapPresets, uniquePresetLayouts, normalizeSettings } from "../src/features/window-manager/zone-layouts.ts";
const base = {id:"test",name:"Test",kind:"grid",rows:1,columns:1,gap:8,priority:60};
function verifyPartition(zones) {
 assert.equal(zones.reduce((sum,z)=>sum+z.width*z.height,0),10000*10000);
 for(const z of zones){assert.ok(z.x>=0&&z.y>=0&&z.width>0&&z.height>0&&z.x+z.width<=10000&&z.y+z.height<=10000);}
 for(let i=0;i<zones.length;i++)for(let j=i+1;j<zones.length;j++){const a=zones[i],b=zones[j];const overlapX=Math.max(0,Math.min(a.x+a.width,b.x+b.width)-Math.max(a.x,b.x));const overlapY=Math.max(0,Math.min(a.y+a.height,b.y+b.height)-Math.max(a.y,b.y));assert.equal(overlapX*overlapY,0);}
}
for(let rows=1;rows<=6;rows++)for(let columns=1;columns<=6;columns++){const zones=generate({...base,rows,columns});assert.equal(zones.length,rows*columns);verifyPartition(zones);}
for(const priority of [40,50,60,80])verifyPartition(generate({...base,kind:"priority",priority}));
assert.equal(generate({...base,kind:"none"}).length,0);assert.equal(generate({...base,kind:"focus"}).length,3);
assert.equal(windowsSnapPresets.length,6);assert.equal(extraSnapPresets.length,6);
assert.equal(new Set([...windowsSnapPresets,...extraSnapPresets].map(p=>p.id)).size,12);
for(const preset of [...windowsSnapPresets,...extraSnapPresets]){
 const zones=generate(preset);assert.ok(zones.length>=2&&zones.length<=4);verifyPartition(zones);
 if(["wide_left","wide_right","main_left","main_right","main_top","main_bottom","priority"].includes(preset.kind)) for(const priority of [40,50,67,80]) verifyPartition(generate({...preset,priority}));
}
const byId=id=>generate([...windowsSnapPresets,...extraSnapPresets].find(p=>p.id===id));
assert.deepEqual(byId("snap-wide-left").map(z=>z.width),[6700,3300]);
assert.deepEqual(byId("snap-wide-right").map(z=>z.width),[3300,6700]);
assert.deepEqual(byId("snap-main-left").map(z=>[z.x,z.y,z.width,z.height]),[[0,0,5000,10000],[5000,0,5000,5000],[5000,5000,5000,5000]]);
assert.deepEqual(byId("snap-main-bottom").map(z=>[z.x,z.y,z.width,z.height]),[[0,0,5000,5000],[5000,0,5000,5000],[0,5000,10000,5000]]);
console.log("Zone template tests passed");

const catalog=uniquePresetLayouts([...templates,...windowsSnapPresets,...extraSnapPresets]);
assert.equal(catalog.layouts.length,15);
assert.equal(catalog.canonicalIds["snap-thirds"],"columns");
assert.equal(catalog.canonicalIds["snap-quarters"],"grid");
assert.equal(catalog.canonicalIds["snap-three-rows"],"rows");
assert.notEqual(catalog.canonicalIds["snap-center"],catalog.canonicalIds["priority"]);
for(const preset of [...templates,...windowsSnapPresets,...extraSnapPresets]){
 const canonical=catalog.layouts.find(item=>item.id===catalog.canonicalIds[preset.id]);
 assert.ok(canonical);assert.deepEqual(generate(canonical),generate(preset));
}

assert.ok([...templates,...windowsSnapPresets,...extraSnapPresets].every(layout=>layout.gap===0));
const oldSettings={custom:[{...base,id:"custom-old"}],selected:{display:{...base},other:{...base,gap:12}}};
const migrated=normalizeSettings(oldSettings);
assert.equal(migrated.custom[0].gap,0);
assert.equal(migrated.selected.display.gap,0);
assert.equal(migrated.selected.other.gap,12);
assert.equal(oldSettings.selected.display.gap,8);
const chosen={...migrated,selected:{display:{...base,gap:8}}};
assert.equal(normalizeSettings(chosen).selected.display.gap,8);
