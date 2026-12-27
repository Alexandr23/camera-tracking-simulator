# ADR 0002: GStreamer for real-time media, FFmpeg for offline preparation

## Status

Accepted

## Context

Real-time capture, packetization, and transmission must stay inside native multimedia pipelines. Offline transcoding needs a mature encoder matrix, bitrate measurement, and container tooling.

## Decision

- Use GStreamer 1.28 native pipelines for capture, demux, parse, mux, and UDP/RTP transmission.
- Use FFmpeg/FFprobe for offline media preparation and asset measurement.
- Prefer VideoToolbox (`vtenc_h264`, `vtenc_h265`) on Apple Silicon and NVENC on NVIDIA Linux.
- Keep video frames inside GStreamer wherever the pipeline does not require application inspection.
- Prepared File Mode must demux/parse and transmit only. It must not decode, resize, convert frame rate, or encode.

## Consequences

Preparation jobs and streaming jobs are separate. Benchmark mode pauses preparation unless overridden.
