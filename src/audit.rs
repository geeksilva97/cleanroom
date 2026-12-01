//! Leakage audit over a run's transcript: answer-key terms in the context the
//! agent received, and hooks that fired. Memory writes, errored results and
//! harness failures are checked in run.rs; all of them make a run not clean.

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
    // Both lists are matched case-insensitively.
    let mut ctx = out.context.to_lowercase();
    for a in &cfg.allow_terms {
        ctx = ctx.replace(&a.to_lowercase(), " ");
    }
    let leaks = cfg
        .leak_terms
        .iter()
        .filter_map(|term| {
            let n = ctx.matches(&term.to_lowercase()).count();
            (n > 0 && !term.is_empty()).then(|| (term.clone(), n))
        })
        .collect();
    AuditReport {
        leaks,
        hook_fired: out.hook_fired,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leak_and_allow_terms_are_case_insensitive() {
        let out = RunOutput {
            context: "skill \"Threat-Model\" listed; CROSS-TENANT bug".into(),
            ..Default::default()
        };
        let cfg = Audit {
            leak_terms: vec!["threat-model".into(), "cross-tenant".into()],
            allow_terms: vec!["\"threat-model\"".into()],
        };
        let r = run(&out, &cfg);
        assert_eq!(r.leaks, vec![("cross-tenant".to_string(), 1)]);
        assert!(!r.clean());
    }
}
