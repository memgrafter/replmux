# Replmux Rust CLI

The CLI provides kernel lifecycle and persistent REPL execution. The same kernel
operations run directly in the CLI process or through an optional Unix-socket
broker. No HTTP service is required.

## Default Python setup

```bash
replmux setup
replmux setup --base-python /path/to/python
replmux setup --recreate              # new environment; leave existing ones alone
```

Setup uses the selected Python's `venv` module and pip to install a pinned pyzmq
wheel. It needs Python with venv/pip support and package-index access; no Python
executable is bundled. Provisioning is locked against concurrent setup and the
new interpreter is selected only after its dependency check passes. Failed setup
leaves its unpublished environment for inspection. A stale setup lock requires
manual inspection before removal.

Files live under `~/.local/share/replmux/`: `default-python` selects a versioned
venv in `environments/`, alongside the managed worker script. Venvs depend on
their base Python. After removing/upgrading that Python, use `--recreate` to repair
setup without modifying environments used by live kernels. Explicit `--python`
or `REPLMUX_PYTHON` still takes precedence. Before setup, PATH `python3` remains a
legacy fallback and must already have pyzmq. Standard kernelspecs are unchanged.

Setup never installs or starts a service. `scripts/setup-runtime.sh` is a wrapper
for this command. Restart an existing broker after upgrading its binary; explicit
interpreter overrides in its service configuration still take precedence.

## Deprecated HTTP metadata commands

These commands only manage records in the separate `service/` HTTP API. They do
not launch kernels, provision Python, or use the local/broker transport. They are
hidden from top-level help and print a deprecation warning. Use `kernel` commands
for REPL work. Global kernel flags such as `--python` do not apply to metadata
CRUD; `--executable` only stores a value in the metadata record.

Legacy commands:

```bash
replmux runtime create analysis
replmux runtime list
replmux runtime get rt_ID
replmux runtime update rt_ID --status running
replmux runtime delete rt_ID
```

## Kernel and REPL commands

```bash
replmux kernel create analysis
replmux kernel list
replmux kernel connect analysis
replmux kernel exec analysis 'x = 42'
replmux kernel exec analysis 'x'
replmux kernel info analysis
replmux kernel complete analysis 'value.bi'
replmux kernel inspect analysis 'value.bit_length'
replmux kernel is-complete analysis 'for item in values:'
replmux kernel heartbeat analysis
replmux kernel delete analysis
```

Launch any installed Jupyter kernelspec or attach an existing connection file:

```bash
replmux kernel create science --kernelspec python3
replmux kernel create algebra --kernelspec /path/to/sage/kernel.json
replmux kernel attach existing /path/to/kernel-connection.json
replmux kernel interrupt science
```

### Interruption

Newly launched standard kernels honor kernelspec `interrupt_mode`: `signal`
(the Jupyter default) sends SIGINT to a dedicated process group on Linux/macOS;
`message` sends a control-channel `interrupt_request`. Launch mode and process
identity are stored in a private `.interrupt` sidecar, not the Jupyter connection
file. Signal delivery checks the recorded PID, start time, and process group;
a missing/exited launcher or stale identity is an error, not a guessed target.
Launchers that detach their interpreter into another process group are not
supported by this signal path.

Signal responses report `status: "signal_sent"` and
`cancellation_confirmed: false`. A message-mode reply also only acknowledges the
request: neither proves that computation stopped or that state survived. Kernel
behavior determines whether SIGINT preserves state. There is no automatic
escalation to termination; use `kernel delete` explicitly to discard the kernel.

Existing kernels created before this change and attached connection files retain
message-only interruption; their PIDs are never used for SIGINT. Recreate a
managed standard kernel to enable its kernelspec mode. Restart an existing
broker to use the updated implementation. The custom minimal Python worker does
not support non-destructive interruption and now returns an explicit error.
An execution timeout or disconnected client does not cancel kernel computation.

Kernelspec discovery follows `JUPYTER_PATH`, macOS and user data directories, then system Jupyter data directories. Standard kernels execute through their signed Jupyter ZMQ channels; Replmux's custom worker retains its direct Unix socket as a local optimization. The [Jupyter community list](https://github.com/jupyter/jupyter/wiki/Jupyter-kernels) is the broad discovery catalog; see [`docs/AGENT_KERNEL_CATALOG.md`](../docs/AGENT_KERNEL_CATALOG.md) for agent-oriented recommendations and licensing and isolation constraints.

For compatibility with `jupyter_repl_cli.py`, lifecycle commands are also accepted at the top level:

```bash
replmux create analysis
replmux list
replmux connect analysis
replmux exec analysis 'x + 1'
replmux delete analysis
```

Kernel configuration can be supplied globally or through environment variables:

```text
--kernel-dir       REPLMUX_KERNEL_DIR
--python           REPLMUX_PYTHON
--kernel-script    REPLMUX_KERNEL_SCRIPT
--broker-socket    REPLMUX_BROKER_SOCKET
```

The defaults are `~/.jupyter-repl/kernels`, the setup-managed Python and worker (legacy PATH lookup before setup), and the short broker path `~/.replmux/b.sock`. Use `--json` for stable machine-readable lifecycle and execution responses.

### Claude Code MCP

The binary includes a stdio MCP server exposing the same two agent tools:
`repl` executes code in persistent kernels, and `repl-manage` creates, lists,
connects to, and deletes kernels.

