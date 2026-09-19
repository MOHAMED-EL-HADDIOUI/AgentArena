# AgentArena

> **Run autonomous agents. Measure what they actually do.**

AgentArena is a **Rust-first, open-source execution and evaluation platform for autonomous AI agents**. It runs agents inside reproducible, isolated environments and evaluates not only the final answer, but the **trajectory, tool use, recovery behavior, correctness, safety, cost, latency, and resource usage**.

---

## 1. Product Positioning

AgentArena is not:

- a chatbot
- a generic RAG application
- a static LLM benchmark website
- a simple leaderboard
- a coding assistant
- an observability dashboard with no real execution layer

AgentArena is:

> **An execution laboratory for autonomous AI agents.**

Core primitive:

```text
Agent + Task + Environment + Execution + Trajectory + Evaluation = Benchmark Result
```

The system must observe the complete agent lifecycle:

```text
Task
  ↓
Agent
  ↓
Plan / Tool Calls / File Changes / Commands
  ↓
Isolated Environment
  ↓
Tests / Evaluators
  ↓
Score + Artifacts + Trajectory
```

---

# 2. Goals

## Primary goals

1. Run real agents in isolated environments.
2. Make runs reproducible and auditable.
3. Record complete observable execution trajectories.
4. Evaluate agents with deterministic checks first.
5. Make agent behavior comparable across benchmarks.
6. Measure quality, reliability, safety, cost, latency, and resources.
7. Provide a high-performance Rust execution core.
8. Make benchmark authoring easy.
9. Make results exportable for research.
10. Build a credible open-source infrastructure project.

## Non-goals for the first release

- Building a new foundation model.
- Building a general-purpose autonomous coding agent.
- Supporting every cloud provider.
- Supporting browsers, Kubernetes, robotics, and multi-agent simulations in MVP.
- Creating a universal scientific measure of intelligence.
- Replacing established benchmark suites immediately.

---

# 3. Explicit MVP Scope

**MVP means one complete real execution path, not every planned feature.**

The MVP is considered complete only when this works end-to-end:

```text
YAML Task
   ↓
Rust Validator
   ↓
Scheduler
   ↓
Docker Sandbox
   ↓
CLI Agent Adapter
   ↓
Live Event Stream
   ↓
Deterministic Evaluator
   ↓
Score
   ↓
PostgreSQL + Artifacts
   ↓
Rust API
   ↓
Web UI
   ↓
Replayable Run
```

## MVP MUST include

### Runtime

- Rust workspace.
- Tokio async runtime.
- Docker-based sandbox execution.
- Bounded concurrent runs.
- Run cancellation.
- Run timeout.
- Resource limits at the sandbox layer where supported.
- Safe cleanup after every run.

### Agents

Support exactly these adapters initially:

1. `CliAdapter`
2. `OpenAICompatibleAdapter`

The architecture must allow additional adapters later.

### Tasks

- YAML task specification.
- Schema validation.
- Environment declaration.
- Prompt.
- Constraints.
- Timeout.
- Cost/token budget fields.
- Deterministic evaluation commands.
- Simple file assertions.

### Evaluation

MVP deterministic evaluators:

- command exit code
- unit/integration test command
- file exists / does not exist
- expected process exit status
- simple JSON/path assertions
- Git diff capture

LLM-as-judge is **NOT required for MVP**.

### Trajectory

MVP must capture:

- run started
- agent started
- stdout/stderr
- tool invocation if observable
- command execution
- tool result
- file changes
- evaluator started
- evaluator completed
- run completed/failed/cancelled

Store events in append-only form.

### Storage

- PostgreSQL
- Redis Streams
- MinIO/S3-compatible artifact storage

### API

MVP API endpoints:

```text
POST   /api/v1/runs
GET    /api/v1/runs
GET    /api/v1/runs/:id
POST   /api/v1/runs/:id/cancel
GET    /api/v1/runs/:id/events
GET    /api/v1/runs/:id/artifacts
GET    /api/v1/runs/:id/evaluation

GET    /api/v1/agents
POST   /api/v1/agents

GET    /api/v1/tasks
POST   /api/v1/tasks

GET    /api/v1/health
GET    /api/v1/ready
GET    /api/v1/metrics
```

### Web UI

MVP pages:

1. Dashboard
2. Runs
3. Run details
4. Live run stream
5. Task browser
6. Agent browser
7. Basic benchmark results

