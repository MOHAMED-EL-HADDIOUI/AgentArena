# Security

AgentArena executes untrusted agent code. Treat agents as malicious by default.

MVP isolation:
- Docker (non-root `nobody`/`arena`, restricted mounts, no host FS, resource limits, timeout, `network_mode: none` by default, cleanup guard on success/fail/cancel).
- No host secrets in sandbox env (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `AWS_SECRET_ACCESS_KEY`, `GITHUB_TOKEN` stripped).
- Task YAML validated: no `..`, no absolute check paths, 256KB limit, dangerous eval patterns blocked (`rm -rf /`, `mkfs`, fork bomb).
- Artifacts: filename sanitized, 64MB cap, no `..`/`/` listings.
- Evaluator tampering → `INVALID_RUN`/`TEST_FAILURE`, never a passing score.

Residual risks (honest):
- Docker ≠ strong sandbox (no gVisor/Firecracker in MVP). Don't run hostile agents on sensitive hosts.
- Local fallback (`LocalSandbox`) runs processes on host — demo/tests only, never for untrusted agents in production. Use Docker + `docker compose up -d` for real runs.
- No auth/RBAC/rate-limiting in MVP (Phase 4). Don't expose API publicly.

Report issues via GitHub Security Advisories. Do not post exploits publicly.
