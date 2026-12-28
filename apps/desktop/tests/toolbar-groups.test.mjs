import test from "node:test";
import assert from "node:assert/strict";
import { isToolbarGroup, isToolbarSelection, toolbarGroups } from "../src/app/toolbar-groups.ts";

test("submenu sections open only their matching group",()=>{
  assert.deepEqual(toolbarGroups.files.map(item=>item.id),["disk","clean","recovery"]);
  assert.deepEqual(toolbarGroups.network.map(item=>item.id),["diagnostics","firewall"]);
  assert.deepEqual(toolbarGroups.macro.map(item=>item.id),["keyboard","mouse","auto-clicker"]);
  assert.deepEqual(toolbarGroups.ocr.map(item=>item.id),["ocr-image","ocr-overlay"]);
  assert.equal(isToolbarGroup("files"),true);
  assert.equal(isToolbarGroup("toString"),false);
  assert.equal(isToolbarSelection("files","firewall"),false);
  assert.equal(isToolbarSelection("network","firewall"),true);
  assert.equal(isToolbarSelection("ocr","ocr-overlay"),true);
  assert.equal(isToolbarSelection("files","ocr-overlay"),false);
});
