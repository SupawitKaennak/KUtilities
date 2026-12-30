"""Generate the Cargo/npm license inventory; Python runtime inspection is opt-in."""
from pathlib import Path
import argparse
import json
import os
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUTPUT = ROOT / 'THIRD_PARTY_DEPENDENCIES.md'


def previous_rust_licenses(path):
    known = {}
    if not path.is_file():
        return known
    section = False
    for line in path.read_text(encoding='utf-8').splitlines():
        if line.startswith('## '):
            section = line == '## Rust / Cargo'
        elif section and line.startswith('| '):
            cells = [cell.strip() for cell in line.strip('|').split('|')]
            if len(cells) == 4 and cells[0] not in ('Package', '---') and cells[2] != 'see upstream':
                known[(cells[0], cells[1])] = cells[2]
    return known


def rust_license(name, version, registries, known):
    for registry in registries:
        manifest = registry / f'{name}-{version}' / 'Cargo.toml'
        try:
            value = tomllib.loads(manifest.read_text(encoding='utf-8'))['package'].get('license')
            if isinstance(value, str) and value:
                return value
        except (OSError, ValueError, KeyError):
            pass
    return known.get((name, version), 'see upstream')


def generate(output, python_runtime=None):
    lock = tomllib.loads((ROOT / 'Cargo.lock').read_text(encoding='utf-8'))
    cargo_home = Path(os.environ.get('CARGO_HOME') or (Path.home() / '.cargo'))
    source_root = cargo_home / 'registry' / 'src'
    registries = sorted(path for path in source_root.glob('*') if path.is_dir())
    known = previous_rust_licenses(DEFAULT_OUTPUT)
    lines = ['# Dependency license inventory', '',
             'Generated from Cargo.lock and apps/desktop/package-lock.json. This includes build-time and platform-specific dependencies; consult upstream packages for full license and copyright notices. A missing value is marked “see upstream”.',
             '', '## Rust / Cargo', '', '| Package | Version | License expression | Upstream |', '| --- | --- | --- | --- |']
    for pkg in sorted(lock['package'], key=lambda p: (p['name'].lower(), p['version'])):
        if not pkg.get('source', '').startswith('registry+'):
            continue
        name, version = pkg['name'], pkg['version']
        license_name = rust_license(name, version, registries, known).replace('|', '/')
        lines.append(f'| {name} | {version} | {license_name} | https://crates.io/crates/{name}/{version} |')
    lines += ['', '## JavaScript / npm', '', '| Package | Version | License expression | Upstream |', '| --- | --- | --- | --- |']
    lock = json.loads((ROOT / 'apps/desktop/package-lock.json').read_text(encoding='utf-8'))
    seen = set()
    for path, metadata in sorted(lock.get('packages', {}).items()):
        if 'node_modules/' not in path or 'version' not in metadata:
            continue
        name, version = path.rsplit('node_modules/', 1)[-1], metadata['version']
        if (name, version) in seen:
            continue
        seen.add((name, version))
        license_name = metadata.get('license') or 'see upstream'
        if not isinstance(license_name, str):
            license_name = 'see upstream'
        lines.append(f'| {name} | {version} | {license_name.replace("|", "/")} | https://www.npmjs.com/package/{name}/v/{version} |')
    lines += ['', '## Optional installed runtimes', '',
              'Python packages, downloaded models and separately installed applications are not part of either lockfile. Their installed versions and license texts must be inspected in the target installation. See [third-party notices](THIRD_PARTY_NOTICES.md).']
    if python_runtime:
        code = "import json,importlib.metadata as m;print(json.dumps(sorted([[d.metadata.get('Name',''),d.version,d.metadata.get('License-Expression') or d.metadata.get('License') or 'see upstream'] for d in m.distributions()])))"
        packages = json.loads(subprocess.check_output([str(python_runtime), '-c', code], text=True, encoding='utf-8'))
        lines += ['', '### Python runtime snapshot', '',
                  'This is a local snapshot, not a list of packages distributed with KUtilities.', '',
                  '| Package | Version | License metadata | Upstream |', '| --- | --- | --- | --- |']
        for name, version, license_name in packages:
            license_name = ' '.join(str(license_name).split())[:160].replace('|', '/')
            lines.append(f'| {name} | {version} | {license_name} | https://pypi.org/project/{name}/{version}/ |')
    output.write_text('\n'.join(lines) + '\n', encoding='utf-8')
    print(f'Generated {output} with {len(seen)} npm packages.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, help='Output path (defaults to THIRD_PARTY_DEPENDENCIES.md)')
    parser.add_argument('--python-runtime', type=Path, help='Inspect this installed Python interpreter')
    args = parser.parse_args()
    if args.python_runtime and not args.output:
        parser.error('--python-runtime requires --output so a local snapshot is not committed by accident')
    generate(args.output or DEFAULT_OUTPUT, args.python_runtime)


if __name__ == '__main__':
    main()
