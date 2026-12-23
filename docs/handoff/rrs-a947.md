# Runtime setup and CLI clarification

Status: Implemented on `fix/runtime-setup`; compiled verification pending approval.

## Scope

User approved a worktree fix after discussing the confusing HTTP-only runtime
commands and optional local broker. No build or installation was approved.

- `replmux setup [--base-python PATH] [--recreate]` embeds a portable Python
  provisioning helper and the worker in the binary.
- Uses Python venv and pip with binary-only `pyzmq==27.1.0`; no bundled Python.
- Selects a versioned environment using `~/.local/share/replmux/default-python`.
- Setup lock prevents concurrent provisioning. Environment paths never move.
- Checks pyzmq and worker syntax before publishing; recreation leaves existing
  environments unchanged. Failed unpublished environments remain for inspection.
- Setup stages the worker but installs/starts no broker or system service.
- `scripts/setup-runtime.sh` delegates to the setup command.
- Explicit Python overrides win. Legacy PATH Python remains before setup for
  compatibility. Once a managed marker exists, broken paths do not fall back.
- Interpreter validation is delayed until minimal-worker creation so a broken
  default cannot prevent list/delete or standard kernelspec operations.
- HTTP-only `runtime` commands remain compatible but are hidden and warn about
  deprecation. Local/broker dispatch is unchanged; no persistence work added.

## Verification

Passed: eight Python provisioning tests with mocked subprocesses, Python AST
parsing, shell syntax, Rust parser checks via rustfmt output (without editing),
and git diff whitespace checks. No downloads or changes to live kernels.

Not run: Cargo build/tests, live CLI setup, installation, broker restart, actual
wheel installation or platform matrix. Rust formatting check also flags existing
formatting outside this patch; unrelated code was not reformatted.

## Next checks (require approval before compiling)

Run the Rust unit and integration tests, then smoke-test setup in an isolated
HOME using a supported Python. Verify a persistent variable through local and
broker paths, explicit interpreter overrides, setup recreation, runtime warning
and hidden help, and listing/deleting with a broken managed interpreter.

No changes were merged, pushed, or installed. Existing untracked files in the
main checkout belong to other work and were left alone.
