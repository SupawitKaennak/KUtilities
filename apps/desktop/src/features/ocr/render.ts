import type { TextBlock } from "./types";

function color(data: Uint8ClampedArray, width: number, height: number, x: number, y: number): [number,number,number] {
 const i=(Math.min(height-1,Math.max(0,Math.round(y)))*width+Math.min(width-1,Math.max(0,Math.round(x))))*4;
 return [data[i],data[i+1],data[i+2]];
}
const rgb=(c:number[])=>`rgb(${c.map(Math.round).join(",")})`;
/** Samples the nearby background and a high-contrast foreground. Results are estimates. */
export function sampleColors(image:ImageData, block:TextBlock):{background:string;foreground:string;border:string} {
 const {width,height,data:pixels}=image;
 const xs=block.quad.map(p=>p[0]), ys=block.quad.map(p=>p[1]);
 const x=Math.min(...xs),y=Math.min(...ys),w=Math.max(...xs)-x,h=Math.max(...ys)-y;
 const edge: number[][]=[];
 for(let n=0;n<12;n++){const k=(n+.5)/12;edge.push(color(pixels,width,height,x+k*w,y-3),color(pixels,width,height,x+k*w,y+h+3));}
 const background=[0,1,2].map(c=>edge.map(v=>v[c]).sort((a,b)=>a-b)[Math.floor(edge.length/2)]);
 let best=background,dist=0;
 for(let a=0;a<14;a++)for(let b=0;b<8;b++){
  const candidate=color(pixels,width,height,x+(a+.5)*w/14,y+(b+.5)*h/8);
  const d=candidate.reduce((sum,v,i)=>sum+(v-background[i])**2,0);if(d>dist){dist=d;best=candidate;}
 }
 return {background:rgb(background),foreground:rgb(best),border:(best[0]*.299+best[1]*.587+best[2]*.114)>140?"#000000":"#ffffff"};
}
export function renderImage(img:HTMLImageElement, blocks:TextBlock[], translated:boolean, cleaned?:HTMLImageElement|null, transparentOverlay=false):HTMLCanvasElement {
 const canvas=document.createElement("canvas");canvas.width=img.naturalWidth;canvas.height=img.naturalHeight;
 const ctx=canvas.getContext("2d",{willReadFrequently:true});if(!ctx)throw new Error("Canvas unavailable");ctx.drawImage(img,0,0);
 if(!translated)return canvas;
 // Sample all colors before drawing, so adjacent blocks do not contaminate each other.
 const pixels=ctx.getImageData(0,0,canvas.width,canvas.height);
 const styles=blocks.map(b=>sampleColors(pixels,b));
 if(transparentOverlay)ctx.clearRect(0,0,canvas.width,canvas.height);
 else if(cleaned)ctx.drawImage(cleaned,0,0,canvas.width,canvas.height);
 blocks.forEach((block,index)=>{
  if(!block.translation.trim())return;
  const [tl,tr,br,bl]=block.quad;
  const w=Math.max(1,Math.hypot(tr[0]-tl[0],tr[1]-tl[1]));
  const h=Math.max(1,(Math.hypot(bl[0]-tl[0],bl[1]-tl[1])+Math.hypot(br[0]-tr[0],br[1]-tr[1]))/2);
  const angle=Math.atan2(tr[1]-tl[1],tr[0]-tl[0]);
  const style=styles[index];ctx.save();ctx.translate(tl[0],tl[1]);ctx.rotate(angle);
  if(!cleaned){ctx.fillStyle=style.background;ctx.fillRect(-1,-1,w+2,h+2);}
  let size=Math.max(7,h*.8);ctx.font=`${size}px Tahoma, sans-serif`;
  const measured=ctx.measureText(block.translation).width;if(measured>w)size=Math.max(5,size*w/measured);
  ctx.font=`${size}px Tahoma, sans-serif`;ctx.textBaseline="middle";ctx.lineJoin="round";
  ctx.lineWidth=Math.max(.7,size*.055);ctx.strokeStyle=block.border||style.border;ctx.fillStyle=block.color||style.foreground;
  ctx.strokeText(block.translation,0,h/2,w);ctx.fillText(block.translation,0,h/2,w);ctx.restore();
 });return canvas;
}