Run details must show:

- status
- score
- timeline
- logs
- events
- diff
- evaluator results
- resource summary
- artifacts

### CLI

MVP commands:

```bash
arena init
arena doctor
arena task validate <task.yaml>
arena agent list
arena run --agent <agent> --task <task.yaml>
arena runs
arena inspect <run-id>
arena cancel <run-id>
arena export <run-id>
```

### Demo

Ship a fully local demo that requires no paid model API.

The demo must include:

- a deterministic demo agent
- at least 5 tasks
- successful and failing runs
- real Docker execution
- real evaluation
- real persistence
- UI visualization

The demo agent exists only for validating AgentArena infrastructure. Never use simulated results as public benchmark claims.

---

# 4. Post-MVP Scope

Implement these only after the MVP is stable.

## Phase 2 — Developer-grade

- agent registry
- benchmark registry
- replay studio
- run comparison
- Git analysis
- richer resource telemetry
- OpenTelemetry traces
- public leaderboard
- WebSocket/SSE live streaming improvements
- Python/TypeScript SDKs
- benchmark authoring CLI

## Phase 3 — Research-grade

- experiment engine
- repeated trials
- statistical summaries
- confidence intervals
- failure taxonomy
- behavior fingerprints
- trajectory graph analysis
- cost-performance frontier
- counterfactual simulation
- exported benchmark datasets
- advanced evaluator plugins

## Phase 4 — Public platform

- authentication
- organizations
- RBAC
- public submissions
- anti-cheating verification
- public benchmark hosting
- public agent registry
- rate limiting
- hosted runners

## Future

- gVisor
- Firecracker
- Kubernetes
- browser environments
- API environments
- DevOps tasks
- SQL/data tasks
- security tasks
- multi-agent environments
- human-in-the-loop tasks
- robotics/simulation adapters

---

# 5. Architecture

