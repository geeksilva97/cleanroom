//! cleanroom — contamination-free A/B testing of what an AI agent finds under
//! controlled context, with OS-level isolation and verified memory isolation.

mod audit;
mod clone;
mod config;
mod jail;
mod report;
mod run;
mod score;
mod streamjson;
mod workspace;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use workspace::Workspace;

#[derive(Parser)]
#[command(name = "cleanroom", version, about = "Contamination-checked A/B experiments on what a coding agent reads and does")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Scaffold a new experiment.toml in a directory.
    Init {
        dir: PathBuf,
    },
    /// Build the clean clones (and jails) for every arm, or one arm.
    Clone {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
        #[arg(long)]
        arm: Option<String>,
    },
    /// Render and print one arm's sandbox jail profile.
    Jail {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
        arm: String,
    },
    /// Run arms × tasks × reps, each in a fresh clone under the jail.
    Run {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
        #[arg(long)]
        arm: Option<String>,
        /// Run only this task (task experiments).
        #[arg(long)]
        task: Option<String>,
        #[arg(long)]
        rep: Option<u32>,
    },
    /// Authenticate the isolated, memory-free config dir once (interactive /login).
    Login {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
    },
    /// Re-audit existing runs for answer-key and memory leakage.
    Audit {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
    },
    /// Score scan findings against the ground truth with a jailed LLM judge.
    Score {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
    },
    /// Print the results: coverage matrix (scans) or found/applied rates (tasks).
    Report {
        #[arg(short, long, default_value = "experiment.toml")]
        config: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Init { dir } => cmd_init(&dir),
        Cmd::Clone { config, arm } => {
            let ws = Workspace::open(&config)?;
            match arm {
                Some(id) => {
                    let p = run::prepare(&ws, &id)?;
                    println!("clone: {}", ws.clone_app(&id).display());
                    println!("jail:  {}", p.display());
                }
                None => {
                    for a in ws.cfg.arms.clone() {
                        run::prepare(&ws, &a.id)?;
                        println!("prepared arm '{}'", a.id);
                    }
                }
            }
            Ok(())
        }
        Cmd::Jail { config, arm } => {
            let ws = Workspace::open(&config)?;
            let a = ws.require_arm(&arm)?.clone();
            print!("{}", jail::render(&ws, &a)?);
            Ok(())
        }
        Cmd::Run { config, arm, task, rep } => {
            let ws = Workspace::open(&config)?;
            run::run_experiment(&ws, arm.as_deref(), task.as_deref(), rep)
        }
        Cmd::Login { config } => {
            let ws = Workspace::open(&config)?;
            run::login(&ws)
        }
        Cmd::Audit { config } => cmd_audit(&config),
        Cmd::Score { config } => {
            let ws = Workspace::open(&config)?;
            score::score_experiment(&ws)
        }
        Cmd::Report { config, out } => {
            let ws = Workspace::open(&config)?;
            let md = report::report(&ws)?;
            match out {
                Some(p) => {
                    std::fs::write(&p, &md)?;
                    println!("wrote {}", p.display());
                }
                None => print!("{md}"),
            }
            Ok(())
        }
    }
}

fn cmd_audit(config: &std::path::Path) -> Result<()> {
    let ws = Workspace::open(config)?;
    let mut any = false;
    for arm in &ws.cfg.arms {
        for task in ws.cfg.tasks_or_implicit() {
            for rep in 1..=ws.cfg.experiment.reps {
                let jsonl = ws.run_stem(&arm.id, &task.id, rep).with_extension("jsonl");
                if !jsonl.exists() {
                    continue;
                }
                any = true;
                let out = streamjson::parse(&jsonl, &ws.cfg.findings.markers)?;
                let r = audit::run(&out, &ws.cfg.audit);
                let flag = if !r.clean() {
                    "⚠ CONTAMINATED".to_string()
                } else if !out.completed {
                    format!("⚠ incomplete ({})", out.result_subtype.clone().unwrap_or_else(|| "no result yet".into()))
                } else {
                    "✓ clean".to_string()
                };
                let label = if task.is_implicit() {
                    arm.id.clone()
                } else {
                    format!("{}/{}", arm.id, task.id)
                };
                println!(
                    "{:<28} rep {}  hook_fired={} key_leaks={:?}  {}",
                    label, rep, r.hook_fired, r.leaks, flag
                );
            }
        }
    }
    if !any {
        println!("no runs found — run `cleanroom run` first");
    }
    Ok(())
}

fn cmd_init(dir: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmpl = include_str!("../assets/experiment.template.toml");
    let dst = dir.join("experiment.toml");
    if dst.exists() {
        anyhow::bail!("{} already exists", dst.display());
    }
    std::fs::write(&dst, tmpl)?;
    println!("wrote {}", dst.display());
    println!("edit it, then: cleanroom clone && cleanroom run && cleanroom score && cleanroom report");
    Ok(())
}
