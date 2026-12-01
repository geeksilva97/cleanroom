//! Aggregate results. Scan experiments: a coverage matrix (threats × arms)
//! over scored clean runs. Task experiments: index / found / applied rates per
//! task and arm over clean runs, with excluded runs counted separately.

use crate::config::{Arm, GroundTruth};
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

    // counts[(arm, threat)] = (found, partial); scored[arm] = runs scored
    let mut counts: HashMap<(String, String), (u32, u32)> = HashMap::new();
    let mut scored: HashMap<String, u32> = HashMap::new();
    for arm in &ws.cfg.arms {
        for rep in 1..=ws.cfg.experiment.reps {
            let p = ws.scores_dir().join(format!("{}__r{}.json", arm.id, rep));
            if !p.exists() {
                continue;
            }
            let verdicts: Vec<Verdict> = serde_json::from_str(&std::fs::read_to_string(&p)?)
                .with_context(|| format!("reading {}", p.display()))?;
            *scored.entry(arm.id.clone()).or_insert(0) += 1;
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
        "Cells show found / n scored clean runs (+N partial). Model: {}.\n\n",
        ws.cfg.experiment.model
    ));
    out.push_str("| Threat |");
    for arm in &ws.cfg.arms {
        out.push_str(&format!(" {} (n={}) |", arm.id, scored.get(&arm.id).copied().unwrap_or(0)));
    }
    out.push_str("\n|---|");
    for _ in &ws.cfg.arms {
        out.push_str("---|");
    }
    out.push('\n');
    for t in &gt.threats {
        let sev = t.severity.as_deref().map(|s| format!(" ({s})")).unwrap_or_default();
        out.push_str(&format!("| {} {}{sev} |", t.id, t.title));
        for arm in &ws.cfg.arms {
            let n = scored.get(&arm.id).copied().unwrap_or(0);
            let (f, p) = counts.get(&(arm.id.clone(), t.id.clone())).copied().unwrap_or((0, 0));
            if p > 0 {
                out.push_str(&format!(" {f}/{n} +{p}p |"));
            } else {
                out.push_str(&format!(" {f}/{n} |"));
            }
        }
        out.push('\n');
    }
    Ok(out)
}

#[derive(Default, Clone, Copy)]
pub struct Cell {
    pub runs: u32,
    pub excluded: u32,
    pub index: u32,
    pub found: u32,
    pub applied: u32,
    pub found_not_applied: u32,
    pub turns: u64,
    pub cost: f64,
}

impl Cell {
    fn add(&mut self, c: &Cell) {
        self.runs += c.runs;
        self.excluded += c.excluded;
        self.index += c.index;
        self.found += c.found;
        self.applied += c.applied;
        self.found_not_applied += c.found_not_applied;
        self.turns += c.turns;
        self.cost += c.cost;
    }
}

fn task_report(ws: &Workspace) -> Result<String> {
    let mut out = String::new();
    out.push_str(&format!("# {} — results\n\n", ws.cfg.experiment.name));
    out.push_str(&format!(
        "Model: {}. Rates are over clean runs only; excluded runs (errored, timed out, \
contaminated, harness errors) are counted separately.\n\n\
- **index**: the index reached the agent through a tool result (– for arms without an index file)\n\
- **found**: the text of the rule reached the agent through a tool result\n\
- **applied**: the resulting tree passes the task's check\n\
- **read, not applied**: found, then failed the check\n\n",
        ws.cfg.experiment.model
    ));

    let mut totals: Vec<(Arm, Cell)> = ws.cfg.arms.iter().map(|a| (a.clone(), Cell::default())).collect();
    for task in &ws.cfg.tasks {
        out.push_str(&format!("## {}\n\n", task.id));
        header(&mut out);
        for (arm, total) in totals.iter_mut() {
            let c = collect(ws, &arm.id, &task.id)?;
            row(&mut out, arm, &c);
            total.add(&c);
        }
        out.push('\n');
    }
    if ws.cfg.tasks.len() > 1 {
        out.push_str("## All tasks\n\n");
        header(&mut out);
        for (arm, c) in &totals {
            row(&mut out, arm, c);
        }
        out.push('\n');
    }
    Ok(out)
}

fn header(out: &mut String) {
    out.push_str("| Arm | n | index | found | applied | read, not applied | avg turns | avg cost |\n");
    out.push_str("|---|---|---|---|---|---|---|---|\n");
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

pub fn row(out: &mut String, arm: &Arm, c: &Cell) {
    let n = c.runs;
    let frac = |k: u32| if n == 0 { "–".to_string() } else { format!("{k}/{n}") };
    let excl = if c.excluded > 0 { format!(" (+{} excluded)", c.excluded) } else { String::new() };
    let index = if arm.has_index { frac(c.index) } else { "–".to_string() };
    let (turns, cost) = if n == 0 {
        ("–".to_string(), "–".to_string())
    } else {
        (format!("{:.1}", c.turns as f64 / n as f64), format!("${:.2}", c.cost / n as f64))
    };
    out.push_str(&format!(
        "| {} | {n}{excl} | {index} | {} | {} | {} | {turns} | {cost} |\n",
        arm.id,
        frac(c.found),
        frac(c.applied),
        frac(c.found_not_applied)
    ));
}
