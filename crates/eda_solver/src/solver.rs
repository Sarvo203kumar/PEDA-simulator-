//! Unified Two-Tier Constrained-Random Verification (CRV) Engine
//!
//! Orchestrates Tier 1 ICP (< 1 us uniform sampling) and Tier 2 SMT fallback,
//! supporting inline `with` blocks, soft constraints, and deterministic PRNG seeding.

use std::collections::HashMap;
use crate::ast::{Constraint, ConstraintBlock, ValueOrVar};
use crate::prng::Prng;
use crate::tier1_icp::Tier1IcpSolver;
use crate::tier2_smt::Tier2SmtSolver;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolverTier {
    Tier1BddIcp,
    Tier2SmtFallback,
}

pub struct CrvSolver {
    prng: Prng,
    tier1: Tier1IcpSolver,
    tier2: Tier2SmtSolver,
    last_tier_used: SolverTier,
}

impl Default for CrvSolver {
    fn default() -> Self {
        Self::new(0xDEAD_BEEF_CAFE_BABE)
    }
}

impl CrvSolver {
    pub fn new(seed: u64) -> Self {
        Self {
            prng: Prng::new(seed),
            tier1: Tier1IcpSolver::new(),
            tier2: Tier2SmtSolver::new(),
            last_tier_used: SolverTier::Tier1BddIcp,
        }
    }

    pub fn set_seed(&mut self, seed: u64) {
        self.prng.set_seed(seed);
    }

    #[inline]
    pub fn last_tier_used(&self) -> SolverTier {
        self.last_tier_used
    }

    /// Solves the given constraint block.
    pub fn solve(&mut self, block: &ConstraintBlock) -> Result<HashMap<String, i64>, String> {
        self.solve_with(block, &[])
    }

    /// Solves the constraint block supplemented with inline constraints (`randomize() with { ... }`).
    pub fn solve_with(
        &mut self,
        block: &ConstraintBlock,
        inline_constraints: &[Constraint],
    ) -> Result<HashMap<String, i64>, String> {
        let mut merged = block.clone();
        for ic in inline_constraints {
            merged.add_constraint(ic.clone());
        }

        // 1. Analyze complexity to choose appropriate solver tier
        let is_complex = Self::requires_tier2(&merged);

        if !is_complex {
            // Attempt Tier 1 ICP solver first
            match self.tier1.solve(&merged, &mut self.prng) {
                Ok(res) => {
                    self.last_tier_used = SolverTier::Tier1BddIcp;
                    return Ok(res);
                }
                Err(_) => {
                    // Escalate to Tier 2 on failure
                }
            }
        }

        // Tier 2 SMT fallback for cyclic, coupled, or complex constraints
        self.last_tier_used = SolverTier::Tier2SmtFallback;
        self.tier2.solve(&merged, &mut self.prng)
    }

    fn requires_tier2(block: &ConstraintBlock) -> bool {
        let mut var_dependencies: HashMap<String, Vec<String>> = HashMap::new();

        for c in &block.constraints {
            match c {
                Constraint::LinearSum { .. } => return true,
                Constraint::Unique { .. } => return true,
                Constraint::Relational { left_var, right: ValueOrVar::Var(right_var), .. } => {
                    var_dependencies.entry(left_var.clone()).or_default().push(right_var.clone());
                }
                _ => {}
            }
        }

        // Check for cyclic dependency loops (e.g. A -> B -> C -> A)
        for start_var in var_dependencies.keys() {
            let mut visited = Vec::new();
            let mut queue = vec![start_var];
            while let Some(curr) = queue.pop() {
                if let Some(deps) = var_dependencies.get(curr) {
                    for dep in deps {
                        if dep == start_var {
                            return true; // Cyclic dependency found!
                        }
                        if !visited.contains(&dep) {
                            visited.push(dep);
                            queue.push(dep);
                        }
                    }
                }
            }
        }

        false
    }
}
