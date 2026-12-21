import type { TextBlock } from "./types";

/** One private image draft, kept only for this application session. */
export type OcrDraft = { blob:Blob; blocks:TextBlock[]; language:string; target:string; view:boolean };
let draft:OcrDraft|null=null;
export function getOcrDraft(){return draft}
export function setOcrDraft(value:OcrDraft){draft=value}
export function updateOcrDraft(patch:Partial<Omit<OcrDraft,"blob">>){if(draft)draft={...draft,...patch}}
export function clearOcrDraft(){draft=null}
