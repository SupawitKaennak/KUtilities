import test from "node:test";
import assert from "node:assert/strict";
import {AUTO_REFRESH_MS,shouldAutoRefresh} from "../src/features/storage/windows-cleanup-refresh.ts";
const idle={active:true,enabled:true,busy:false,running:false,selectedCount:0,stage:"ready"};
test("refreshes only while the Windows cleanup tab is active and idle",()=>{
 assert.equal(AUTO_REFRESH_MS,30000);assert.equal(shouldAutoRefresh(idle),true);assert.equal(shouldAutoRefresh({...idle,stage:"finished"}),true);
 for(const patch of [{active:false},{enabled:false},{busy:true},{running:true},{selectedCount:1},{stage:"cancelled"},{stage:"refreshing"},{stage:undefined}])assert.equal(shouldAutoRefresh({...idle,...patch}),false,JSON.stringify(patch));
});
