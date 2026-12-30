export type Kind="none"|"focus"|"columns"|"rows"|"grid"|"priority"|"custom"|"wide_left"|"wide_right"|"main_left"|"main_right"|"main_top"|"main_bottom";
export type Layout={id:string;name:string;kind:Kind;rows:number;columns:number;gap:number;priority:number};
export type Settings={custom:Layout[];selected:Record<string,Layout>;gap_defaults_version?:number};
export type Zone={x:number;y:number;width:number;height:number};

/** Old installations used 8px as a default; preserve other saved choices. */
export function normalizeSettings(settings:Settings):Settings {
 if((settings.gap_defaults_version??0)>=1)return settings;
 const update=(layout:Layout):Layout=>layout.gap===8?{...layout,gap:0}:layout;
 return {...settings,custom:settings.custom.map(update),selected:Object.fromEntries(Object.entries(settings.selected).map(([id,layout])=>[id,update(layout)])),gap_defaults_version:1};
}

/** General templates, including non-snap layouts. */
export const templates:Layout[]=[
 {id:"none",name:"No layout",kind:"none",rows:1,columns:1,gap:0,priority:60},
 {id:"focus",name:"Focus",kind:"focus",rows:1,columns:3,gap:0,priority:60},
 {id:"columns",name:"Columns",kind:"columns",rows:1,columns:3,gap:0,priority:60},
 {id:"rows",name:"Rows",kind:"rows",rows:3,columns:1,gap:0,priority:60},
 {id:"grid",name:"Grid",kind:"grid",rows:2,columns:2,gap:0,priority:60},
 {id:"priority",name:"Priority Grid",kind:"priority",rows:1,columns:3,gap:0,priority:60},
];
/** Six common Windows 11 Snap patterns, represented as KUtilities zones. */
export const windowsSnapPresets:Layout[]=[
 {id:"snap-halves",name:"2 คอลัมน์เท่ากัน",kind:"columns",rows:1,columns:2,gap:0,priority:50},
 {id:"snap-wide-left",name:"2 โซน · ซ้ายกว้าง",kind:"wide_left",rows:1,columns:2,gap:0,priority:67},
 {id:"snap-thirds",name:"3 คอลัมน์เท่ากัน",kind:"columns",rows:1,columns:3,gap:0,priority:50},
 {id:"snap-main-left",name:"ซ้ายใหญ่ · ขวา 2 โซน",kind:"main_left",rows:2,columns:2,gap:0,priority:50},
 {id:"snap-quarters",name:"4 โซนเท่ากัน",kind:"grid",rows:2,columns:2,gap:0,priority:50},
 {id:"snap-center",name:"3 โซน · กลางกว้าง",kind:"priority",rows:1,columns:3,gap:0,priority:50},
];
/** Mirrored and portrait-friendly variants beyond the six common patterns. */
export const extraSnapPresets:Layout[]=[
 {id:"snap-wide-right",name:"2 โซน · ขวากว้าง",kind:"wide_right",rows:1,columns:2,gap:0,priority:67},
 {id:"snap-main-right",name:"ขวาใหญ่ · ซ้าย 2 โซน",kind:"main_right",rows:2,columns:2,gap:0,priority:50},
 {id:"snap-two-rows",name:"2 แถวเท่ากัน",kind:"rows",rows:2,columns:1,gap:0,priority:50},
 {id:"snap-three-rows",name:"3 แถวเท่ากัน",kind:"rows",rows:3,columns:1,gap:0,priority:50},
 {id:"snap-main-top",name:"บนใหญ่ · ล่าง 2 โซน",kind:"main_top",rows:2,columns:2,gap:0,priority:50},
 {id:"snap-main-bottom",name:"ล่างใหญ่ · บน 2 โซน",kind:"main_bottom",rows:2,columns:2,gap:0,priority:50},
];
export function generate(layout:Layout):Zone[]{
 const cells=(rows:number,columns:number)=>Array.from({length:rows*columns},(_,i)=>{const col=i%columns,row=Math.floor(i/columns),x=Math.round(col*10000/columns),right=Math.round((col+1)*10000/columns),y=Math.round(row*10000/rows),bottom=Math.round((row+1)*10000/rows);return{x,y,width:right-x,height:bottom-y}});
 const main=layout.priority*100,other=10000-main;
 switch(layout.kind){
  case "none":return [];
  case "focus":return [0,1,2].map(i=>({x:700+i*900,y:700+i*800,width:6800,height:7000}));
  case "columns":return cells(1,layout.columns);
  case "rows":return cells(layout.rows,1);
  case "grid":case "custom":return cells(layout.rows,layout.columns);
  case "priority":{const side=Math.floor(other/2);return [{x:0,y:0,width:side,height:10000},{x:side,y:0,width:main,height:10000},{x:side+main,y:0,width:10000-side-main,height:10000}]}
  case "wide_left":return [{x:0,y:0,width:main,height:10000},{x:main,y:0,width:other,height:10000}];
  case "wide_right":return [{x:0,y:0,width:other,height:10000},{x:other,y:0,width:main,height:10000}];
  case "main_left":return [{x:0,y:0,width:main,height:10000},{x:main,y:0,width:other,height:5000},{x:main,y:5000,width:other,height:5000}];
  case "main_right":return [{x:0,y:0,width:other,height:5000},{x:0,y:5000,width:other,height:5000},{x:other,y:0,width:main,height:10000}];
  case "main_top":return [{x:0,y:0,width:10000,height:main},{x:0,y:main,width:5000,height:other},{x:5000,y:main,width:5000,height:other}];
  case "main_bottom":return [{x:0,y:0,width:5000,height:other},{x:5000,y:0,width:5000,height:other},{x:0,y:other,width:10000,height:main}];
 }
}

/** Keep the first equivalent preset, while retaining aliases for saved selections. */
export function uniquePresetLayouts(presets:Layout[]):{layouts:Layout[];canonicalIds:Record<string,string>} {
 const layouts:Layout[]=[];const canonicalIds:Record<string,string>={};const seen=new Map<string,string>();
 for(const preset of presets){
  const zones=generate(preset).map(zone=>[zone.x,zone.y,zone.width,zone.height].join(",")).sort();
  const signature=JSON.stringify([preset.kind,preset.gap,zones]);
  const canonical=seen.get(signature);
  canonicalIds[preset.id]=canonical??preset.id;
  if(!canonical){seen.set(signature,preset.id);layouts.push(preset)}
 }
 return {layouts,canonicalIds};
}
