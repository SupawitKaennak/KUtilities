import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const input = join(root, "assets", "app-icon.png");
const output = join(root, "src-tauri", "icons");
const cli = join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");
const temporary = mkdtempSync(join(tmpdir(), "kutilities-icons-"));
try {
  execFileSync(process.execPath, [cli, "icon", input, "--output", temporary], { cwd: root, stdio: "inherit" });
  for (const name of ["icon.ico", "icon.png"]) {
    const source = join(temporary, name);
    const destination = join(output, name);
    if (!existsSync(destination) || !readFileSync(source).equals(readFileSync(destination))) {
      copyFileSync(source, destination);
    }
  }
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
