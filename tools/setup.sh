#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [[ "$(uname -s)" == "Darwin" ]]; then
  if ! command -v brew >/dev/null; then
    echo "Homebrew is required on macOS" >&2
    exit 1
  fi
  brew install gstreamer libnice-gstreamer pkgconf ffmpeg
  if ! command -v rustc >/dev/null; then
    brew install rust
  fi
else
  sudo apt-get update
  sudo apt-get install -y build-essential pkg-config \
    libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
    gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly \
    gstreamer1.0-libav gstreamer1.0-nice ffmpeg
  if ! command -v rustc >/dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  fi
fi

cd "$ROOT/frontend"
npm install
mkdir -p "$ROOT/media/originals" "$ROOT/media/prepared" "$ROOT/media/manifests"
echo "Simulator setup complete."
