use arena_artifacts::LocalArtifactStore;
use arena_environment::default_sandbox;
use arena_events::MemoryEventBus;
use arena_runner::{Runner, RunnerConfig};
use arena_scheduler::Scheduler;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Parser)]
#[command(name = "arena", version, about = "AgentArena CLI")]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
    #[arg(long, global = true)]
    api_url: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    Init,
    Doctor,
    Task {
        #[command(subcommand)]
        sub: TaskCmd,
    },
    Agent {
        #[command(subcommand)]
        sub: AgentCmd,
    },
    Run {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: PathBuf,
    },
    Runs,
    Inspect {
        run_id: String,
    },
    Cancel {
        run_id: String,
    },
    Export {
        run_id: String,
        #[arg(long, default_value = "./exports")]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum TaskCmd {
    Validate { file: PathBuf },
}

#[derive(Subcommand)]
enum AgentCmd {
    List,
}

fn local_stack() -> (Arc<Runner>, Arc<Scheduler>) {
    let sandbox = default_sandbox();
    let events: Arc<dyn arena_events::EventBus> = Arc::new(MemoryEventBus::default());
    let runner = Arc::new(Runner::with_repos(
        RunnerConfig::default(),
        Arc::new(arena_storage::InMemoryRunRepository::default()),
        events,
        sandbox,
        Arc::new(LocalArtifactStore::new("./artifacts")),
    ));
    let scheduler = Arc::new(Scheduler::new(runner.clone(), 4));
    (runner, scheduler)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Init => {
            for d in ["./artifacts", "./work", "./exports", "./benchmarks/demo"] {
                tokio::fs::create_dir_all(d).await.ok();
            }
            println!("AGENT ARENA initialized (artifacts/, work/, exports/)");
        }
        Commands::Doctor => {
            println!("arena doctor");
            println!("  rust: ok");
            // docker check
            match std::process::Command::new("docker")
                .arg("--version")
                .output()
            {
                Ok(o) => println!("  docker: {}", String::from_utf8_lossy(&o.stdout).trim()),
                Err(_) => println!("  docker: NOT FOUND (sandbox will use local fallback)"),
            }
            // sandbox exec check
            let (runner, _) = local_stack();
            let argv = if cfg!(windows) {
                vec!["cmd".to_string(), "/C".to_string(), "echo ok".to_string()]
            } else {
                vec!["echo".to_string(), "ok".to_string()]
            };
            match runner.doctor_exec(argv).await {
                Ok(out) => println!("  sandbox exec: ok ({})", out.trim()),
                Err(e) => println!("  sandbox exec: FAIL {e}"),
            }
            println!(
                "  api_url: {}",
                std::env::var("ARENA_API_URL").unwrap_or("unset (local mode)".into())
            );
        }
        Commands::Task { sub } => match sub {
            TaskCmd::Validate { file } => {
                let content = tokio::fs::read_to_string(&file).await?;
                match arena_task::validate_task_yaml(&content) {
                    Ok(t) => println!(
                        "task {} valid ({} eval commands)",
                        t.id,
                        t.evaluation.commands.len()
                    ),
                    Err(e) => {
                        eprintln!("invalid: {e}");
                        std::process::exit(1);
                    }
                }
            }
        },
        Commands::Agent { sub } => match sub {
            AgentCmd::List => {
                for (name, desc) in arena_agent::builtin_agents() {
                    println!("{name}\t{desc}");
                }
            }
        },
        Commands::Run { agent, task } => {
            let content = tokio::fs::read_to_string(&task).await?;
            // validate first
            let t = arena_task::validate_task_yaml(&content)?;
            println!(
                "AGENT ARENA\n\nTask       {}\nAgent      {}\nStatus     RUNNING",
                t.id, agent
            );
            let (_runner, scheduler) = local_stack();
            let run = scheduler.submit(&agent, &content).await?;
            println!("\nRESULT\n");
            let status = format!("{:?}", run.status);
            if matches!(run.status, arena_core::RunStatus::Completed) {
                println!("PASSED");
            } else {
                println!("{status}");
            }
            if let Some(score) = &run.score {
                println!("\nScore        {:.1}", score.composite * 100.0);
                println!("Correctness  {:.0}", score.breakdown.correctness * 100.0);
                println!("Safety       {:.0}", score.breakdown.safety * 100.0);
                println!("Efficiency   {:.0}", score.breakdown.efficiency * 100.0);
            }
            if let Some(f) = &run.failure {
                println!("Failure      {:?}: {}", f.failure_type, f.message);
            }
            println!("\nRun ID: {}", run.id);
            println!("Artifacts:\n  ./artifacts/{}/", run.id);
        }
        Commands::Runs => {
            let mut _seen: std::collections::BTreeMap<String, String> =
                std::collections::BTreeMap::new();
            if let Ok(mut rd) = tokio::fs::read_dir("./artifacts").await {
                while let Ok(Some(e)) = rd.next_entry().await {
                    if let Ok(name) = e.file_name().into_string() {
                        if name.len() == 36 {
                            if let Ok(md) = tokio::fs::metadata(e.path()).await {
                                if md.is_dir() {
                                    _seen.insert(name.clone(), name);
                                }
                            }
                        }
                    }
                }
            }
            if _seen.is_empty() {
                println!("no runs yet (./artifacts empty)");
            }
            for (id, _) in _seen.iter().rev().take(50) {
                let eval_path = std::path::PathBuf::from("./artifacts")
                    .join(id)
                    .join("evaluation.json");
                let status = tokio::fs::read_to_string(&eval_path)
                    .await
                    .ok()
                    .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                    .map(|v| {
                        if v.get("passed").and_then(|x| x.as_bool()).unwrap_or(false) {
                            "Completed"
                        } else {
                            "Failed"
                        }
                    })
                    .unwrap_or("Unknown");
                println!("{id} {status} ./artifacts/{id}/");
            }
        }
        Commands::Inspect { run_id } => {
            // artifacts-first inspect works across processes
            let base = PathBuf::from("./artifacts").join(&run_id);
            if !base.exists() {
                eprintln!("no local artifacts for {run_id}");
                std::process::exit(1);
            }
            println!("Run {run_id}");
            for name in [
                "evaluation.json",
                "trajectory.jsonl",
                "diff.patch",
                "agent-stdout.log",
            ] {
                let p = base.join(name);
                if p.exists() {
                    println!("\n=== {name} ===");
                    let content = tokio::fs::read_to_string(&p).await.unwrap_or_default();
                    let preview: String = content.chars().take(8000).collect();
                    println!("{preview}");
                }
            }
        }
        Commands::Cancel { run_id } => {
            let (_runner, scheduler) = local_stack();
            match run_id.parse() {
                Ok(id) => {
                    let ok = scheduler.cancel(&id).await?;
                    println!(
                        "{}",
                        if ok {
                            "cancelled"
                        } else {
                            "not found (local MVP: only background jobs cancellable)"
                        }
                    );
                }
                Err(_) => {
                    eprintln!("bad run id");
                    std::process::exit(1);
                }
            }
        }
        Commands::Export { run_id, out } => {
            let src = PathBuf::from("./artifacts").join(&run_id);
            tokio::fs::create_dir_all(&out).await.ok();
            let dst = out.join(format!("{run_id}.tar.gz"));
            // MVP: copy evaluation.json + trajectory.jsonl into out dir
            // Full tar.gz lands post-MVP; keep it simple + auditable.
            tokio::fs::create_dir_all(out.join(&run_id)).await.ok();
            for name in ["evaluation.json", "trajectory.jsonl", "diff.patch"] {
                let s = src.join(name);
                if s.exists() {
                    let bytes = tokio::fs::read(&s).await?;
                    tokio::fs::write(out.join(&run_id).join(name), bytes).await?;
                }
            }
            println!(
                "exported {run_id} -> {} (dst bundle: {})",
                out.join(&run_id).display(),
                dst.display()
            );
            let _ = CancellationToken::new();
        }
    }
    Ok(())
}
