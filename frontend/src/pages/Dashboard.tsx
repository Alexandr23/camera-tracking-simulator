import { api } from "../api";
import { useAppStore } from "../store";

export function Dashboard() {
  const streams = useAppStore((s) => s.streams);
  return (
    <div>
      <div className="toolbar">
        <button className="primary" onClick={() => api.startAll()}>Start all</button>
        <button onClick={() => api.stopAll()}>Stop all</button>
        <button onClick={() => api.directCamera()}>Direct Camera Mode</button>
        <button onClick={() => api.mixed()}>Mixed Mode</button>
        <button onClick={() => api.benchmark(true)}>Enable benchmark mode</button>
        <button onClick={() => api.benchmark(false)}>Disable benchmark mode</button>
      </div>
      <div className="grid" style={{ marginTop: 16 }}>
        {streams.map((row) => {
          const cfg = row.config as Record<string, string | number | boolean>;
          const m = row.metrics as Record<string, string | number | null>;
          return (
            <div className="card" key={String(cfg.id)}>
              <strong>{String(cfg.id)}</strong>
              <div className="muted">{String(cfg.source_kind)} · {String(cfg.source)}</div>
              <div>{cfg.width}x{cfg.height} · {cfg.fps} FPS · {String(cfg.codec)}</div>
              <div>Target {cfg.bitrate_kbps} kbps · Actual {m.actual_bitrate_bps ?? "unavailable"}</div>
              <div>{cfg.destination_ip}:{cfg.destination_port}</div>
              <div className={m.state === "running" ? "ok" : "muted"}>{String(m.state)} · {String(m.processing_mode)}</div>
              <div>Sent FPS {m.sent_fps ?? "unavailable"} · Frames {String(m.frames_transmitted ?? 0)} · Drops {String(m.dropped_frames ?? 0)}</div>
              <div className="toolbar" style={{ marginTop: 8 }}>
                <button onClick={() => api.start(String(cfg.id))}>Start</button>
                <button onClick={() => api.stop(String(cfg.id))}>Stop</button>
                <button onClick={() => api.restart(String(cfg.id))}>Restart</button>
                <button onClick={() => api.duplicate(String(cfg.id))}>Duplicate</button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
