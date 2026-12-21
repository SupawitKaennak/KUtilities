/** Coordinates navigation and rejects calls from a tool that has been closed. */
export class ToolGate {
 private closing=false;
 private generation=0;
 private pending=new Set<Promise<unknown>>();
 current():number {return this.generation;}
 startSession():void {if(this.closing)throw new Error("กำลังปิดเครื่องมือ");this.generation++;}
 begin():boolean {if(this.closing)return false;this.closing=true;return true;}
 track<T>(start:()=>Promise<T>,session=this.generation):Promise<T> {
  if(this.closing||session!==this.generation)return Promise.reject(new Error("เครื่องมือนี้ไม่ได้เปิดอยู่"));
  const operation=Promise.resolve().then(()=>{
   if(this.closing||session!==this.generation)throw new Error("เครื่องมือนี้ไม่ได้เปิดอยู่");
   return start();
  });
  this.pending.add(operation);
  void operation.then(()=>this.pending.delete(operation),()=>this.pending.delete(operation));
  return operation;
 }
 async settle():Promise<void> {while(this.pending.size)await Promise.allSettled([...this.pending]);}
 end(invalidate=false):void {if(invalidate)this.generation++;this.closing=false;}
}
export const toolGate=new ToolGate();