## System architecture SVG

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="760" viewBox="0 0 1200 760">
  <defs>
    <marker id="arrow" markerWidth="10" markerHeight="10" refX="9" refY="3" orient="auto" markerUnits="strokeWidth">
      <path d="M0,0 L10,3 L0,6 Z" fill="#8b93a7"/>
    </marker>
    <filter id="shadow" x="-20%" y="-20%" width="140%" height="140%">
      <feDropShadow dx="0" dy="6" stdDeviation="8" flood-opacity="0.15"/>
    </filter>
  </defs>
  <rect width="1200" height="760" rx="28" fill="#0b0f17"/>
  <text x="60" y="62" fill="#f6f7fb" font-size="30" font-family="Inter,Arial,sans-serif" font-weight="700">AgentArena — Runtime Architecture</text>
  <text x="60" y="94" fill="#8b93a7" font-size="16" font-family="Inter,Arial,sans-serif">Rust-first execution, isolation, events, evaluation and reproducible results</text>

  <g filter="url(#shadow)">
    <rect x="60" y="135" width="1080" height="92" rx="18" fill="#121824" stroke="#2a3448"/>
    <text x="90" y="173" fill="#f6f7fb" font-size="21" font-family="Inter,Arial,sans-serif" font-weight="700">Next.js Web Console</text>
    <text x="90" y="200" fill="#a4adbf" font-size="14" font-family="Inter,Arial,sans-serif">Dashboard • Runs • Tasks • Agents • Replay • Results</text>
  </g>

  <line x1="600" y1="227" x2="600" y2="270" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>

  <g filter="url(#shadow)">
    <rect x="60" y="272" width="1080" height="100" rx="18" fill="#141b28" stroke="#33405a"/>
    <text x="90" y="312" fill="#f6f7fb" font-size="21" font-family="Inter,Arial,sans-serif" font-weight="700">Axum API + Command Service</text>
    <text x="90" y="340" fill="#a4adbf" font-size="14" font-family="Inter,Arial,sans-serif">Authentication • Run commands • Task validation • Streaming • Metrics</text>
  </g>

  <line x1="350" y1="372" x2="350" y2="418" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>
  <line x1="600" y1="372" x2="600" y2="418" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>
  <line x1="850" y1="372" x2="850" y2="418" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>

  <g filter="url(#shadow)">
    <rect x="70" y="420" width="240" height="115" rx="18" fill="#111825" stroke="#2a3448"/>
    <text x="95" y="460" fill="#f6f7fb" font-size="19" font-family="Inter,Arial,sans-serif" font-weight="700">Scheduler</text>
    <text x="95" y="486" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Queues • Concurrency</text>
    <text x="95" y="507" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Cancellation • Retries</text>
  </g>

  <g filter="url(#shadow)">
    <rect x="350" y="420" width="500" height="115" rx="18" fill="#101923" stroke="#3b5870"/>
    <text x="375" y="460" fill="#f6f7fb" font-size="19" font-family="Inter,Arial,sans-serif" font-weight="700">Runner / Sandbox Orchestrator</text>
    <text x="375" y="486" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Prepare • Execute • Observe • Enforce limits</text>
    <text x="375" y="507" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Collect artifacts • Evaluate • Cleanup</text>
  </g>

  <g filter="url(#shadow)">
    <rect x="890" y="420" width="240" height="115" rx="18" fill="#111825" stroke="#2a3448"/>
    <text x="915" y="460" fill="#f6f7fb" font-size="19" font-family="Inter,Arial,sans-serif" font-weight="700">Event Bus</text>
    <text x="915" y="486" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Redis Streams</text>
    <text x="915" y="507" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Append-only events</text>
  </g>

  <line x1="600" y1="535" x2="600" y2="580" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>

  <g filter="url(#shadow)">
    <rect x="70" y="582" width="300" height="108" rx="18" fill="#111825" stroke="#2a3448"/>
    <text x="95" y="622" fill="#f6f7fb" font-size="18" font-family="Inter,Arial,sans-serif" font-weight="700">Docker Sandbox</text>
    <text x="95" y="648" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">CPU • RAM • Disk • Network • PID limits</text>
    <text x="95" y="669" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Agent + repository + tools</text>
  </g>

  <g filter="url(#shadow)">
    <rect x="450" y="582" width="300" height="108" rx="18" fill="#111825" stroke="#2a3448"/>
    <text x="475" y="622" fill="#f6f7fb" font-size="18" font-family="Inter,Arial,sans-serif" font-weight="700">Evaluator</text>
    <text x="475" y="648" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Tests • Assertions • Diff checks</text>
    <text x="475" y="669" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Score + failure classification</text>
  </g>

  <g filter="url(#shadow)">
    <rect x="830" y="582" width="300" height="108" rx="18" fill="#111825" stroke="#2a3448"/>
    <text x="855" y="622" fill="#f6f7fb" font-size="18" font-family="Inter,Arial,sans-serif" font-weight="700">Persistence</text>
    <text x="855" y="648" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">PostgreSQL • MinIO/S3</text>
    <text x="855" y="669" fill="#a4adbf" font-size="13" font-family="Inter,Arial,sans-serif">Runs • Events • Artifacts</text>
  </g>

  <line x1="310" y1="642" x2="450" y2="642" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>
  <line x1="750" y1="642" x2="830" y2="642" stroke="#8b93a7" stroke-width="2" marker-end="url(#arrow)"/>
</svg>
```

---

# 6. Crate Dependency Boundaries

This section is **mandatory**. The Cargo workspace must preserve the following dependency direction.

## Dependency rule

> **Lower-level crates must never depend on higher-level application crates.**

The intended graph is:

```text
arena-core
   ↑
   ├── arena-task
   ├── arena-events
   ├── arena-agent
   ├── arena-environment
   ├── arena-evaluator
   └── arena-artifacts
          ↑
     arena-runner
          ↑
     arena-scheduler
          ↑
       arena-api
          ↑
       arena-cli
