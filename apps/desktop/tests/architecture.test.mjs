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

test("features and shared code respect the application and feature boundaries", () => {
  const violations = [];
  for (const file of filesIn(sourceRoot)) {
    const relative = path.relative(sourceRoot, file).replaceAll("\\", "/");
    const owner = relative.match(/^features\/([^/]+)\//)?.[1];
    const isShared = relative.startsWith("shared/");
    if (!owner && !isShared) continue;
    const source = ts.createSourceFile(file, fs.readFileSync(file, "utf8"), ts.ScriptTarget.Latest, true);
    const checkSpecifier = (specifier) => {
      if (!specifier.startsWith(".")) return;
      const target = path.relative(sourceRoot, path.resolve(path.dirname(file), specifier)).replaceAll("\\", "/");
      const importedFeature = target.match(/^features\/([^/]+)\//)?.[1];
      if (importedFeature && (isShared || owner !== importedFeature)) violations.push(`${relative} -> ${target}`);
      if (target.startsWith("app/")) violations.push(`${relative} -> ${target}`);
    };
    const visit = (node) => {
      if ((ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) && node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) checkSpecifier(node.moduleSpecifier.text);
      if (ts.isCallExpression(node) && (node.expression.kind === ts.SyntaxKind.ImportKeyword || (ts.isIdentifier(node.expression) && node.expression.text === "require")) && node.arguments.length === 1 && ts.isStringLiteral(node.arguments[0])) checkSpecifier(node.arguments[0].text);
      ts.forEachChild(node, visit);
    };
    visit(source);
  }
  assert.deepEqual(violations, []);
});
