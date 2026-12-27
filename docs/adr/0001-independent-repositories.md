# ADR 0001: Independent repositories and network-only coupling

## Status

Accepted

## Context

The platform consists of a video stream simulator (Laptop 1) and a video analytics engine (Laptop 2). Each application must be independently buildable, deployable, and runnable. A third shared repository would create a runtime and versioning dependency that the PRD forbids.

## Decision

- Keep `video-stream-simulator` and `video-analytics-engine` as independent Git repositories.
- Duplicate versioned communication contracts in both repositories.
- Maintain compatibility tests in both repositories.
- Communicate exclusively over documented network protocols: MPEG-TS/UDP, RTP/UDP, optional RTSP ingest, REST, and WebSocket.

## Consequences

Contract changes must be applied in both repositories. Compatibility tests fail if the duplicated contracts diverge in observable behavior.
