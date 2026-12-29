import { test } from "node:test";
import { strict as assert } from "node:assert";
import { isPrivilegeError, isFirewallApprovalFailure } from "../src/shared/ui/admin-permission.ts";

test("recognizes explicit Windows access and elevation errors",()=>{
 for(const message of ["Administrator privileges are required", "Run KUtilities as administrator to use Windows File Recovery", "Access is denied. (os error 5)", "Error 0x80070005", "Error 0x80070522"]) assert.equal(isPrivilegeError(message),true,message);
});
test("unrelated errors do not claim administrator rights are needed",()=>{
 for(const message of ["file not found", "connection timed out", "os error 50", "user cancelled", "process exited"]) assert.equal(isPrivilegeError(message),false,message);
});
test("firewall approval failure is distinct from other errors",()=>{
 assert.equal(isFirewallApprovalFailure("Firewall action failed or administrator approval was cancelled. Check permissions or group policy."),true);
 assert.equal(isFirewallApprovalFailure("Invalid program path"),false);
});
