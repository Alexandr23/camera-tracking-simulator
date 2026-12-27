import { useEffect, useState } from "react";
import { api } from "../api";

export function Library() {
  const [originals, setOriginals] = useState<any[]>([]);
  const [prepared, setPrepared] = useState<any[]>([]);
  useEffect(() => {
    api.originals().then(setOriginals);
    api.prepared().then(setPrepared);
  }, []);
  return (
    <div>
      <h2>Originals</h2>
      <p className="muted">Place MP4/MOV/MKV/AVI/MPEG-TS files in media/originals. Discovery is automatic.</p>
      <table>
        <thead><tr><th>Name</th><th>Size</th><th>SHA-256</th></tr></thead>
        <tbody>
          {originals.map((o) => (
            <tr key={o.path}><td>{o.name}</td><td>{o.size_bytes}</td><td className="muted">{o.sha256.slice(0, 16)}…</td></tr>
          ))}
        </tbody>
      </table>
      <h2>Prepared assets</h2>
      <table>
        <thead><tr><th>Source</th><th>Profile</th><th>Codec</th><th>Actual kbps</th><th></th></tr></thead>
        <tbody>
          {prepared.map((p) => (
            <tr key={p.path}>
              <td>{p.source_name}</td>
              <td>{p.width}x{p.height}@{p.fps}</td>
              <td>{p.codec}</td>
              <td>{p.actual_avg_bitrate_kbps ?? "n/a"}</td>
              <td><button onClick={() => api.preparedFile(p.path)}>Stream prepared</button></td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
