//! Aggregate per-run verdicts into a coverage matrix (threats × arms).

use crate::config::GroundTruth;
use crate::score::Verdict;
use crate::workspace::Workspace;
use anyhow::{Context, Result};
use std::collections::HashMap;

pub fn report(ws: &Workspace) -> Result<String> {
    if !ws.cfg.tasks.is_empty() {
        return task_report(ws);
    }
    let scoring = ws
        .cfg
        .scoring
        .as_ref()
        .context("no [scoring] section in experiment.toml")?;
    let gt = GroundTruth::load(&ws.resolve(&scoring.ground_truth))?;
    let reps = ws.cfg.experiment.reps;

    // counts[(arm, threat)] = (found, partial)
    let mut counts: HashMap<(String, String), (u32, u32)> = HashMap::new();
    for arm in &ws.cfg.arms {
        for rep in 1..=reps {
            let p = ws.scores_dir().join(format!("{}-r{}.json", arm.id, rep));
            if !p.exists() {
                continue;
            }
            let verdicts: Vec<Verdict> = serde_json::from_str(&std::fs::read_to_string(&p)?)
                .with_context(|| format!("reading {}", p.display()))?;
            for v in verdicts {
                let e = counts.entry((arm.id.clone(), v.id.clone())).or_insert((0, 0));
                match v.verdict.as_str() {
                    "found" => e.0 += 1,
                    "partial" => e.1 += 1,
                    _ => {}
                }
            }
        }
    }

    let mut out = String::new();
    out.push_str(&format!("# {} — coverage\n\n", ws.cfg.experiment.name));
    out.push_str(&format!(
        "Cells show found / {reps} reps (+N partial). Model: {}, n={reps} per arm.\n\n",
        ws.cfg.experiment.model
    ));

    // header
    out.push_str("| Threat |");
    for arm in &ws.cfg.arms {
        out.push_str(&format!(" {} |", arm.id));
    }
    out.push('\n');
    out.push_str("|---|");
    for _ in &ws.cfg.arms {
        out.push_str("---|");
    }
    out.push('\n');

    for t in &gt.threats {
        out.push_str(&format!("| {} {} |", t.id, t.title));
        for arm in &ws.cfg.arms {
            let (f, p) = counts
                .get(&(arm.id.clone(), t.id.clone()))
                .copied()
                .unwrap_or((0, 0));
            if p > 0 {
                out.push_str(&format!(" {f}/{reps} +{p}p |"));
            } else {
                out.push_str(&format!(" {f}/{reps} |"));
            }
        }
        out.push('\n');
    }
    Ok(out)
}

#[derive(Default, Clone, Copy)]
struct Cell {
    runs: u32,
    excluded: u32,
    index: u32,
    found: u32,
    applied: u32,
    found_not_applied: u32,
    turns: u64,
    cost: f64,
}

/// Task experiments: per task, one row per arm with index-read, found and
/// applied rates over clean runs. Contaminated or incomplete runs are
/// counted separately and left out of the rates.
fn task_report(ws: &Workspace) -> Result<String> {
    let mut out = String::new();
    out.push_str(&format!("# {} — results\n\n", ws.cfg.experiment.name));
    out.push_str(&format!(
        "Model: {}. Rates are over clean runs only.\n\n\
- **index**: opened an index path ({})\n\
- **found**: opened a doc that holds the rule\n\
- **applied**: the resulting tree passes the task's check\n\
- **read, not applied**: found but failed the check\n\n",
        ws.cfg.experiment.model,
        ws.cfg.tracking.index_paths.join(", ")
    ));

    let mut totals: Vec<(String, Cell)> = ws.cfg.arms.iter().map(|a| (a.id.clone(), Cell::default())).collect();

    for task in &ws.cfg.tasks {
        out.push_str(&format!("## {}\n\n", task.id));
        out.push_str("| Arm | n | index | found | applied | read, not applied | avg turns | avg cost |\n");
        out.push_str("|---|---|---|---|---|---|---|---|\n");
        for (i, arm) in ws.cfg.arms.iter().enumerate() {
            let c = collect(ws, &arm.id, &task.id)?;
            row(&mut out, &arm.id, &c);
            let t = &mut totals[i].1;
            t.runs += c.runs;
            t.excluded += c.excluded;
            t.index += c.index;
            t.found += c.found;
            t.applied += c.applied;
            t.found_not_applied += c.found_not_applied;
            t.turns += c.turns;
            t.cost += c.cost;
        }
        out.push('\n');
    }

    if ws.cfg.tasks.len() > 1 {
        out.push_str("## All tasks\n\n");
        out.push_str("| Arm | n | index | found | applied | read, not applied | avg turns | avg cost |\n");
        out.push_str("|---|---|---|---|---|---|---|---|\n");
        for (id, c) in &totals {
            row(&mut out, id, c);
        }
        out.push('\n');
    }
    Ok(out)
}

fn collect(ws: &Workspace, arm: &str, task: &str) -> Result<Cell> {
    let mut c = Cell::default();
    for rep in 1..=ws.cfg.experiment.reps {
        let p = ws.run_stem(arm, task, rep).with_extension("audit.json");
        if !p.exists() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p)?)
            .with_context(|| format!("reading {}", p.display()))?;
        if !v["clean"].as_bool().unwrap_or(false) {
            c.excluded += 1;
            continue;
        }
        let b = |k: &str| v[k].as_bool().unwrap_or(false);
        c.runs += 1;
        c.index += b("index_read") as u32;
        c.found += b("found") as u32;
        c.applied += b("applied") as u32;
        c.found_not_applied += (b("found") && !b("applied")) as u32;
        c.turns += v["num_turns"].as_u64().unwrap_or(0);
        c.cost += v["cost_usd"].as_f64().unwrap_or(0.0);
    }
    Ok(c)
}

fn row(out: &mut String, arm: &str, c: &Cell) {
    let n = c.runs;
    let frac = |k: u32| if n == 0 { "–".to_string() } else { format!("{k}/{n}") };
    let excl = if c.excluded > 0 { format!(" (+{} excluded)", c.excluded) } else { String::new() };
    let (turns, cost) = if n == 0 {
        ("–".to_string(), "–".to_string())
    } else {
        (format!("{:.1}", c.turns as f64 / n as f64), format!("${:.2}", c.cost / n as f64))
    };
    out.push_str(&format!(
        "| {arm} | {n}{excl} | {} | {} | {} | {} | {turns} | {cost} |\n",
        frac(c.index),
        frac(c.found),
        frac(c.applied),
        frac(c.found_not_applied)
    ));
}
