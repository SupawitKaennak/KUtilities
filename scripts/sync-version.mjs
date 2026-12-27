import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, appendFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

// Cargo reports the resolved version, including versions inherited from
// [workspace.package], without maintaining a second TOML parser here.
export function lockNeedsWorkspaceUpdate(lockText, workspacePackages) {
  const locked = new Map();
  for (const section of lockText.split(/^\[\[package\]\]\s*$/m).slice(1)) {
    const name = section.match(/^name\s*=\s*"([^"]+)"\s*$/m)?.[1];
    const version = section.match(/^version\s*=\s*"([^"]+)"\s*$/m)?.[1];
    // Workspace members are local packages and never have a registry source.
    if (name && version && !/^source\s*=/m.test(section)) locked.set(name, version);
  }
  return workspacePackages.some(pkg => locked.get(pkg.name) !== pkg.version);
}

export function syncJsonVersions(projectRoot, version) {
  const files = [
    ["apps/desktop/package.json", value => { value.version = version; }],
    ["apps/desktop/package-lock.json", value => {
      if (!value.packages?.[""]) throw new Error("Invalid desktop package-lock.json");
      value.version = version;
      value.packages[""].version = version;
    }],
    ["apps/desktop/src-tauri/tauri.conf.json", value => { value.version = version; }],
  ];
  for (const [file, update] of files) {
    const path = join(projectRoot, file);
    const original = readFileSync(path, "utf8");
    const value = JSON.parse(original);
    const before = JSON.stringify(value);
    update(value);
    if (JSON.stringify(value) !== before) writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
  }
}

function main() {
  const cargo = process.platform === "win32" ? "cargo.exe" : "cargo";
  const output = execFileSync(cargo, ["metadata", "--no-deps", "--offline", "--format-version", "1"], { cwd: root, encoding: "utf8" });
  const metadata = JSON.parse(output);
  const members = metadata.packages.filter(pkg => metadata.workspace_members.includes(pkg.id));
  const desktop = members.find(pkg => pkg.name === "kutilities-desktop");
  if (!desktop) throw new Error("The desktop package is not a Cargo workspace member");
  if (lockNeedsWorkspaceUpdate(readFileSync(join(root, "Cargo.lock"), "utf8"), members)) {
    // Preserve third-party resolutions whenever possible; Cargo updates only
    // workspace packages and dependencies required by their manifest changes.
    const args = ["update", "--workspace"];
    if (process.argv.includes("--offline")) args.push("--offline");
    execFileSync(cargo, args, { cwd: root, stdio: "inherit" });
  }
  syncJsonVersions(root, desktop.version);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `version=${desktop.version}\n`);
  console.log(`KUtilities version: ${desktop.version}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
