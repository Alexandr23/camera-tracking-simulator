#!/usr/bin/env bash
set -euo pipefail
echo "Simulator benchmark mode pauses preparation jobs and reports sender metrics."
curl -s -X POST http://127.0.0.1:8080/api/v1/benchmark/mode -H 'Content-Type: application/json' -d '{"enabled":true}'
echo
curl -s http://127.0.0.1:8080/api/v1/metrics
echo
