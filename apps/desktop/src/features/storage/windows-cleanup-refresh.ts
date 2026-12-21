export const AUTO_REFRESH_MS=30_000;
export type RefreshConditions={active:boolean;enabled:boolean;busy:boolean;running:boolean;selectedCount:number;stage:string|undefined};
export function shouldAutoRefresh(c:RefreshConditions):boolean {
 return c.active&&c.enabled&&!c.busy&&!c.running&&c.selectedCount===0&&(c.stage==="ready"||c.stage==="finished");
}
