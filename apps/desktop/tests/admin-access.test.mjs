import {test} from "node:test";
import {strict as assert} from "node:assert";
import {readFileSync} from "node:fs";

test("normal startup is available without an app-wide administrator gate",()=>{
 const rust=readFileSync("src-tauri/src/main.rs","utf8");
 const shell=readFileSync("src/main.tsx","utf8");
 assert.ok(rust.includes("application::builder()"));
 assert.ok(!rust.includes("restricted_builder"));
 assert.ok(!shell.includes("app_privilege_status"));
 assert.ok(shell.includes("<MainApplication/>"));
});