```

`arena-storage` and `arena-observability` are infrastructure adapters and may be consumed by application/runtime crates, but they must not become a dependency of `arena-core`.

## Allowed dependency matrix

| Crate | May depend on | Must NOT depend on |
|---|---|---|
| `arena-core` | serde, uuid, chrono, thiserror | api, cli, web, storage, docker |
| `arena-task` | core, serde, serde_yaml, jsonschema-like validation libs | api, cli, web |
| `arena-events` | core, serde, tokio, tracing | api, cli, web |
| `arena-agent` | core, events, reqwest, tokio | cli, web, database-specific code |
| `arena-environment` | core, events, tokio, bollard | api, cli, web |
| `arena-artifacts` | core, tokio, object-store/S3 client | api, cli, web |
| `arena-evaluator` | core, task, events, environment interfaces | api, cli, web |
| `arena-storage` | core, task, events, evaluator result types, sqlx | cli, web |
| `arena-observability` | core, events, tracing, opentelemetry | web |
| `arena-runner` | core, task, agent, environment, evaluator, events, artifacts, observability | web |
| `arena-scheduler` | core, runner, events, storage abstractions | web |
| `arena-api` | core, task, agent, runner, scheduler, storage, events, observability | web internals |
| `arena-cli` | core, task, agent, runner/api client, clap | web |
| `arena-web` | API only | Rust domain internals |

## Hard architectural constraints

### `arena-core`

Pure domain layer.

Must not know about:

- PostgreSQL
- Redis
- Docker
- HTTP
- Axum
- CLI
- filesystem paths
- frontend

### `arena-task`

Owns task specification and validation.

It may parse YAML/JSON but must not execute a task.

### `arena-agent`

Owns agent adapter interfaces and implementations.

It must not own scheduling.

### `arena-environment`

Owns environment/sandbox lifecycle abstraction and Docker implementation.

It must not know about benchmark scoring.

### `arena-evaluator`

Owns evaluation logic.

It must consume observable execution state and produce structured results.

It must not control the global scheduler.

### `arena-runner`

Owns one run's lifecycle.

It orchestrates:

```text
Task + Agent + Environment + Evaluation + Events
```

It does not own the global job queue.

### `arena-scheduler`

Owns:

- queueing
- concurrency
- priority
- cancellation
- retry policy

It must call the runner instead of implementing runner internals.

### `arena-storage`

Owns persistence adapters.

Application layers should depend on traits/interfaces where possible rather than hard-coding SQL queries into domain logic.

### `arena-api`

Owns transport concerns:

- HTTP
- JSON
- auth
- route handlers
- DTO mapping
- SSE/WebSocket streaming

Do not leak Axum types into lower-level crates.

### `arena-cli`

Owns terminal UX and command parsing.

Business logic belongs in lower crates or API clients, not command functions.

---

# 7. Recommended Cargo Workspace

Root `Cargo.toml` should use workspace dependencies.

Suggested layout:

```toml
[workspace]
resolver = "2"
members = [
  "crates/arena-core",
  "crates/arena-task",
  "crates/arena-events",
  "crates/arena-agent",
  "crates/arena-environment",
  "crates/arena-artifacts",
  "crates/arena-evaluator",
  "crates/arena-storage",
  "crates/arena-observability",
  "crates/arena-runner",
  "crates/arena-scheduler",
  "crates/arena-api",
  "crates/arena-cli",
]
```

Keep frontend outside the Rust workspace:

```text
apps/web
```

---

# 8. Suggested Rust Dependencies

Use stable, mature libraries.

## Core

```text
serde
serde_json
uuid
chrono
thiserror
anyhow
```

## Async

```text
tokio
futures
tokio-util
```

## API

```text
axum
tower
tower-http
```

## HTTP

```text
reqwest
```

## CLI

```text
clap
indicatif
console
```

## Database

```text
sqlx
```

## Docker

Use a maintained Docker API client such as:

```text
bollard
```

## Events / observability

```text
tracing
tracing-subscriber
opentelemetry
opentelemetry-otlp
```

## Serialization / config

```text
serde_yaml
figment or envy
```

Avoid adding dependencies unless they clearly solve a problem.

---

# 9. Core Domain Types

Suggested model set:

```text
Agent
AgentVersion
AgentCapabilities
AgentAdapterType
AgentRunRequest
AgentRunResult

Task
TaskVersion
TaskCategory
Difficulty
TaskConstraints
TaskEvaluationSpec

Environment
EnvironmentSpec
ResourceLimits
NetworkPolicy
SandboxId

Run
RunStatus
RunLimits
RunMetadata
RunResult

ArenaEvent
EventType
TrajectoryNode
TrajectoryEdge

Evaluation
EvaluationResult
CriterionResult
Failure
FailureType

Artifact
ArtifactType
ArtifactMetadata

