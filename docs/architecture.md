# Simulator architecture

Control plane: Rust, Tokio, Axum.

Media plane: GStreamer pipelines owned per stream. Frames stay in GStreamer except for optional preview.

Preparation plane: FFmpeg jobs with a separate queue. Benchmark mode pauses preparation by default.

Transport: `transport.v1`, MPEG-TS/UDP default, RTP optional.

The simulator never depends on files from the analytics repository.

Direct Camera Mode captures with `avfvideosrc` or `v4l2src`, encodes, and transmits. Prepared File Mode demuxes a cached asset and never decodes, resizes, or encodes at runtime. Mixed Mode can run one webcam reference plus synthetic or file streams on consecutive UDP ports.
