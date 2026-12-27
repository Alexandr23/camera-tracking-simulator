export function Benchmarks() {
  return (
    <div className="card">
      <h2>Benchmark profiles</h2>
      <p>Direct Camera Mode is the physical latency baseline. Prepared File Mode never encodes or decodes at runtime.</p>
      <ul>
        <li>Mode A: local camera baseline</li>
        <li>Mode B: streaming only</li>
        <li>Mode H: mixed load with one physical reference camera</li>
      </ul>
    </div>
  );
}
