# Agent guide

Replmux gives agents named, persistent Jupyter workspaces. Preserve state across
calls; use separate names for isolation and shared names for deliberate
collaboration.

## MCP server (Claude Code, Codex), cut to the chase

- It is the `replmux mcp` subcommand (stdio); code in `cli/src/mcp.rs`, entry `cli/src/main.rs`.
- Register once, then start a new session:
  - Claude Code: `claude mcp add --scope user replmux -- replmux mcp`; check `claude mcp get replmux`.
  - Codex: `codex mcp add replmux -- replmux mcp`; check `codex mcp get replmux` or `/mcp`.
- Worker Python is `python3` and needs `pyzmq`; to use another, add
  `--env REPLMUX_PYTHON=<venv>/bin/python` before the `--` (both CLIs).
- Tools: `repl-manage` (create, list, connect, delete) and `repl` (name + code). Create a named
  workspace, load data once, reuse it across calls, delete it at the end.
- A value shows only when the call is one bare expression; otherwise `print` it.
- Output is never truncated: slice or summarize big values.
- Never run an endless loop in the default worker: it cannot be interrupted, and it blocks every
  other call until you delete that workspace (state lost). Test record: `.tickets/rep-icbz.md`.

- Read [`SKILL.md`](SKILL.md) for usage.
- Rust CLI and protocol client: `cli/`
- Minimal Python worker: `cli/assets/python_minimal_kernel.py`
- Pi tools: `pi/extension/`
- Kernel matrix: `tests/jupyter-kernels/`
- Create a `tk` ticket before changing code.
- Do not run builds unless the user explicitly asks; keep changes focused and
  leave unrelated worktree changes alone.
- Test persistent state and failures, not only one-shot execution.
- Treat every kernel as unsandboxed arbitrary code.

## First-time setup

1. **Build the binary** — `scripts/release.sh` produces a `dist/` archive containing
   the `replmux` binary (or `cargo build --release` in `cli/`).
2. **Put `replmux` on PATH** — e.g. `~/.local/bin/`.
3. **Provision the runtime** — `replmux setup` (after the binary exists):
   creates a dedicated versioned venv under `~/.local/share/replmux/environments/`
   using Python's venv module, installs pinned pyzmq, and stages the worker.
   Requires Python with venv/pip support and package-index access. Use
   `--base-python <path>` to select Python or `--recreate` to repair into a new
   environment without modifying existing ones. No service is installed or
   started. Kernel commands work without a broker; `replmux serve` is optional.
   Deprecated `runtime` commands are HTTP metadata CRUD, not kernel execution.

## Build & CI scripts (`scripts/`)

- `release.sh` — release packaging: cleans `target/`, runs the locked service + CLI test suites, builds the optimized binary, verifies libzmq is statically bundled, and writes the archive + SHA-256 to `dist/` (override with `REPLMUX_RELEASE_DIR`). `--static`/`--arch` cross-build a fully-static musl Linux binary; `--fast` packages an existing binary without rebuilding. GitHub Actions (`release.yml`) runs this on tags.
- `build-and-test.sh` — CI-style check: host release build + `cargo test`, or with `--target <triple>` a cross build, test compilation, and static-binary verification; `--vm <name>` pushes the binary into a running sandmux VM for a live smoke test.
- `lib-cross.sh` — shared cross-compilation support (sourced by the two scripts above): clang/lld plus a downloaded Alpine musl sysroot for `*-unknown-linux-musl` targets.
- `audit-rust-deps.sh` — supply-chain audit: installs missing `cargo-audit`/`cargo-deny`/`cargo-vet` once, writes their policy files, and runs all checks even if one fails.
- `setup-runtime.sh` — wrapper for `replmux setup`; provisions only the default Python environment and worker. No broker or system service installation.

## Ready kernel choices

Choose the narrowest capable kernel instead of assuming Python. The first
fourteen entries are in the executable matrix; the last two are manually
validated with limitations:

1. Python — automation, data, libraries, and general analysis.
2. Julia — numerical science, optimization, and high-performance arrays.
3. R — statistics, models, and statistical graphics.
4. C++ (xeus-cpp) — native APIs, compiler behavior, and performance prototypes;
   tested 0.10.0 exits on SIGINT, losing state.
5. JavaScript — JSON, web logic, Node APIs, and async experiments.
6. C# — .NET APIs, LINQ, and typed application logic.
7. SageMath — exact symbolic algebra, number theory, and combinatorics.
8. LFortran — modern or legacy Fortran and numerical routines.
9. xeus-sqlite — stateful SQL, schemas, joins, and query plans.
10. EvCxR — Rust ownership, type, compiler, and systems experiments.
11. xeus-lua — lightweight embedded scripting and Lua semantics.
12. xeus-r — native-protocol R compatibility and statistical cross-checks.
13. xeus-python — native-protocol Python compatibility and alternate behavior.
14. xeus-sql — stateful SQL across SQLite and configured database backends.

15. Elixir (IElixir) — bounded functional-language and BEAM experiments;
    manually validated in a pinned Docker image, with poor error summaries and
    unsuccessful control-message interruption.
16. C++ (ROOT / JupyROOT) — ROOT scientific-library workflows; manually validated
    in Docker, but invalid code can report `ok:true` and cold startup timed out.

`tests/jupyter-kernels/kernels.toml` separates the fourteen `kernels` from two
`manual_validations`; manual entries are not automatically provisioned.
Validation is not a guarantee of cancellation or all protocol features. See
[`docs/WIKI_TOP_KERNEL_VALIDATION.md`](docs/WIKI_TOP_KERNEL_VALIDATION.md) for
versions, setup, and limitations. The Docker test images were removed afterward.
Discover the installed kernelspec name before launch; names can vary by version.

Deeper operational details live in [`cli/README.md`](cli/README.md); kernel
recommendations live in
[`docs/AGENT_KERNEL_CATALOG.md`](docs/AGENT_KERNEL_CATALOG.md). For a failed
kernel, consult
[`docs/BLOCKED_KERNEL_DEPLOYMENT.md`](docs/BLOCKED_KERNEL_DEPLOYMENT.md) before
changing packages or moving providers.
