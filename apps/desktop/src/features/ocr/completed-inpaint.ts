import type { TextBlock } from "./types";
export type CompletedInpaint={source:string;cleaned:string;blocks:TextBlock[]};
let completed:CompletedInpaint|null=null;
export function saveCompletedInpaint(value:CompletedInpaint){completed=value;window.dispatchEvent(new Event("kutilities-sdxl-complete"));}
export function peekCompletedInpaint(){return completed;}
export function takeCompletedInpaint(){const value=completed;completed=null;return value;}
