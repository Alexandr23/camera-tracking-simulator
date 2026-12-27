#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/backend"
cargo run -- --config "$ROOT/configs/default.json" &
BACK_PID=$!
cd "$ROOT/frontend"
npm run dev -- --host 127.0.0.1 &
FRONT_PID=$!
trap 'kill $BACK_PID $FRONT_PID' EXIT
wait
