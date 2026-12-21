import type { Provider } from "./assistant-settings";
export type CloudProvider=Exclude<Provider,"ollama">;
export type ModelEntry={id:string;name:string};
export type CatalogState={provider:CloudProvider;status:"idle"|"loading"|"ready"|"error";items:ModelEntry[];error:string};
type FetchCatalog=(provider:CloudProvider,key:string)=>Promise<ModelEntry[]>;

/** Debounce edits and discard responses belonging to a previous key or provider. */
export class CatalogLoader {
 private revision=0;
 private timer:ReturnType<typeof setTimeout>|undefined;
 private readonly fetchCatalog:FetchCatalog;
 private readonly update:(state:CatalogState)=>void;
 private readonly delay:number;
 constructor(fetchCatalog:FetchCatalog,update:(state:CatalogState)=>void,delay=800){this.fetchCatalog=fetchCatalog;this.update=update;this.delay=delay}
 schedule(provider:CloudProvider,key:string){
  const revision=++this.revision;if(this.timer)clearTimeout(this.timer);
  const clean=key.trim();if(!clean){this.update({provider,status:"idle",items:[],error:""});return}
  this.update({provider,status:"loading",items:[],error:""});
  this.timer=setTimeout(()=>{void this.fetchCatalog(provider,clean).then(items=>{if(revision===this.revision)this.update({provider,status:"ready",items,error:""})}).catch(error=>{if(revision===this.revision)this.update({provider,status:"error",items:[],error:String(error)})})},this.delay);
 }
 dispose(){this.revision++;if(this.timer)clearTimeout(this.timer)}
}
