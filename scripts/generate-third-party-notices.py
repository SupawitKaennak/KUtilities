from pathlib import Path
import json, tomllib, subprocess
root=Path(__file__).resolve().parent.parent
lock=tomllib.loads((root/'Cargo.lock').read_text(encoding='utf-8'))
registry=Path.home()/'.cargo'/'registry'/'src'/'index.crates.io-1949cf8c6b5b557f'
lines=['# Dependency license inventory','', 'Generated from Cargo.lock and apps/desktop/package-lock.json. This includes build-time and platform-specific dependencies; consult upstream packages for full license and copyright notices. A missing value is marked “see upstream”.','', '## Rust / Cargo','', '| Package | Version | License expression | Upstream |','| --- | --- | --- | --- |']
for pkg in sorted(lock['package'],key=lambda p:(p['name'].lower(),p['version'])):
 if not pkg.get('source','').startswith('registry+'): continue
 name,ver=pkg['name'],pkg['version'];file=registry/(name+'-'+ver)/'Cargo.toml';license='see upstream'
 if file.exists():
  try: license=tomllib.loads(file.read_text(encoding='utf-8'))['package'].get('license') or 'see upstream'
  except (OSError,ValueError,KeyError): pass
 lines.append(f'| {name} | {ver} | {license} | https://crates.io/crates/{name}/{ver} |')
lines+=['','## JavaScript / npm','','| Package | Version | License expression | Upstream |','| --- | --- | --- | --- |']
pack=json.loads((root/'apps/desktop/package-lock.json').read_text(encoding='utf-8'));seen=set()
for path,meta in sorted(pack.get('packages',{}).items()):
 if not path or 'node_modules/' not in path:continue
 name=path.rsplit('node_modules/',1)[-1];ver=meta.get('version','');key=(name,ver)
 if key in seen:continue
 seen.add(key);license=meta.get('license') or 'see upstream'
 if not isinstance(license,str):license='see upstream'
 lines.append(f'| {name} | {ver} | {license} | https://www.npmjs.com/package/{name}/v/{ver} |')
runtime=root/'target/release/models/sdxl-inpaint/runtime/Scripts/python.exe'
if runtime.is_file():
 try:
  code="import json,importlib.metadata as m;print(json.dumps(sorted([[d.metadata.get('Name',''),d.version,d.metadata.get('License-Expression') or d.metadata.get('License') or 'see upstream'] for d in m.distributions()])))"
  packages=json.loads(subprocess.check_output([str(runtime),'-c',code],text=True,encoding='utf-8'))
  lines+=['','## SDXL Python runtime (installed snapshot)','','Versions may vary when users install or update the runtime. Consult each installed distribution for complete license and notice texts.','','| Package | Version | License metadata | Upstream |','| --- | --- | --- | --- |']
  for name,ver,license in packages:
   license=' '.join(str(license).split());license=(license[:160]+'…') if len(license)>160 else license;license=license.replace('|','/');
   lines.append(f'| {name} | {ver} | {license} | https://pypi.org/project/{name}/{ver}/ |')
 except (OSError,subprocess.SubprocessError,ValueError): pass
(root/'THIRD_PARTY_DEPENDENCIES.md').write_text('\n'.join(lines)+'\n',encoding='utf-8')
print(f'Generated inventory with {len(lock["package"])} Cargo lock entries and {len(seen)} npm packages.')
