const json = async (path: string, init?: RequestInit) => {
  const res = await fetch(path, {
    headers: { "Content-Type": "application/json" },
    ...init
  });
  if (!res.ok) throw new Error(await res.text());
  if (res.status === 204) return null;
  const text = await res.text();
  return text ? JSON.parse(text) : null;
};

export const api = {
  streams: () => json("/api/v1/streams"),
  cameras: () => json("/api/v1/cameras"),
  originals: () => json("/api/v1/media/originals"),
  prepared: () => json("/api/v1/media/prepared"),
  jobs: () => json("/api/v1/prepare/jobs"),
  hardware: () => json("/api/v1/hardware"),
  metrics: () => json("/api/v1/metrics"),
  bandwidth: () => json("/api/v1/network/bandwidth"),
  config: () => json("/api/v1/config"),
  start: (id: string) => json(`/api/v1/streams/${id}/start`, { method: "POST" }),
  stop: (id: string) => json(`/api/v1/streams/${id}/stop`, { method: "POST" }),
  restart: (id: string) => json(`/api/v1/streams/${id}/restart`, { method: "POST" }),
  startAll: () => json("/api/v1/streams/start-all", { method: "POST" }),
  stopAll: () => json("/api/v1/streams/stop-all", { method: "POST" }),
  duplicate: (id: string) => json(`/api/v1/streams/${id}/duplicate`, { method: "POST" }),
  directCamera: () => json("/api/v1/modes/direct-camera", { method: "POST" }),
  preparedFile: (path: string) => json("/api/v1/modes/prepared-file", { method: "POST", body: JSON.stringify({ path }) }),
  mixed: () => json("/api/v1/modes/mixed", { method: "POST" }),
  saveStream: (cfg: unknown) => json("/api/v1/streams", { method: "POST", body: JSON.stringify(cfg) }),
  updateStream: (id: string, cfg: unknown) => json(`/api/v1/streams/${id}`, { method: "PUT", body: JSON.stringify(cfg) }),
  prepare: (body: unknown) => json("/api/v1/prepare/jobs", { method: "POST", body: JSON.stringify(body) }),
  benchmark: (enabled: boolean) => json("/api/v1/benchmark/mode", { method: "POST", body: JSON.stringify({ enabled }) }),
  impairment: () => json("/api/v1/network/impairment"),
  setImpairment: (body: unknown) => json("/api/v1/network/impairment", { method: "PUT", body: JSON.stringify(body) })
};