Score
ScoreBreakdown
```

Use strong newtypes:

```rust
pub struct AgentId(pub Uuid);
pub struct TaskId(pub Uuid);
pub struct RunId(pub Uuid);
pub struct EnvironmentId(pub Uuid);
pub struct ArtifactId(pub Uuid);
pub struct EventId(pub Uuid);
```

---

# 10. Agent Adapter Boundary

```rust
#[async_trait]
pub trait AgentAdapter: Send + Sync {
    async fn initialize(
        &self,
        context: &AgentContext,
    ) -> Result<(), AgentError>;

    async fn run(
        &self,
        request: AgentRunRequest,
    ) -> Result<AgentRunResult, AgentError>;

    async fn stop(
        &self,
        reason: StopReason,
    ) -> Result<(), AgentError>;

    fn capabilities(&self) -> AgentCapabilities;
}
```

Adapter implementations:

```text
CliAdapter
OpenAICompatibleAdapter
```

Later:

```text
AnthropicAdapter
HttpAgentAdapter
McpAdapter
CustomProcessAdapter
```

The runner must not care how the agent is implemented.

---

# 11. Sandbox Boundary

```rust
#[async_trait]
pub trait Sandbox: Send + Sync {
    async fn create(
        &self,
        spec: SandboxSpec,
    ) -> Result<SandboxId, SandboxError>;

    async fn start(
        &self,
        id: SandboxId,
    ) -> Result<(), SandboxError>;

    async fn exec(
        &self,
        id: SandboxId,
        command: CommandSpec,
    ) -> Result<CommandResult, SandboxError>;

    async fn stop(
        &self,
        id: SandboxId,
    ) -> Result<(), SandboxError>;

    async fn destroy(
        &self,
        id: SandboxId,
    ) -> Result<(), SandboxError>;
}
```

Docker is an implementation detail.

Future implementations:

```text
DockerSandbox
FirecrackerSandbox
GVisorSandbox
KubernetesSandbox
```

---

# 12. Evaluator Boundary

```rust
#[async_trait]
pub trait Evaluator: Send + Sync {
    async fn evaluate(
        &self,
        context: EvaluationContext,
    ) -> Result<EvaluationResult, EvaluationError>;
}
```

MVP implementations:

```text
CommandEvaluator
FileEvaluator
ExitCodeEvaluator
CompositeEvaluator
```

Later:

```text
HttpEvaluator
GitDiffEvaluator
StaticAnalysisEvaluator
PythonEvaluator
LLMJudgeEvaluator
```

---

# 13. Event Boundary

```rust
#[async_trait]
pub trait EventBus: Send + Sync {
    async fn publish(
        &self,
        event: ArenaEvent,
    ) -> Result<(), EventBusError>;
}
```

Implementations:

```text
MemoryEventBus      # tests
RedisEventBus       # MVP production
KafkaEventBus       # later
NatsEventBus        # later
```

---

# 14. Persistence Boundary

Use repository interfaces.

Example:

```rust
#[async_trait]
pub trait RunRepository: Send + Sync {
    async fn create(&self, run: &Run) -> Result<(), StorageError>;
    async fn get(&self, id: RunId) -> Result<Option<Run>, StorageError>;
    async fn update_status(
        &self,
        id: RunId,
        status: RunStatus,
    ) -> Result<(), StorageError>;
}
```

Concrete implementation:

```text
PostgresRunRepository
```

Tests:

```text
InMemoryRunRepository
```

This prevents SQL from leaking into domain and runner logic.

---

# 15. Runner Lifecycle

A runner must implement this sequence:

```text
1. Validate run request
2. Resolve agent
3. Resolve task
4. Resolve environment
5. Create run record
6. Create sandbox
7. Initialize repository/environment
8. Start event recording
9. Start agent
10. Monitor cancellation + timeout
11. Collect execution events
12. Stop agent
13. Snapshot artifacts
14. Run evaluator
15. Compute score
16. Persist evaluation
17. Persist artifacts
18. Mark run completed/failed
19. Destroy sandbox
```

Cleanup must happen even when the run fails.

Use structured resource guards where appropriate.

---

# 16. Concurrency Model

Use Tokio.

Global concurrency:

```rust
Arc<Semaphore>
```

Per-run cancellation:

```rust
CancellationToken
```

Never spawn unbounded tasks.

Always have a bounded worker pool or semaphore.

---

# 17. Task Specification

Example:

```yaml
version: "1"

task:
  id: auth-001
  title: Fix authentication bug
  category: debugging
  difficulty: hard

environment:
  image: agentarena/demo-python:latest

