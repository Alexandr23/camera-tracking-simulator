# Video Stream Simulator

Laptop 1 application for low-latency multi-stream video generation and transmission. This repository does not perform detection, classification, or tracking.

The analytics engine lives in a separate repository and communicates only over documented network protocols (`transport.v1`).

## What it does

- Captures a local webcam through native GStreamer (`avfvideosrc` on macOS, `v4l2src` on Linux).
- Encodes with VideoToolbox when available, otherwise a software encoder.
- Sends MPEG-TS over UDP by default. Stream 01 uses port 5000.
- Prepares offline media variants with FFmpeg. Prepared File Mode demuxes and transmits only.
- Serves a dashboard on port 8080.

## Requirements

- macOS Apple Silicon or Linux
- GStreamer 1.22+
- FFmpeg / FFprobe
- Rust 1.80+
- Node.js 20+

Docker is not required for macOS hardware development.

## Commands

```bash
make setup
make diagnose
make test
make dev
make build
make run
make benchmark
```

Development UI: http://127.0.0.1:5173  
API: http://127.0.0.1:8080

## Local two-app workflow

1. Start this simulator.
2. Start `video-analytics-engine` on the same machine or Laptop 2.
3. Point stream destinations at the analytics host. Keep ports 5000–5015 unique.

## Direct Camera Mode

```text
Physical camera → native capture → hardware encoder → MPEG-TS/RTP → UDP
```

Preview, recording, annotation, and AI are off by default. If the camera already emits a compatible compressed stream, configure passthrough.

On macOS, grant camera permission to Terminal or the simulator binary.

## Prepared media

Place source files in `media/originals/`. Queue a selected matrix from the Preparation page. Do not generate the full Cartesian product unless you ask for it.

Prepared cache layout:

```text
media/prepared/<source>/<codec>/<profile>/<fps>/<bitrate>.ts
```

## Security

- Bind address defaults to `127.0.0.1`.
- Camera passwords are encrypted at rest and redacted in logs.
- Set `auth_token` before exposing the UI on a LAN.
- No cloud services are required.

## Limitations

- Resolutions above Full HD are rejected.
- macOS network impairment uses optional dummynet and is disabled by default.
- RAW transport warns about bandwidth before start.
- Actual sustainable stream count must be measured on the target hardware.
