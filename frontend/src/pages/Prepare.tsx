import { useEffect, useState, type FormEvent } from "react";
import { api } from "../api";

export function Prepare() {
  const [jobs, setJobs] = useState<any[]>([]);
  const [originals, setOriginals] = useState<any[]>([]);
  useEffect(() => {
    api.originals().then(setOriginals);
    const t = setInterval(() => api.jobs().then(setJobs), 1000);
    return () => clearInterval(t);
  }, []);
  const onSubmit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    await api.prepare({
      source: fd.get("source"),
      width: Number(fd.get("width")),
      height: Number(fd.get("height")),
      fps: Number(fd.get("fps")),
      codec: fd.get("codec"),
      bitrate_kbps: Number(fd.get("bitrate")),
      hardware: true,
      letterbox: true
    });
  };
  return (
    <div>
      <h2>Preparation queue</h2>
      <form className="stack" onSubmit={onSubmit}>
        <select name="source">{originals.map((o) => <option key={o.path} value={o.path}>{o.name}</option>)}</select>
        <select name="width"><option>1280</option><option>1920</option><option>640</option></select>
        <select name="height"><option>720</option><option>1080</option><option>360</option></select>
        <select name="fps"><option>30</option><option>15</option><option>25</option></select>
        <select name="codec"><option>h264</option><option>h265</option><option>mjpeg</option></select>
        <select name="bitrate"><option>4000</option><option>1000</option><option>8000</option></select>
        <button className="primary">Queue preparation</button>
      </form>
      <table>
        <thead><tr><th>Job</th><th>State</th><th>Progress</th><th>ETA</th></tr></thead>
        <tbody>
          {jobs.map((j) => (
            <tr key={j.id}><td>{j.id.slice(0, 8)}</td><td>{j.state}</td><td>{Math.round((j.progress || 0) * 100)}%</td><td>{j.eta_sec ?? "-"}</td></tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
