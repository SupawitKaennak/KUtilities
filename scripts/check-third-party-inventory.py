"""Check that the committed inventory covers every locked Cargo/npm package.

This is a coverage check, not a license compliance or redistribution audit.
"""
from pathlib import Path
import argparse
import json
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
ANSI_CSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")


def locked_packages(root: Path):
    cargo = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
    rust = {(p["name"], p["version"]) for p in cargo["package"]
            if p.get("source", "").startswith("registry+")}
    lock = json.loads((root / "apps/desktop/package-lock.json").read_text(encoding="utf-8"))
    npm = {(path.rsplit("node_modules/", 1)[-1], meta["version"])
           for path, meta in lock["packages"].items()
           if "node_modules/" in path and "version" in meta}
    return {"Rust / Cargo": rust, "JavaScript / npm": npm}


def inventory(text: str):
    sections = {"Rust / Cargo": {}, "JavaScript / npm": {}}
    current = None
    for line in text.splitlines():
        if line.startswith("## "):
            current = line[3:] if line[3:] in sections else None
        elif current and line.startswith("| "):
            cells = [cell.strip() for cell in line.strip("|").split("|")]
            if len(cells) != 4 or cells[0] in {"Package", "---"}:
                continue
            key = (cells[0], cells[1])
            if key in sections[current]:
                raise ValueError(f"Duplicate inventory entry in {current}: {key}")
            sections[current][key] = (cells[2], cells[3])
    return sections


def check(root: Path):
    expected = locked_packages(root)
    actual = inventory((root / "THIRD_PARTY_DEPENDENCIES.md").read_text(encoding="utf-8"))
    problems = []
    unknown = 0
    for section, packages in expected.items():
        entries = actual[section]
        for package in sorted(packages - entries.keys()):
            problems.append(f"{section}: missing {package[0]} {package[1]}")
        for package in sorted(entries.keys() - packages):
            problems.append(f"{section}: no longer locked {package[0]} {package[1]}")
        for package, (license_name, upstream) in entries.items():
            if not license_name or not upstream.startswith("https://"):
                problems.append(f"{section}: incomplete metadata for {package[0]} {package[1]}")
            if license_name == "see upstream":
                unknown += 1
    return problems, unknown


def parse_cargo_tree(output: str):
    packages = {}
    for raw_line in output.splitlines():
        # Cargo may color its duplicate marker (*) when CARGO_TERM_COLOR=always.
        line = ANSI_CSI.sub("", raw_line)
        match = re.match(r'^([^ ]+) v([^ ]+).* \| (.*?)(?: \(\*\))?$', line)
        if match:
            packages[(match.group(1), match.group(2))] = match.group(3)
    return packages


def check_windows_graph(root: Path, tree_output: str):
    graph = parse_cargo_tree(tree_output)
    if not graph:
        return ["Cargo returned an empty or unreadable Windows dependency graph"]
    entries = inventory((root / "THIRD_PARTY_DEPENDENCIES.md").read_text(encoding="utf-8"))["Rust / Cargo"]
    problems = []
    for package, expected_license in graph.items():
        if package[0].startswith("kutilities-"):
            continue
        item = entries.get(package)
        if not item or item[0] == "see upstream":
            problems.append(f"Windows graph: missing license metadata for {package[0]} {package[1]}")
        elif not expected_license or expected_license == "<none>" or item[0] != expected_license:
            problems.append(f"Windows graph: license metadata differs for {package[0]} {package[1]}")
    return problems


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--windows-release", action="store_true", help="also check the cached Windows normal/build dependency graph")
    args = parser.parse_args()
    issues, unknown = check(ROOT)
    if args.windows_release:
        try:
            tree = subprocess.check_output(
                ["cargo", "tree", "--color", "never", "-p", "kutilities-desktop", "--target", "x86_64-pc-windows-msvc", "--locked", "--offline", "-e", "normal,build", "--prefix", "none", "--format", "{p} | {l}"],
                cwd=ROOT, text=True, encoding="utf-8")
            issues.extend(check_windows_graph(ROOT, tree))
        except (OSError, subprocess.CalledProcessError) as error:
            issues.append(f"Could not inspect Windows dependency graph: {error}")
    for issue in issues:
        print(issue, file=sys.stderr)
    if issues:
        sys.exit(1)
    scope = " and Windows graph metadata" if args.windows_release else ""
    print(f"Dependency inventory covers both lockfiles{scope}; {unknown} lockfile entries require upstream license review.")
