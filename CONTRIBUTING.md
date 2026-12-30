# Contributing / แนวทางพัฒนา

## Setup

Use Windows 10/11 x64, Rust stable with the MSVC toolchain, Visual C++ Build Tools, Windows SDK, WebView2 Runtime, Node.js 24 and Python 3.11 or later. Rust workspace packages use edition 2024. Install the frontend from `apps/desktop` with `npm ci`. Do not commit API keys, clipboard data, downloaded models, local runtimes, `target`, `dist` or `node_modules`.

## Before submitting

```powershell
# Repository root
python -m unittest discover -s scripts/tests
python scripts/check-third-party-inventory.py
python scripts/check-rust-boundaries.py
cargo test --workspace --locked
python scripts/check-third-party-inventory.py --windows-release

# Frontend
cd apps/desktop
npm test
npm run build
```

CI excludes the Credential Manager round-trip test to avoid altering the runner account. On a development machine, this test writes and deletes a dedicated test credential. Other integration tests may require optional local dependencies or fixtures and can skip their functional path when they are absent; inspect test output. Tests marked `ignored` require explicit setup and `--ignored`. Do not run cleanup, firewall, automation or recovery actions on real user data to verify a refactor; use isolated fixtures and Windows test accounts.

When changing IPC, update the frontend caller and both Rust/TypeScript contracts together. Keep feature dependencies within the boundaries in [architecture](docs/architecture.md). Preserve old JSON formats unless a migration and compatibility test are included. For background tasks, test start, completion, failure, cancellation, closing/reopening the panel and app exit. For native window, input, GPU, elevation or DPI changes, test on Windows in addition to automated tests.

## Dependencies and notices

Keep `Cargo.lock` and `apps/desktop/package-lock.json` synchronized with changes. After reviewing a dependency or version change, regenerate the inventory and check it:

```powershell
python scripts/generate-third-party-notices.py
python scripts/check-third-party-inventory.py
```

The generator reads available Cargo registry manifests, preserves previously recorded license expressions for matching versions and uses `see upstream` when metadata is unavailable. The checker verifies locked package coverage; `--windows-release` additionally compares license metadata against the cached Windows normal/build dependency graph after the Rust build. Neither check establishes license compatibility or proves that license and copyright texts required for distribution have been included. Review unresolved entries relevant to the actual release, transitive obligations and upstream notices before redistribution.

Python, AI models and programs installed later are not covered by the lockfiles. To audit an actual Python environment, create a separate local report (do not commit machine-specific data):

```powershell
python scripts/generate-third-party-notices.py --python-runtime path\to\python.exe --output local-runtime-inventory.md
```

Check [third-party notices](THIRD_PARTY_NOTICES.md) for sources and service terms; update them when adding a model, service or external installer. Gemini API has usage and age restrictions in [Google's current terms](https://ai.google.dev/gemini-api/terms); other providers and models have their own terms.

## Release and performance

Build with `npm run tauri build -- --no-bundle -- --locked` from `apps/desktop`, then run `./scripts/package-release.ps1` from the root. The script verifies the extracted x64 package and writes the ZIP to `target/release`; models and private data are not bundled. Do not overwrite an executable while it is running.

Measure before and after on representative hardware and data. Record workload, OS, build, elapsed time, CPU, memory and relevant disk/network activity; use synthetic or explicitly authorized data. Verify cancellation, resource limits and output correctness along with performance. A faster microbenchmark does not guarantee lower latency or memory use for every workload.
