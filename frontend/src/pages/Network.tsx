import { useEffect, useState } from "react";
import { api } from "../api";

export function Network() {
  const [bw, setBw] = useState<any>(null);
  const [imp, setImp] = useState<any>(null);
  useEffect(() => {
    api.bandwidth().then(setBw);
    api.impairment().then(setImp);
  }, []);
  return (
    <div>
      <h2>Network configuration</h2>
      <div className="card">
        <div>Estimated total bitrate: {bw?.total_bps ?? "unavailable"} bps</div>
        {bw?.warning && <div className="warn">{bw.warning}</div>}
      </div>
      <div className="card" style={{ marginTop: 12 }}>
        <div>Impairment enabled: {String(imp?.enabled ?? false)}</div>
        <p className="muted">Impairment stays disabled by default and is recorded in benchmark metadata when used.</p>
        <button onClick={() => api.setImpairment({ ...imp, enabled: false })}>Keep impairment disabled</button>
        <button onClick={() => api.setImpairment({ ...(imp ?? {}), enabled: true, packet_loss_pct: 1, delay_ms: 20, jitter_ms: 5 })}>Enable light impairment</button>
      </div>
    </div>
  );
}
