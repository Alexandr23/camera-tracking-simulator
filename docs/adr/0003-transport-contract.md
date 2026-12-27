# ADR 0003: Default inter-host transport contract v1

## Status

Accepted

## Context

Laptop 1 and Laptop 2 must interoperate with real cameras. Proprietary framing would prevent replacing the simulator with a compatible camera.

## Decision

Default transport is MPEG-TS over UDP unicast.

| Stream index | Default UDP port |
|---|---:|
| 01 | 5000 |
| 02 | 5001 |
| 03 | 5002 |
| 04 | 5003 |
| 05 | 5004 |
| 06 | 5005 |

Additional streams allocate the next free port in `5000..=5099`. Each stream may override destination IP and port. RTP/H.264, RTP/H.265, RTP/JPEG, and RFC 4175 RAW are also supported. RTP sessions publish SDP-equivalent configuration over REST.

Contract version: `transport.v1`.

## Consequences

The analytics engine can ingest a real camera that emits compatible MPEG-TS or RTP without simulator-specific metadata in the media path. Control metadata remains out-of-band.
