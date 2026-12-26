import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
const read=path=>readFile(new URL(path,import.meta.url),"utf8");
test("workspace and desktop package versions stay aligned",async()=>{
  const cargo=await read("../../../Cargo.toml");
  const workspace=cargo.match(/\[workspace\.package\]([\s\S]*?)(?:\n\[|$)/)?.[1]??"";
  const version=workspace.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  assert.ok(version);
  assert.match(workspace,/^edition\s*=\s*"2024"/m);
  const pkg=JSON.parse(await read("../package.json"));
  const lock=JSON.parse(await read("../package-lock.json"));
  const tauri=JSON.parse(await read("../src-tauri/tauri.conf.json"));
  assert.equal(pkg.version,version);assert.equal(lock.version,version);
  assert.equal(lock.packages[""].version,version);assert.equal(tauri.version,version);
});
