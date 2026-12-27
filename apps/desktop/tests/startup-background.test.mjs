import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

test("startup is opaque while the main window can support a transparent wheel",async()=>{
  const config=JSON.parse(await readFile(new URL("../src-tauri/tauri.conf.json",import.meta.url),"utf8"));
  const window=config.app.windows[0];
  assert.equal(window.visible,false);
  assert.equal(window.transparent,true);
  assert.match(window.backgroundColor,/^#[0-9a-f]{6}(?:ff)?$/i);
});
