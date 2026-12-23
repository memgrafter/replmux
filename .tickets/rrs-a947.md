---
id: rrs-a947
status: in_progress
open: true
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
