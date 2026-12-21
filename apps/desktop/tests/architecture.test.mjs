import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import ts from "typescript";

const sourceRoot = path.resolve("src");

function filesIn(folder) {
  return fs.readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const target = path.join(folder, entry.name);
    return entry.isDirectory() ? filesIn(target) : /\.tsx?$/.test(entry.name) ? [target] : [];
  });
}

test("shared code and features do not depend directly on other features", () => {
  const violations = [];
  for (const file of filesIn(sourceRoot)) {
    const relative = path.relative(sourceRoot, file).replaceAll("\\", "/");
    const owner = relative.match(/^features\/([^/]+)\//)?.[1];
    const isShared = relative.startsWith("shared/");
    if (!owner && !isShared) continue;
    const source = ts.createSourceFile(file, fs.readFileSync(file, "utf8"), ts.ScriptTarget.Latest, true);
    for (const statement of source.statements) {
      if (!(ts.isImportDeclaration(statement) || ts.isExportDeclaration(statement)) || !statement.moduleSpecifier || !ts.isStringLiteral(statement.moduleSpecifier)) continue;
      const specifier = statement.moduleSpecifier.text;
      if (!specifier.startsWith(".")) continue;
      const target = path.relative(sourceRoot, path.resolve(path.dirname(file), specifier)).replaceAll("\\", "/");
      const importedFeature = target.match(/^features\/([^/]+)\//)?.[1];
      if (importedFeature && (isShared || owner !== importedFeature)) violations.push(`${relative} -> ${target}`);
    }
  }
  assert.deepEqual(violations, []);
});
