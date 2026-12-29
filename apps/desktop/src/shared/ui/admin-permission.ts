/** Classify explicit Windows permission failures only for user-initiated operations. */
export function isPrivilegeError(error:unknown):boolean {
 const text=String(error);
 return /administrator privileges are required|run kutilities as administrator|access is denied|access denied|os error 5\b|0x80070005|0x80070522/i.test(text);
}
export function isFirewallApprovalFailure(error:unknown):boolean {
 return /firewall action failed or administrator approval was cancelled/i.test(String(error));
}
