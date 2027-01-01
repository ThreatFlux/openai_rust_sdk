# Repository Guidelines

## Project Structure & Module Organization
Core library code sits in `src/`. `src/lib.rs` exposes the public API, while `src/main.rs` hosts optional Batch example tooling. Example-specific Batch and YARA-X utilities live under `src/testing/` and share fixtures with `test_data/`. Integration coverage extends through `tests/`, with example usage in `examples/`. Benchmarks reside in `benches/`, a libFuzzer target in `fuzz/`; `docs/` holds the coverage matrix, configuration, migration and release guides, and `CHANGELOG.md` supplies the release notes.

## Build, Test & Development Commands
Use `cargo build` for quick checks and `cargo build --release` for optimized binaries. `cargo test --all-features` runs unit and integration suites. The optional Batch/YARA-X case study can be exercised with `cargo run --features yara -- run-tests`. Make targets orchestrate CI parity: `make ci` runs the docs and package contracts, format check, lint, tests, feature checks, docs, audit, and deny; `make all` adds coverage and a benchmark build; `make dev-setup` installs the tools they need. After a documentation change, run `python3 scripts/check_docs.py`. Coverage snapshots come from `cargo llvm-cov --workspace --html`.

## Coding Style & Naming Conventions
Code is auto-formatted with `cargo fmt`; run `cargo fmt --all` before committing. Favor four-space indentation, snake_case functions, SCREAMING_SNAKE_CASE constants, and PascalCase types. Keep modules small and re-export example-specific helpers through `src/testing/mod.rs`. Enforce lint cleanliness: `cargo clippy --all-targets --all-features -- -D warnings` and `cargo deny check` must pass. Follow `deny.toml` and `clippy.toml` guidance rather than ad-hoc overrides.

## Testing Guidelines
Unit tests sit near the code they exercise; integration flows belong in `tests/` with function names mirroring the feature under test (`test_batch_report_success_rate`). Add fixtures under `test_data/` or `tests/fixtures/` and reference them with relative paths. Provide coverage evidence via `cargo llvm-cov --html` when touching core APIs, and include regression cases for changes to Batch orchestration or the optional YARA-X example helpers.

## Commit & Pull Request Guidelines
Commit history uses Conventional Commit semantics (`fix:`, `refactor:`, `chore:`). Keep messages imperative and map to a single logical change. Pull requests should summarize scope, list validation commands (e.g., `make all` output), link relevant issues, and attach CLI output or screenshots when behavior changes. Document any new environment variables or data files and request review before merging.

## Environment & Security Notes
Set `OPENAI_API_KEY` locally; never check secrets into the repo. Validate new dependencies with `cargo audit` and `cargo deny`, and capture rationale in the PR if exceptions are needed. When working with YARA examples, avoid embedding real malware samples—use synthetic or redacted fixtures stored under `test_data/`.
