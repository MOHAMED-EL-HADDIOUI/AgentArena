"use client";

import { useEffect, useState } from "react";

type Run = { id: string; task_id: string; status: string; score?: number };

export default function Dashboard() {
  const [runs, setRuns] = useState<Run[]>([]);
  useEffect(() => {
    fetch("http://localhost:8080/api/v1/runs?limit=20")
      .then((r) => r.json())
      .then(setRuns)
      .catch(() => setRuns([]));
  }, []);
  return (
    <main style={{ padding: 24, fontFamily: "system-ui" }}>
      <h1>AgentArena</h1>
      <p>Run autonomous agents. Measure what they actually do.</p>
      <h2>Runs</h2>
      <ul>
        {runs.map((r) => (
          <li key={r.id}>
            <a href={`/runs/${r.id}`}>{r.task_id}</a> — {r.status} {r.score ?? ""}
          </li>
        ))}
      </ul>
      {runs.length === 0 && <p>No runs yet. Run: arena run --agent demo --task benchmarks/demo/demo-001.yaml</p>}
    </main>
  );
}
