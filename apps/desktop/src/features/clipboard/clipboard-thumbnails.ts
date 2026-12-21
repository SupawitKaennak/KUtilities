type Job={task:()=>Promise<void>;cancelled:boolean};
/** Limit simultaneous image decoding and allow invisible/closed cards to cancel pending work. */
export class ThumbnailQueue {
 private active=0;
 private readonly pending:Job[]=[];
 private readonly limit:number;
 constructor(limit:number){if(!Number.isInteger(limit)||limit<1)throw new Error("Invalid thumbnail limit");this.limit=limit}
 schedule(task:()=>Promise<void>):()=>void {
  const job:Job={task,cancelled:false};this.pending.push(job);this.pump();
  return()=>{job.cancelled=true};
 }
 private pump():void {
  while(this.active<this.limit&&this.pending.length){
   const job=this.pending.shift()!;if(job.cancelled)continue;this.active++;
   void Promise.resolve().then(()=>job.cancelled?undefined:job.task()).catch(()=>{}).finally(()=>{this.active--;this.pump()});
  }
 }
}
