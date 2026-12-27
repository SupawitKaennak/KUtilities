import { invoke, isTauri } from "@tauri-apps/api/core";
export type AiProvider="openai"|"gemini"|"groq"|"openrouter"|"custom"|"ollama";
export type Provider="google"|AiProvider;
export type KeyProvider=Exclude<AiProvider,"ollama">;
export type TranslationConfig={provider:Provider;models:Record<AiProvider,string>;baseUrl:string};
const storageKey="kutilities-ocr-translation";
const providers:Provider[]=["google","openai","gemini","groq","openrouter","custom","ollama"];
const keyProviders:KeyProvider[]=["openai","gemini","groq","openrouter","custom"];
export const defaultConfig=():TranslationConfig=>({provider:"google",models:{openai:"",gemini:"",groq:"",openrouter:"",custom:"",ollama:""},baseUrl:"http://127.0.0.1:11434/v1"});
export function readTranslationConfig():TranslationConfig{
 const initial=defaultConfig();try{const raw=JSON.parse(localStorage.getItem(storageKey)??"null");if(!raw||typeof raw!=="object")return initial;if(providers.includes(raw.provider))initial.provider=raw.provider;for(const key of Object.keys(initial.models) as AiProvider[]){if(typeof raw.models?.[key]==="string"&&raw.models[key].length<=200)initial.models[key]=raw.models[key]}if(typeof raw.baseUrl==="string"&&raw.baseUrl.length<=2048)initial.baseUrl=raw.baseUrl}catch{}return initial;
}
export function saveTranslationConfig(config:TranslationConfig){try{let baseUrl="";try{const url=new URL(config.baseUrl);if(!url.username&&!url.password&&!url.search&&!url.hash)baseUrl=config.baseUrl}catch{}localStorage.setItem(storageKey,JSON.stringify({provider:config.provider,models:config.models,baseUrl}))}catch{}}
type Keys=Record<KeyProvider,string>;
type KeyState={keys:Keys;errors:Partial<Record<KeyProvider,string>>};
let state:KeyState={keys:{openai:"",gemini:"",groq:"",openrouter:"",custom:""},errors:{}};
const listeners=new Set<()=>void>(),revisions:Record<KeyProvider,number>={openai:0,gemini:0,groq:0,openrouter:0,custom:0};
const loads:Partial<Record<KeyProvider,Promise<void>>>={},writes:Partial<Record<KeyProvider,Promise<void>>>={};
const update=(next:KeyState)=>{state=next;listeners.forEach(fn=>fn())};
export const keySnapshot=()=>state;
export const subscribeKeys=(fn:()=>void)=>{listeners.add(fn);return()=>listeners.delete(fn)};
export function loadTranslationKey(provider:KeyProvider){if(!keyProviders.includes(provider)||!isTauri())return Promise.resolve();return loads[provider]??=(async()=>{const revision=revisions[provider];try{const key=await invoke<string|null>("ai_key_load",{provider:`ocr_${provider}`});if(revision===revisions[provider]&&key!==null)update({...state,keys:{...state.keys,[provider]:key}})}catch(e){update({...state,errors:{...state.errors,[provider]:String(e)}})}})()}
export function setTranslationKey(provider:KeyProvider,key:string){
 const revision=++revisions[provider];update({...state,keys:{...state.keys,[provider]:key}});if(!isTauri())return;
 const job=(writes[provider]??Promise.resolve()).catch(()=>{}).then(async()=>{if(revision===revisions[provider])await invoke("ai_key_save",{provider:`ocr_${provider}`,key})});
 writes[provider]=job;void job.then(()=>{if(revision===revisions[provider])update({...state,errors:{...state.errors,[provider]:""}})}).catch(error=>{if(revision===revisions[provider])update({...state,errors:{...state.errors,[provider]:String(error)}})});
}
export async function flushTranslationKeys(){await Promise.all(Object.values(writes))}
