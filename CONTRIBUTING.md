# Contributing

Rust-first infrastructure project. Correctness > Security > Reproducibility > Reliability > Extensibility > Performance > Polish.

## Rules

- Respect crate boundaries (`AGENTARENA.md` §6). `arena-core` stays pure. No Axum/SQLx/Docker in core. Web talks to API only.
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace` must pass.
- No hard-coded scores, no fake execution presented as real.
- Demo agent stays deterministic, no paid APIs in CI.
- Update spec first when behavior changes.

## Quickstart

```powershell
docker compose up -d
cargo build --workspace
cargo run -p arena-cli -- init
cargo run -p arena-cli -- task validate benchmarks/demo/demo-001.yaml
cargo run -p arena-cli -- run --agent demo --task benchmarks/demo/demo-001.yaml
```
