import { useEffect, useState, type FormEvent } from "react";
import { api } from "../api";

export function Configure() {
  const [cameras, setCameras] = useState<any[]>([]);
  useEffect(() => { api.cameras().then(setCameras).catch(() => setCameras([])); }, []);
  const onSubmit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    await api.saveStream({
      id: fd.get("id"),
      source_kind: fd.get("source_kind"),
      source: fd.get("source"),
      width: Number(fd.get("width")),
      height: Number(fd.get("height")),
      fps: Number(fd.get("fps")),
      codec: fd.get("codec"),
      bitrate_kbps: Number(fd.get("bitrate")),
      destination_ip: fd.get("ip"),
      destination_port: Number(fd.get("port")),
      transport: fd.get("transport"),
      output_mode: fd.get("mode"),
      hardware_encode: true,
      low_latency: true,
      loop_playback: true,
      preview: false
    });
  };
  return (
    <form className="stack" onSubmit={onSubmit}>
      <h2>Stream configuration</h2>
      <input name="id" defaultValue="stream-01" />
      <select name="source_kind">
        <option value="webcam">webcam</option>
        <option value="file">file</option>
        <option value="network">network</option>
        <option value="synthetic">synthetic</option>
      </select>
      <input name="source" defaultValue="0" />
      <div className="muted">Cameras: {cameras.map((c) => c.name).join(", ") || "none enumerated"}</div>
      <input name="width" defaultValue="1280" />
      <input name="height" defaultValue="720" />
      <input name="fps" defaultValue="30" />
      <select name="codec"><option>h264</option><option>h265</option><option>mjpeg</option></select>
      <input name="bitrate" defaultValue="4000" />
      <input name="ip" defaultValue="127.0.0.1" />
      <input name="port" defaultValue="5000" />
      <select name="transport"><option value="mpegts_udp">mpegts_udp</option><option value="rtp_h264">rtp_h264</option></select>
      <select name="mode"><option value="custom">custom</option><option value="passthrough">passthrough</option><option value="normalized">normalized</option><option value="raw">raw</option></select>
      <button className="primary">Save stream</button>
    </form>
  );
}
