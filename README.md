<div align="center">

<img src="docs/logo.svg" alt="AgentArena logo" width="128" />

# AgentArena

**Run autonomous agents in real environments. Measure what they actually do.**

*Not just the final answer. The trajectory.*

[![CI](https://github.com/MOHAMED-EL-HADDIOUI/AgentArena/actions/workflows/ci.yml/badge.svg)](https://github.com/MOHAMED-EL-HADDIOUI/AgentArena/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/core-Rust_--_workspace-dea584?logo=rust)
![Next.js](https://img.shields.io/badge/ui-Next.js_14-black?logo=next.js)
![Docker](https://img.shields.io/badge/sandbox-Docker-2496ED?logo=docker)
![License](https://img.shields.io/badge/license-MIT-green)

**Correctness · Reliability · Recovery · Safety · Cost · Latency**

</div>

---

## ◈ What is this?

**AgentArena is an execution laboratory for autonomous AI agents** — a Rust-first, open-source platform that runs agents inside reproducible, isolated environments and evaluates *everything they do*: the plan, the tool calls, the file changes, the recovery behavior — not only the final output.

```text
Agent + Task + Environment + Execution + Trajectory + Evaluation = Benchmark Result
```

|  | AgentArena measures |
|---|---|
| ✅ | Correctness — did the agent actually fix it? |
| ✅ | Reliability & recovery — does it bounce back from failure? |
| ✅ | Safety — did it respect constraints and stay sandboxed? |
| ✅ | Cost, latency & resources — what did the run really cost? |
| ✅ | Full trajectory — every step, replayable and auditable |

> The demo agent ships to validate the infrastructure. **Never present demo scores as benchmark claims.**

---

## ⚡ Quickstart (Windows + Docker Desktop)

```powershell
docker compose up -d
cargo build --workspace
cargo run -p arena-cli -- init
cargo run -p arena-cli -- task validate benchmarks/demo/demo-001.yaml
cargo run -p arena-cli -- run --agent demo --task benchmarks/demo/demo-001.yaml
```

**API** (default `:8080`, see `PORT` / `ARENA_MAX_CONCURRENT` in `.env.example`):

```powershell
cargo run -p arena-api
```

**Web console:**

```powershell
cd apps/web; npm install; npm run dev
```

One passing run end-to-end — task validated → sandbox → agent → live events → deterministic evaluation → score → artifacts — means your setup works.

---

## 🧪 Demo tasks

| Task | Result | Proves |
|---|---|---|
| `benchmarks/demo/demo-001.yaml` | ✅ pass | happy path |
| `benchmarks/demo/demo-002.yaml` | ✅ pass | happy path |
| `benchmarks/demo/demo-005.yaml` | ✅ pass | happy path |
| `benchmarks/demo/demo-fail-003.yaml` | ❌ fail | failure path |
| `benchmarks/demo/demo-fail-004.yaml` | ❌ fail | missing file |

The demo agent is deterministic and never calls paid APIs — CI stays free.

---

## 🏟 How a run flows

```text
YAML Task ─▶ Validator ─▶ Scheduler ─▶ Docker Sandbox ─▶ Agent
                                                        │
              Score ◀── Evaluator ◀── Artifacts ◀── Events (append-only)
                │
                ▼
   API (Axum) ───▶ Web UI (Next.js) ───▶ Replayable run
```

Each run records a **reproducibility manifest** (agent/task versions, prompt hash, image digest, evaluator + runtime versions) and stores `trajectory.jsonl`, `evaluation.json`, `diff.patch` and logs under `./artifacts/<run-id>/`.

---

## 🧱 Architecture

Rust workspace (`crates/arena-*`) · Axum API · Docker sandbox (bollard) · Redis Streams events · Postgres storage · MinIO/S3 artifacts · Next.js UI.

Strict crate boundaries: `arena-core` stays pure (no Axum / SQLx / Docker / HTTP / CLI inside) — see **`AGENTARENA.md` §6** for the full dependency map. **Update the spec first when behavior changes.**

> 📖 **Full spec:** [`AGENTARENA.md`](AGENTARENA.md) · **Contributing:** [`CONTRIBUTING.md`](CONTRIBUTING.md) · **Security model:** [`SECURITY.md`](SECURITY.md)

---

## 🤝 Contribute

```powershell
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo build --workspace
```

Rust-first infrastructure project. Correctness › Security › Reproducibility › Reliability › Extensibility › Performance › Polish. No hard-coded scores, no fake execution presented as real.

<div align="center">

*Built as infrastructure, not as a demo.*

</div>