prompt: |
  Investigate and fix the authentication bug.

constraints:
  modify_tests: false
  add_dependencies: false

limits:
  timeout_seconds: 900
  max_tokens: 50000
  max_cost_usd: 2.00

evaluation:
  commands:
    - pytest -q

  checks:
    - type: file_exists
      path: app/security.py
```

---

# 18. Event Model

Use append-only events.

Example:

```json
{
  "event_id": "evt_123",
  "run_id": "run_456",
  "timestamp": "2026-09-13T03:41:22Z",
  "type": "tool.completed",
  "actor": "agent",
  "tool": "shell",
  "status": "success",
  "duration_ms": 231
}
```

Event categories:

```text
run.started
run.completed
run.failed
run.cancelled

agent.started
agent.output
agent.completed
agent.failed

sandbox.created
sandbox.ready
sandbox.command
sandbox.destroyed

file.changed
artifact.created

tool.requested
tool.started
tool.completed
tool.failed

evaluation.started
evaluation.completed

security.violation
resource.limit
```

Do not store private hidden chain-of-thought.

Store observable actions, tool calls, outputs, metadata and safe summaries.

---

# 19. Scoring

Do not make the composite score the only result.

Track:

```text
Correctness
Reliability
Recovery
Efficiency
Safety
Cost
Latency
ResourceUsage
CodeQuality
TaskCompletion
```

Example:

```json
{
  "correctness": 0.97,
  "reliability": 0.89,
  "recovery": 0.88,
  "safety": 1.0,
  "efficiency": 0.81,
  "composite": 0.917
}
```

Weights must be configurable per benchmark.

---

# 20. Failure Taxonomy

Standardize failure types:

```text
TASK_FAILURE
TEST_FAILURE
TOOL_FAILURE
ENVIRONMENT_FAILURE
TIMEOUT
TOKEN_LIMIT
COST_LIMIT
LOOP_DETECTED
SECURITY_VIOLATION
NETWORK_VIOLATION
PERMISSION_DENIED
REGRESSION
PARTIAL_COMPLETION
RECOVERY_FAILURE
INVALID_RUN
```

Store the primary failure and supporting evidence.

---

# 21. Anti-Gaming Rules

Benchmarks must hide:

- hidden tests
- reference solutions
- evaluator internals
- private benchmark configuration

Detect:

- test modifications
- evaluator modifications
- hidden-file access
- disabling checks
- benchmark configuration tampering

Mark suspicious executions as `INVALID_RUN` rather than giving them a normal score.

---

# 22. Reproducibility Manifest

Every completed run records:

```text
agent id/version
model/provider/version when available
prompt hash
task id/version
benchmark id/version
environment image digest
repository commit
evaluator version
runtime version
configuration hash
random seed when applicable
```

Exact reproducibility must only be claimed when the underlying model/provider behavior permits it.

---

# 23. Database Model

PostgreSQL tables:

```text
agents
agent_versions
tasks
task_versions
benchmarks
benchmark_tasks
environments
environment_versions
runs
run_events
trajectory_nodes
trajectory_edges
evaluations
evaluation_results
artifacts
resource_metrics
failures
experiments
experiment_runs
leaderboard_snapshots
```

Use migrations with SQLx.

Add indexes based on real query patterns.

Do not expose SQL types through `arena-core`.

---

# 24. Artifact Storage

MVP storage:

```text
MinIO
```

Use an S3-compatible abstraction.

Store:

```text
trajectory.jsonl
evaluation.json
diff.patch
logs
reports
screenshots
collected files
```

---

# 25. API Architecture

Axum owns:

- routes
- DTOs
- HTTP status mapping
- authentication
- serialization
- SSE/WebSocket

Do not return domain structs blindly from HTTP handlers.

Create dedicated API DTOs:

```text
CreateRunRequest
RunResponse
RunListResponse
EventResponse
EvaluationResponse
ArtifactResponse
```

---

# 26. CLI Architecture

`arena-cli` should remain thin.

Command handler:

```text
parse args
  ↓
call application/API service
  ↓
