# Runtime setup and CLI clarification

Status: Merged into main and released to `~/.local/bin/replmux` with user approval.

## Scope

User approved a worktree fix after discussing the confusing HTTP-only runtime
commands and optional local broker, then approved builds and verification.
User subsequently approved merging and overwriting the installed local binary.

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
- HTTP-only `runtime` commands remain visible and supported, with help explaining
  that they manage metadata rather than launch kernels. User corrected the earlier
  proposal to hide/deprecate HTTP; those changes were removed before rollout.
  Local/broker dispatch is unchanged; no persistence work added.

## Verification

Passed: all 22 Rust unit/integration tests, eight mocked Python provisioning
tests, and the opt-in live CLI setup test on macOS arm64. Also passed Python AST
parsing, shell syntax, Rust parser checks via rustfmt output (without editing),
and git diff whitespace checks.

The first Cargo run exposed an existing kernelspec test fixture hardcoding a
missing repo-local venv. Both fixture paths now share the same Python selector;
rerunning the whole suite passed using the existing dedicated pyzmq environment
on PATH, without creating a repo-local venv.

Live verification downloaded and installed the pinned pyzmq wheel into an
isolated temporary HOME. Checked default setup and idempotence, recreation
without interrupting an existing kernel or deleting its interpreter, persistent
state through local/socket/auto transports, managed worker launch through the
broker, explicit interpreter override, broken default errors without blocking
list/delete, visible runtime help with no deprecation warning, and no
service installation. The fixture cleaned up its kernels and broker.

Commands:
- `PATH="$HOME/.local/share/replmux-venv/bin:$PATH" cargo test --manifest-path cli/Cargo.toml --locked`
- `python3 -m unittest discover -s cli/tests -p test_runtime_setup.py -v`
- `REPLMUX_TEST_BINARY="$PWD/cli/target/debug/replmux" REPLMUX_TEST_BASE_PYTHON="$HOME/.local/share/replmux-venv/bin/python" python3 -m unittest discover -s cli/tests -p test_cli_setup_live.py -v`

Not tested: Linux/Windows, other Python versions, offline setup, or a platform
matrix. Rust formatting check flags existing formatting outside this patch;
unrelated code was not reformatted.

## Local release

Merged through `6e0e69e` into main with a fast-forward. Built the optimized binary
in `~/.worktrees/replmux-runtime-setup` and packaged with `scripts/release.sh --fast`
(no second build/test pass). `otool -L` confirmed no dynamic libzmq dependency.
Archive and checksum: `~/.local/share/replmux-releases/replmux-v0.1.0-aarch64-apple-darwin.tar.gz{,.sha256}`.

Backed up the prior executable to
`~/.local/share/replmux-releases/backup-20261223-074712/replmux`, verified with cmp
and SHA-256, then atomically replaced `~/.local/bin/replmux`. Verified installed
bytes against the release build.

Ran `replmux setup --base-python ~/.local/share/replmux-venv/bin/python`, creating
`~/.local/share/replmux/environments/python-_zyhoyzi/bin/python` with pyzmq 27.1.0.
The selected base Python was the existing dedicated Replmux interpreter, not a
project venv. No existing kernels or broker were restarted.

Verified through the actual Pi repl-manage/repl tools: create without overrides,
execute code, print managed interpreter and pyzmq version, then delete the smoke
test kernel. User will manually test next. No push was done. Existing untracked
files in the main checkout belong to other work and were left alone.