Register it for the current user:

```bash
claude mcp add --scope user replmux -- replmux mcp
claude mcp get replmux
```

Or commit this project-scoped `.mcp.json` in another repository:

```json
{
  "mcpServers": {
    "replmux": {
      "type": "stdio",
      "command": "replmux",
      "args": ["mcp"]
    }
  }
}
```

The `replmux` binary must be on the environment `PATH` inherited by Claude
Code. Existing `REPLMUX_KERNEL_DIR`, `REPLMUX_PYTHON`,
`REPLMUX_KERNEL_SCRIPT`, and `REPLMUX_BROKER_SOCKET` configuration applies to
the MCP server. Kernel execution is unsandboxed and has the user's permissions.

## Local and served modes

Kernel commands default to `--transport auto`. Each command attempts the broker Unix socket once. An active broker receives the real request; `ENOENT` or `ECONNREFUSED` immediately short-circuits to the same in-process service implementation. Permission, protocol, and other broker failures are returned rather than bypassed.

```bash
replmux kernel list                    # auto: socket or in-process
replmux --transport local kernel list  # require in-process handling
replmux --transport socket kernel list # require a running broker
replmux serve                          # explicit persistent broker
```

The broker socket is created with mode `0600`, stale sockets are replaced on startup, and requests use bounded 300-second I/O timeouts.

Only the deprecated HTTP metadata commands use the API URL (default `http://127.0.0.1:8000`). The optional Unix-socket broker does not serve that API. Override the metadata URL with either:

```bash
replmux --api-url http://server:8000 runtime list
REPLMUX_API_URL=http://server:8000 replmux runtime list
```

Use `--json` for machine-readable output:

```bash
replmux --json runtime list
```

## Release package

From the repository root:

```bash
./scripts/release.sh
```

The script cleans previous Rust build artifacts, runs the locked service and CLI test suite, builds the optimized binary, verifies that libzmq is statically bundled rather than dynamically linked, and creates a target-specific archive plus SHA-256 checksum under `dist/`. Override the destination with `REPLMUX_RELEASE_DIR`.

### Cross-compiled static Linux releases

`--static` builds a fully-static musl Linux binary (no dynamic loader, libzmq
bundled) instead of the host binary; `--arch aarch64|x86_64` picks the target
architecture (defaults to the host arch):

```bash
./scripts/release.sh --static --arch aarch64   # -> dist/replmux-v0.1.0-aarch64-unknown-linux-musl.tar.gz
./scripts/release.sh --static                  # host arch, musl target
./scripts/release.sh --static --fast           # package the existing cross binary without rebuilding
```

Cross builds use clang/lld (`brew install llvm lld` on macOS) and an Alpine
musl sysroot (musl-dev, linux-headers, libstdc++-dev, libgcc, gcc) that is
downloaded from `dl-cdn.alpinelinux.org` on first use into
`~/.cache/replmux-cross/<arch>`. The `zmq-sys` crate vendors libzmq and
compiles it for the target, so the final link is `+crt-static` with
`rust-lld`.

`scripts/build-and-test.sh` accepts the same cross target for CI-style
checks — it cross-builds the release binary, compiles the test suite for the
target (`cargo test --no-run`), verifies the artifact is fully static, and can
push the binary into a running sandmux VM for a live smoke test:

```bash
./scripts/build-and-test.sh --target aarch64-unknown-linux-musl
./scripts/build-and-test.sh --target aarch64-unknown-linux-musl --vm py   # live smoke test
```

The live smoke test uses `SANMUX_BIN` (default `sandmux`) and `SANMUX_VM` and
is skipped with a warning when the daemon or VM is unavailable.

For a local packaging-only iteration, reuse the existing release binary without cleaning, building, or testing:

```bash
./scripts/release.sh --fast
```

Fast mode still verifies static ZeroMQ linkage and creates the archive and checksum. It fails if `cli/target/release/replmux` does not already exist; use the default mode for production releases.

The archive includes the CLI, `python_minimal_kernel.py`, and this README. The Rust CLI uses its bundled libzmq for Jupyter control messages and does not require a system ZeroMQ installation. Python 3 with `pyzmq` is still required by the Python kernel worker.

GitHub Actions builds and tests four native release targets on version tags or manual dispatch:

```text
aarch64-apple-darwin
x86_64-apple-darwin
aarch64-unknown-linux-gnu
x86_64-unknown-linux-gnu
```

Each target is uploaded as a separate workflow artifact with its SHA-256 checksum. Musl targets are tracked separately because bundled libzmq also requires a compatible static C++ cross-toolchain.

## Dependency security

Run all checks with UTC start/finish timestamps and elapsed seconds:

```bash
./scripts/audit-rust-deps.sh
```

The script checks for `cargo-audit`, `cargo-deny`, and `cargo-vet`, installing only missing tools with `cargo install --locked`. Existing installations are reused. It initializes missing cargo-deny and cargo-vet policy stores, runs every security check even if an earlier check fails, then exits nonzero if any check failed.

Security policy is committed in `cli/deny.toml` and `cli/supply-chain/`. The initial cargo-vet exemptions establish a reproducible baseline; they remain review debt to replace with imported or project audits over time.

## Development

Format and inspect metadata without compiling:

```bash
cargo fmt --check
cargo metadata --no-deps
```

When builds are permitted, run:

```bash
cargo test
```
