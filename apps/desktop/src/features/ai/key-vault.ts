export type KeyProvider="openai"|"gemini"|"openrouter";
type Call=<T>(command:string,args:Record<string,unknown>)=>Promise<T>;
export class KeyVault {
 private readonly revisions:Record<KeyProvider,number>={openai:0,gemini:0,openrouter:0};
 private readonly writes:Partial<Record<KeyProvider,Promise<void>>>={};
 private readonly call:Call;
 constructor(call:Call){this.call=call}
 async load(provider:KeyProvider):Promise<string|null|undefined>{const revision=this.revisions[provider];const value=await this.call<string|null>("ai_key_load",{provider});return revision===this.revisions[provider]?value:undefined}
 save(provider:KeyProvider,key:string):Promise<void>{
  const revision=++this.revisions[provider];
  const job=(this.writes[provider]??Promise.resolve()).catch(()=>{}).then(async()=>{if(revision===this.revisions[provider])await this.call("ai_key_save",{provider,key})});
  this.writes[provider]=job;return job;
 }
 async flush(){await Promise.all(Object.values(this.writes))}
}