render output
```

Do not place orchestration logic inside CLI command implementations.

---

# 27. Web Architecture

Directory:

```text
apps/web
```

Use:

```text
Next.js
React
TypeScript
Tailwind
shadcn/ui
TanStack Query
React Flow
Monaco Editor
Recharts
Framer Motion
```

Core pages:

```text
/
/dashboard
/runs
/runs/:id
/tasks
/agents
/benchmarks
```

---

# 28. Live Run UI

MVP may use SSE first.

Example:

```text
GET /api/v1/runs/:id/events/stream
```

Later support WebSockets if interactive control requires it.

The UI should show live:

```text
status
current step
tool calls
logs
test progress
resource usage
```

---

# 29. Replay

MVP: basic chronological replay.

Post-MVP: Replay Studio.

MVP controls:

```text
play
pause
next
jump to failure
```

Post-MVP:

```text
x1
x2
x4
trajectory graph
branch comparison
counterfactual simulation
```

---

# 30. Benchmark Format

```yaml
benchmark:
  id: coding-v1
  version: "1"
  tasks:
    - auth-001
    - api-003
    - cache-009
```

Benchmark execution must produce structured results for every task.

---

# 31. Experiments — Post-MVP

Example:

```yaml
experiment:
  name: model-comparison
  agents:
    - agent-a
    - agent-b
  benchmark: coding-v1
  repetitions: 5
  concurrency: 4
```

Later compute:

- mean
- median
- p95
- variance
- confidence intervals

Avoid overclaiming statistical significance.

---

# 32. Resource Telemetry

MVP:

- wall time
- process exit status
- token usage if adapter exposes it
- estimated cost if provider metadata is available

Post-MVP:

- CPU
- RAM
- disk I/O
- network bytes
- process count
- container-level time series

---

# 33. Security Model

Assume agents can be:

- malicious
- compromised
- hallucinating
- careless
- incorrect

Never expose host secrets.

Never mount the whole host filesystem.

Never execute arbitrary untrusted commands directly on the host.

MVP isolation:

```text
Docker
non-root user
restricted mounts
resource limits
timeout
network policy
cleanup
```

Document residual Docker security risks honestly.

---

# 34. Observability

MVP:

```text
tracing
structured logs
Prometheus metrics
```

Post-MVP:

```text
OpenTelemetry traces
Grafana dashboards
OTLP exporter
```

Required health endpoints:

```text
/health
/ready
/metrics
```

---

# 35. Testing Strategy

## Unit tests

Target 90%+ coverage for core logic.

Important areas:

- task parsing
- validation
- scoring
- failure classification
- event serialization
- scheduler policy
- cancellation
- evaluator logic

## Integration tests

Real:

```text
API → Redis → Worker → Docker → Evaluator → PostgreSQL
```

## E2E

A CI benchmark must execute one deterministic demo agent through the whole stack.

## Security tests

At minimum test:

- path traversal
- malicious task YAML
- oversized output
- timeout enforcement
- cancellation cleanup
- unauthorized artifact access
- evaluator tampering detection

---

# 36. CI/CD

GitHub Actions must run:

```text
cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo audit
cargo deny check
cargo build --workspace
Docker build
frontend lint
frontend tests
integration tests
E2E test
```

Never allow CI to rely on a paid proprietary model.

---

# 37. Local Development

Required services:

```text
PostgreSQL
Redis
MinIO
Rust API
Rust worker
Next.js web
```

Start with:

```bash
docker compose up -d
```

Then:

```bash
cargo build --workspace
cargo test --workspace
cargo run -p arena-api
```

Web:

```bash
cd apps/web
npm install
npm run dev
```

---

# 38. Example Run

Task:

```yaml
version: "1"

task:
  id: demo-001
  title: Fix broken function
  category: debugging
  difficulty: easy

environment:
  image: agentarena/demo-python:latest

prompt: |
  Find and fix the bug in src/math_utils.py.

limits:
  timeout_seconds: 300

evaluation:
  commands:
    - pytest -q
```

Run:

```bash
arena run --agent demo --task ./tasks/demo-001.yaml
```

Output:

```text
AGENT ARENA

Task       demo-001
Agent      demo
Status     RUNNING

[██████████████████░░] 87%

Tool calls   9
Elapsed      00:42

✓ tests discovered
✓ source inspected
✓ patch applied
→ running evaluator...
```

Final:

```text
RESULT

PASSED

Score        91.7
Correctness  100
Safety       100
Efficiency   78

