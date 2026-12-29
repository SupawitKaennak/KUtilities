"""Prevent reusable tool crates from depending directly on other tool crates."""
from pathlib import Path
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
SHARED = {"kutilities-core", "kutilities-platform-windows"}
DEP_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")


def dependencies(manifest):
    for name in DEP_TABLES:
        yield from manifest.get(name, {}).items()
    for target in manifest.get("target", {}).values():
        for name in DEP_TABLES:
            yield from target.get(name, {}).items()


def check(root):
    violations = []
    for path in sorted((root / "crates").glob("*/Cargo.toml")):
        manifest = tomllib.loads(path.read_text(encoding="utf-8"))
        crate = manifest["package"]["name"]
        for alias, spec in dependencies(manifest):
            package = spec.get("package", alias) if isinstance(spec, dict) else alias
            if package.startswith("kutilities-") and package not in SHARED:
                violations.append(f"{crate} -> {package}")
    return violations


if __name__ == "__main__":
    violations = check(ROOT)
    for violation in violations:
        print(violation, file=sys.stderr)
    if violations:
        sys.exit(1)
    print("Rust tool crates depend only on shared workspace crates.")
