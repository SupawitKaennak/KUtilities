import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { lockNeedsWorkspaceUpdate, syncJsonVersions } from "../../../scripts/sync-version.mjs";

test("syncs the desktop, lockfile and Tauri versions without changing dependency versions", async () => {
  const root = await mkdtemp(join(tmpdir(), "kutilities-version-test-"));
  try {
    const desktop = join(root, "apps/desktop");
    await mkdir(join(desktop, "src-tauri"), { recursive: true });
    await writeFile(join(desktop, "package.json"), JSON.stringify({ name: "app", version: "0.1.0", dependencies: { react: "1.0.0" } }));
    await writeFile(join(desktop, "package-lock.json"), JSON.stringify({ name: "app", version: "0.1.0", packages: { "": { version: "0.1.0" }, "node_modules/react": { version: "1.0.0" } } }));
    await writeFile(join(desktop, "src-tauri/tauri.conf.json"), JSON.stringify({ productName: "app", version: "0.1.0" }));
    syncJsonVersions(root, "0.1.2-alpha");
    const pkg = JSON.parse(await readFile(join(desktop, "package.json"), "utf8"));
    const lock = JSON.parse(await readFile(join(desktop, "package-lock.json"), "utf8"));
    const tauri = JSON.parse(await readFile(join(desktop, "src-tauri/tauri.conf.json"), "utf8"));
    assert.equal(pkg.version, "0.1.2-alpha");
    assert.equal(lock.version, "0.1.2-alpha");
    assert.equal(lock.packages[""].version, "0.1.2-alpha");
    assert.equal(tauri.version, "0.1.2-alpha");
    assert.equal(lock.packages["node_modules/react"].version, "1.0.0");
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("only workspace lock entries determine whether Cargo needs an update", () => {
  const lock = `version = 4\n[[package]]\nname = "app"\nversion = "0.1.1"\n\n[[package]]\nname = "app"\nversion = "9.0.0"\nsource = "registry+example"\n`;
  assert.equal(lockNeedsWorkspaceUpdate(lock, [{ name: "app", version: "0.1.1" }]), false);
  assert.equal(lockNeedsWorkspaceUpdate(lock, [{ name: "app", version: "0.1.2" }]), true);
  assert.equal(lockNeedsWorkspaceUpdate(lock, [{ name: "missing", version: "0.1.1" }]), true);
});
