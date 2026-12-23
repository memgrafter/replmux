#!/usr/bin/env bash
# Provision only the default Python worker. Broker services are optional.
set -euo pipefail
exec "${REPLMUX_BIN:-replmux}" setup "$@"
