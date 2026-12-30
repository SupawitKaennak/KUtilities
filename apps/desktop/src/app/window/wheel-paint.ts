export type ViewportSize={width:number;height:number};

/** Let the hidden WebView commit a frame before moving or showing it. */
export function waitForWheelPaint():Promise<void>{
 return new Promise(resolve=>{
  let first=0,second=0,done=false;
  const finish=()=>{if(done)return;done=true;window.clearTimeout(timer);window.cancelAnimationFrame(first);window.cancelAnimationFrame(second);resolve()};
  const timer=window.setTimeout(finish,200);
  first=window.requestAnimationFrame(()=>{second=window.requestAnimationFrame(finish)});
 });
}

/** Windows may resize the WebView after the native window has already moved. */
export async function waitForWheelViewport(previous:ViewportSize):Promise<void>{
 const changed=()=>window.innerWidth!==previous.width||window.innerHeight!==previous.height;
 if(!changed())await new Promise<void>(resolve=>{
  let done=false;
  const finish=()=>{if(done)return;done=true;window.clearTimeout(timer);window.removeEventListener("resize",onResize);resolve()};
  const onResize=()=>{if(changed())finish()};
  const timer=window.setTimeout(finish,300);
  window.addEventListener("resize",onResize);
  onResize();
 });
 await waitForWheelPaint();
}
