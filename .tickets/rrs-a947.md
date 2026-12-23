---
id: rrs-a947
status: closed
open: false
deps: []
links: []
created: 2026-12-23T15:17:37Z
type: bug
priority: 1
assignee: memgrafter
---
# Separate runtime setup from optional broker service

Provision a dedicated default Python venv explicitly, select it consistently, deprecate HTTP-only runtime commands, and keep setup independent from broker service installation.

## Notes

**2026-12-23T15:26:14Z**

Implemented explicit venv setup with pinned pyzmq, atomic default selection, locked provisioning and non-mutating recreation; optional broker service installation removed from setup. Deprecated HTTP-only runtime commands are hidden and warn; kernel dispatch is unchanged. Eight mocked provisioning tests, Python syntax, shell syntax, Rust parsing, and diff whitespace checks passed. Cargo tests/build and live CLI checks await user build approval; nothing installed or merged. Handoff: docs/handoff/rrs-a947.md.

**2026-12-23T15:30:55Z**

User approved builds. All 22 Rust tests and eight mocked provisioning tests pass. Added and passed an opt-in live CLI test: actual pinned-wheel installation in isolated HOME, idempotent setup, recreation preserving a running worker, local/socket/auto state sharing, broker-created managed worker, override, broken-default list/delete, runtime warning/help, and no services. Fixed existing kernelspec fixture hardcoding missing tests/.venv. No installation, merge, push, or changes to existing kernels/broker. Platform verification: macOS arm64 only.

**2026-12-23T15:37:01Z**

User correction: HTTP remains supported. Removed runtime hiding and deprecation warning; restored visible runtime help explaining HTTP metadata versus kernel execution. Updated docs and tests. Re-ran all 22 Rust tests, eight provisioning tests, and isolated live CLI check; all passed. Not merged or installed.

**2026-12-23T15:48:00Z**

User approved merge and local release. Fast-forwarded main through 6e0e69e. Built optimized binary, confirmed bundled libzmq, packaged release, backed up old executable with cmp/hash verification to ~/.local/share/replmux-releases/backup-20261223-074712/replmux, and atomically replaced ~/.local/bin/replmux. Provisioned dedicated managed venv using existing Replmux base Python. Actual Pi repl-manage create and repl execution now work without overrides; smoke-test kernel deleted. Existing kernels left running. User will manually test. Release details in handoff.
