export type Provider="ollama"|"openai"|"gemini"|"openrouter";
export type Settings={provider:Provider;models:Record<Provider,string>};
export const defaultSettings=():Settings=>({provider:"ollama",models:{ollama:"",openai:"",gemini:"",openrouter:""}});
/** Only non-secret settings are persisted; ignore extra or malformed properties. */
export function readSettings(raw:string|null):Settings {
 const fallback=defaultSettings();if(!raw)return fallback;
 try{const value=JSON.parse(raw);if(!value||typeof value!=="object")return fallback;
  const ids:Provider[]=["ollama","openai","gemini","openrouter"];
  if(ids.includes(value.provider))fallback.provider=value.provider;
  for(const id of ids){const model=value.models?.[id];if(typeof model==="string"&&model.length<=200&&!/[\u0000-\u001f\u007f]/.test(model))fallback.models[id]=model}
 }catch{}return fallback;
}
export function serializeSettings(settings:Settings){const {ollama,openai,gemini,openrouter}=settings.models;return JSON.stringify({provider:settings.provider,models:{ollama,openai,gemini,openrouter}})}
