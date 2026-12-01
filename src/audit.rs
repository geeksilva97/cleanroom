//! Leakage audit: assert that no answer-key term and no memory/hook context
//! reached a run. This is the checked invariant that makes the room "clean".

use crate::config::Audit;
use crate::streamjson::RunOutput;

#[derive(Debug)]
pub struct AuditReport {
    pub leaks: Vec<(String, usize)>,
    pub hook_fired: bool,
}

impl AuditReport {
    pub fn clean(&self) -> bool {
        self.leaks.is_empty() && !self.hook_fired
    }
}

pub fn run(out: &RunOutput, cfg: &Audit) -> AuditReport {
    // Strip benign substrings (e.g. a skill's registry name) before counting.
    let mut ctx = out.context.clone();
    for a in &cfg.allow_terms {
        ctx = ctx.replace(a, " ");
    }
    let lower = ctx.to_lowercase();
    let mut leaks = Vec::new();
    for term in &cfg.leak_terms {
        let n = count_occurrences(&lower, &term.to_lowercase());
        if n > 0 {
            leaks.push((term.clone(), n));
        }
    }
    AuditReport {
        leaks,
        hook_fired: out.hook_fired,
    }
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut count = 0;
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        count += 1;
        start += pos + needle.len();
    }
    count
}
