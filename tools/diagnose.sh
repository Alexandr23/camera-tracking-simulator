#!/usr/bin/env bash
set -euo pipefail
echo "== host =="
uname -a
echo "== ffmpeg =="
ffmpeg -version | head -1
echo "== gstreamer =="
gst-inspect-1.0 --version | head -1
for e in avfvideosrc v4l2src vtenc_h264 x264enc mpegtsmux udpsink; do
  if gst-inspect-1.0 "$e" >/dev/null 2>&1; then echo "OK $e"; else echo "MISSING $e"; fi
done
echo "== rust =="
rustc --version
echo "On macOS, grant camera permission to the terminal or the simulator binary before Direct Camera Mode."
