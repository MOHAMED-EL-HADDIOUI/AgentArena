# AgentArena

Run autonomous agents in real environments.
Measure what they actually do.

Correctness. Reliability. Recovery. Safety. Cost. Latency.

Not just the final answer. The trajectory.

## Quickstart (Windows + Docker Desktop)

```powershell
docker compose up -d
cargo build --workspace
cargo run -p arena-cli -- init
cargo run -p arena-cli -- task validate benchmarks/demo/demo-001.yaml
cargo run -p arena-cli -- run --agent demo --task benchmarks/demo/demo-001.yaml
```

API:

```powershell
cargo run -p arena-api
```

Web:

```powershell
cd apps/web; npm install; npm run dev
```

## Demo tasks

- `benchmarks/demo/demo-001.yaml` — pass
- `benchmarks/demo/demo-002.yaml` — pass
- `benchmarks/demo/demo-fail-003.yaml` — fail (proves failure path)
- `benchmarks/demo/demo-fail-004.yaml` — fail (missing file)
- `benchmarks/demo/demo-005.yaml` — pass

Demo agent is deterministic and never calls paid APIs. Never use its scores as benchmark claims.

## Architecture

Rust workspace (`crates/arena-*`), Axum API, Docker sandbox (bollard), Redis Streams events, Postgres storage, MinIO artifacts, Next.js UI.

See `AGENTARENA.md` for full spec.