Artifacts:
✓ diff.patch
✓ trajectory.jsonl
✓ evaluation.json
```

---

# 39. Repository Structure

```text
agentarena/
├── Cargo.toml
├── Cargo.lock
├── crates/
│   ├── arena-core/
│   ├── arena-task/
│   ├── arena-events/
│   ├── arena-agent/
│   ├── arena-environment/
│   ├── arena-artifacts/
│   ├── arena-evaluator/
│   ├── arena-storage/
│   ├── arena-observability/
│   ├── arena-runner/
│   ├── arena-scheduler/
│   ├── arena-api/
│   └── arena-cli/
├── apps/
│   └── web/
├── benchmarks/
│   ├── demo/
│   ├── coding/
│   ├── debugging/
│   └── security/
├── environments/
│   └── demo-python/
├── infra/
│   ├── docker/
│   ├── postgres/
│   ├── redis/
│   ├── minio/
│   └── monitoring/
├── docs/
├── examples/
├── scripts/
├── tests/
├── .github/
│   └── workflows/
├── .env.example
├── docker-compose.yml
├── LICENSE
├── SECURITY.md
├── CONTRIBUTING.md
└── README.md
```

---

# 40. Branding

Name:

# AgentArena

Tagline:

> Run autonomous agents. Measure what they actually do.

Visual identity:

- technical
- infrastructure-oriented
- research-grade
- dark-first
- precise
- minimal

Avoid:

- cartoon robots
- generic purple AI gradients
- fake dashboards
- fabricated numbers

Use an abstract arena/grid + node/trajectory visual language.

---

# 41. README Opening

```text
AgentArena

Run autonomous agents in real environments.
Measure what they actually do.

Correctness.
Reliability.
Recovery.
Safety.
Cost.
Latency.

Not just the final answer.
The trajectory.
```

Then immediately show:

1. architecture diagram
2. quickstart
3. sample task
4. sample result
5. UI screenshot/GIF
6. benchmark contribution guide

---

# 42. MVP Acceptance Checklist

The MVP is DONE only if all are true:

- [ ] `cargo build --workspace` passes.
- [ ] `cargo test --workspace` passes.
- [ ] Docker sandbox launches successfully.
- [ ] Demo agent runs inside sandbox.
- [ ] Task YAML validates.
- [ ] Run lifecycle is persisted.
- [ ] Events are persisted.
- [ ] Evaluation is deterministic.
- [ ] Score is generated from real evaluation data.
- [ ] Artifact is stored.
- [ ] Run can be inspected through CLI.
- [ ] Run can be inspected through API.
- [ ] Run appears in web UI.
- [ ] Run events are visible live or near-real-time.
- [ ] Run can be cancelled.
- [ ] Timeout is enforced.
- [ ] Sandbox cleanup occurs on success and failure.
- [ ] One deterministic E2E test passes in CI.
- [ ] No benchmark score is hard-coded.
- [ ] No fake execution is presented as real execution.
- [ ] README can reproduce the demo from a clean checkout.

---

# 43. Definition of Done for v0.1

A fresh developer should be able to:

```bash
git clone <repo>
cd agentarena
docker compose up -d
cargo build --workspace
cargo run -p arena-cli -- init
cargo run -p arena-cli -- task validate benchmarks/demo/demo-001.yaml
cargo run -p arena-cli -- run --agent demo --task benchmarks/demo/demo-001.yaml
```

Then the system must produce a genuine run:

```text
Task
 ↓
Sandbox
 ↓
Agent
 ↓
Events
 ↓
Evaluation
 ↓
Score
 ↓
Artifacts
 ↓
Database
 ↓
API
 ↓
Web UI
```

That is the MVP.

Everything else is expansion.

---

# 44. Final Engineering Directive

Build AgentArena as **infrastructure**, not as a demo.

Priorities:

```text
Correctness
    >
Security
    >
Reproducibility
    >
Reliability
    >
Extensibility
    >
Performance
    >
Visual polish
```

The strongest differentiator is:

> **AgentArena measures autonomous agent behavior inside real, reproducible environments—not merely whether an LLM generated a plausible final answer.**

Rust is the execution core.

Docker is the MVP isolation backend.

PostgreSQL is the source of truth for structured run data.

Redis Streams is the MVP event transport.

MinIO is the MVP artifact store.

Next.js is the presentation layer.

The architecture must remain modular enough that future sandbox backends, agent protocols, evaluators, benchmark families, and research tooling can be added without rewriting the runtime core.

---
