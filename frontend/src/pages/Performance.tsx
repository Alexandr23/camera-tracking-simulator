import { useEffect, useState } from "react";
import { api } from "../api";

export function Performance() {
  const [hw, setHw] = useState<any>(null);
  const [metrics, setMetrics] = useState<any>(null);
  useEffect(() => {
    api.hardware().then(setHw);
    const t = setInterval(() => api.metrics().then(setMetrics), 1000);
    return () => clearInterval(t);
  }, []);
  return (
    <div>
      <h2>System performance</h2>
      <pre className="card">{JSON.stringify(hw, null, 2)}</pre>
      <pre className="card">{JSON.stringify(metrics, null, 2)}</pre>
    </div>
  );
}
