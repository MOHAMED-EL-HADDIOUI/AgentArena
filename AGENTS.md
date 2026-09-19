# AGENTS.md — AgentArena

## Commands (PowerShell on Windows)

```powershell
docker compose up -d
cargo build --workspace
cargo run -p arena-cli -- init
cargo run -p arena-cli -- task validate benchmarks/demo/demo-001.yaml
cargo run -p arena-cli -- run --agent demo --task benchmarks/demo/demo-001.yaml
cargo run -p arena-api            # API on $PORT (default 8080)
cd apps/web; npm install; npm run dev
```

- Verify order (mirrors CI `ci.yml`): `cargo fmt --check` → `cargo clippy --workspace -- -D warnings` → `cargo test --workspace` → `cargo build --workspace`.
- Focused test: `cargo test -p <crate> [test_name]` (e.g. `cargo test -p arena-core score_pass_threshold`).
- Web: `npm run build --prefix apps/web`, `npm run lint --prefix apps/web`, `npm run test --prefix apps/web` (vitest).
- `arena doctor` checks docker + sandbox exec (`cmd /C echo ok` on Windows) and prints `ARENA_API_URL`.
- Copy `.env.example` to `.env` for API/compose settings (`PORT`, `ARENA_MAX_CONCURRENT`, `DATABASE_URL`, `REDIS_URL`, S3 vars).

## Architecture (what's real vs spec)

- Rust workspace, 13 crates under `crates/arena-*`; entrypoints: `crates/arena-cli/src/main.rs`, `crates/arena-api/src/main.rs` (+ `lib.rs` router), `apps/web` (Next.js 14, talks to API only).
- Spec of record: `AGENTARENA.md` (§6 crate boundaries, §5 runtime flow). Update spec first when behavior changes (`CONTRIBUTING.md`).
- Crate direction: `arena-core` ← task/events/agent/environment/evaluator/artifacts ← `arena-runner` ← `arena-scheduler` ← `arena-api` ← `arena-cli`. `arena-storage`/`arena-observability` are adapters consumed upward, never by `core`.
- `arena-core` is pure: no Axum/SQLx/bollard/Redis/HTTP/CLI/fs paths. `unsafe_code = forbid`, `missing_docs = warn` (root `Cargo.toml`).

## MVP gotchas (will bite you)

- Local CLI/API run on `MemoryEventBus` + `InMemoryRunRepository` + `LocalArtifactStore(./artifacts)` — Postgres/Redis/MinIO in `docker-compose.yml` are provisioned but **not wired** yet. Run history = `./artifacts/<run-uuid>/` (`evaluation.json`, `trajectory.jsonl`, `diff.patch`, `agent-stdout.log`); `runs`/`inspect`/`export` read from there, not a DB.
- `default_sandbox()` prefers Docker when daemon reachable, else `LocalSandbox`. But `DockerSandbox::exec` currently **delegates to local execution** (see `arena-environment/src/lib.rs`, exec streaming lands later) — eval commands run on host even with Docker up.
- `arena init` creates gitignored runtime dirs (`artifacts/`, `work/`, `exports/`); never commit them. Demo scores are infra validation only — never present as benchmark claims.
- Demo tasks: `demo-001/002/005` pass, `demo-fail-003/004` fail (failure path). Demo agent is deterministic, no paid APIs in CI.

## Task YAML + safety

- Shape: `version`, `task.{id,title,category,difficulty}`, `environment.image`, `prompt`, `constraints`, `limits.timeout_seconds`, `evaluation.{commands[], checks[]}`. See `benchmarks/demo/demo-001.yaml`.
- Validator rejects: `..`, absolute check paths, files >256KB, dangerous patterns (`rm -rf /`, `mkfs`, fork bombs) — test both pass and fail fixtures when touching `arena-task` or evaluator.
- Treat agents as malicious: sandbox gets no host secrets (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `AWS_SECRET_ACCESS_KEY`, `GITHUB_TOKEN` stripped), non-root, `network_mode: none` by default, artifacts capped (filename sanitized, 64MB). `LocalSandbox` = demo/tests only, never for untrusted code. Evaluator tampering → `INVALID_RUN`, never a pass. No hard-coded scores.
