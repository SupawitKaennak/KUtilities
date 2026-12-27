export type StartupClock={
  frame:(callback:()=>void)=>number;
  cancelFrame:(id:number)=>void;
  timer:(callback:()=>void,delay:number)=>number;
  cancelTimer:(id:number)=>void;
};

/** React has committed the home screen. Prefer a painted frame, but do not
 * depend on animation frames firing while the native window is hidden. */
export function scheduleStartupReveal(clock:StartupClock,reveal:()=>void):()=>void{
  let active=true,first:number|undefined,second:number|undefined,timer:number|undefined;
  const cancel=()=>{if(first!==undefined)clock.cancelFrame(first);if(second!==undefined)clock.cancelFrame(second);if(timer!==undefined)clock.cancelTimer(timer)};
  const finish=()=>{if(!active)return;active=false;cancel();reveal()};
  timer=clock.timer(finish,100);
  first=clock.frame(()=>{second=clock.frame(finish)});
  return ()=>{active=false;cancel()};
}
