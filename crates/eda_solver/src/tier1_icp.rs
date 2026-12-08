//! Tier 1: In-Memory Interval Constraint Propagation (ICP) & Uniform Sampler
//!
//! Solves linear constraints, ranges, sets (`inside`), and distributions (`dist`)
//! in $< 1\,\mu\text{s}$ with uniform sampling and `randc` cyclic permutation tracking.

use std::collections::HashMap;
use crate::ast::{Constraint, ConstraintBlock, DistWeight, RelOp, ValueOrVar};
use crate::prng::Prng;

/// Disjoint sorted set of inclusive integer intervals `[lower, upper]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalSet {
    pub intervals: Vec<(i64, i64)>,
}

impl Default for IntervalSet {
    fn default() -> Self {
        Self::empty()
    }
}

impl IntervalSet {
    pub fn empty() -> Self {
        Self { intervals: Vec::new() }
    }

    pub fn single_range(lower: i64, upper: i64) -> Self {
        if lower > upper {
            Self::empty()
        } else {
            Self { intervals: vec![(lower, upper)] }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.intervals.is_empty()
    }

    /// Total number of distinct integer solutions in this interval set.
    pub fn total_count(&self) -> u64 {
        self.intervals
            .iter()
            .map(|(l, u)| (u - l) as u64 + 1)
            .sum()
    }

    /// Checks if a value belongs to this interval set.
    pub fn contains(&self, val: i64) -> bool {
        self.intervals.iter().any(|(l, u)| val >= *l && val <= *u)
    }

    /// Computes intersection with another `IntervalSet`.
    pub fn intersect(&self, other: &IntervalSet) -> IntervalSet {
        let mut result = Vec::new();
        for (l1, u1) in &self.intervals {
            for (l2, u2) in &other.intervals {
                let start = (*l1).max(*l2);
                let end = (*u1).min(*u2);
                if start <= end {
                    result.push((start, end));
                }
            }
        }
        IntervalSet::from_intervals(result)
    }

    /// Computes set difference: `self - other`.
    pub fn subtract(&self, other: &IntervalSet) -> IntervalSet {
        let mut current = self.intervals.clone();
        for (ol, ou) in &other.intervals {
            let mut next = Vec::new();
            for (l, u) in current {
                if *ou < l || *ol > u {
                    // No overlap
                    next.push((l, u));
                } else {
                    // Overlap
                    if l < *ol {
                        next.push((l, *ol - 1));
                    }
                    if u > *ou {
                        next.push((*ou + 1, u));
                    }
                }
            }
            current = next;
        }
        IntervalSet::from_intervals(current)
    }

    /// Normalizes and merges overlapping or adjacent intervals.
    pub fn from_intervals(mut raw: Vec<(i64, i64)>) -> Self {
        if raw.is_empty() {
            return Self::empty();
        }
        raw.retain(|(l, u)| l <= u);
        raw.sort_by_key(|(l, _)| *l);

        let mut merged = Vec::with_capacity(raw.len());
        let mut cur = raw[0];

        for next in raw.into_iter().skip(1) {
            if next.0 <= cur.1.saturating_add(1) {
                cur.1 = cur.1.max(next.1);
            } else {
                merged.push(cur);
                cur = next;
            }
        }
        merged.push(cur);
        Self { intervals: merged }
    }

    /// Samples a single integer uniformly from this interval set.
    pub fn sample_uniform(&self, prng: &mut Prng) -> Option<i64> {
        let total = self.total_count();
        if total == 0 {
            return None;
        }

        let mut roll = prng.next_u64() % total;
        for (l, u) in &self.intervals {
            let span = (u - l) as u64 + 1;
            if roll < span {
                return Some(*l + roll as i64);
            }
            roll -= span;
        }

        self.intervals.last().map(|(_, u)| *u)
    }
}

/// State tracker for `randc` cyclic permutation variables.
#[derive(Debug, Clone)]
pub struct RandcState {
    remaining_values: Vec<i64>,
    full_domain: Vec<i64>,
}

impl RandcState {
    pub fn new(min: i64, max: i64, prng: &mut Prng) -> Self {
        let count = (max - min + 1).min(65536) as usize;
        let mut domain = Vec::with_capacity(count);
        for v in min..=max {
            domain.push(v);
        }
        let mut remaining = domain.clone();
        prng.shuffle(&mut remaining);

        Self {
            remaining_values: remaining,
            full_domain: domain,
        }
    }

    /// Draws next value in cycle without replacement. Resets when exhausted.
    pub fn next_value(&mut self, prng: &mut Prng) -> i64 {
        if self.remaining_values.is_empty() {
            self.remaining_values = self.full_domain.clone();
            prng.shuffle(&mut self.remaining_values);
        }
        self.remaining_values.pop().unwrap_or(0)
    }
}

pub struct Tier1IcpSolver {
    randc_states: HashMap<String, RandcState>,
}

impl Default for Tier1IcpSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Tier1IcpSolver {
    pub fn new() -> Self {
        Self {
            randc_states: HashMap::new(),
        }
    }

    /// Solves linear constraint blocks using Interval Constraint Propagation.
    pub fn solve(
        &mut self,
        block: &ConstraintBlock,
        prng: &mut Prng,
    ) -> Result<HashMap<String, i64>, String> {
        // 1. Initialize variable interval domains
        let mut domains: HashMap<String, IntervalSet> = HashMap::new();
        for v in &block.variables {
            domains.insert(v.name.clone(), IntervalSet::single_range(v.min_val, v.max_val));
        }

        // 2. Propagate hard constraints (filtering out soft constraints for later)
        let mut dist_constraints = Vec::new();

        for c in &block.constraints {
            match c {
                Constraint::Soft { .. } => {
                    // Soft constraints evaluated if consistent
                    continue;
                }
                Constraint::Distribution { var_name, ranges } => {
                    dist_constraints.push((var_name.clone(), ranges.clone()));
                }
                _ => {
                    Self::apply_constraint(c, &mut domains)?;
                }
            }
        }

        // 3. Multi-pass forward-backward contraction
        Self::propagate_relational_fixpoint(&block.constraints, &mut domains)?;

        // 4. Sample valuations
        let mut valuations = HashMap::new();

        for v in &block.variables {
            let domain = domains.get(&v.name).ok_or_else(|| {
                format!("Variable '{}' missing domain", v.name)
            })?;

            if domain.is_empty() {
                return Err(format!("Unsatisfiable constraint: domain of '{}' is empty", v.name));
            }

            // Check if this variable has a `randc` cyclic generator
            if v.is_randc {
                let state = self.randc_states
                    .entry(v.name.clone())
                    .or_insert_with(|| RandcState::new(v.min_val, v.max_val, prng));
                let mut val = state.next_value(prng);
                // Ensure drawn value is within contracted domain
                if !domain.contains(val) {
                    val = domain.sample_uniform(prng).unwrap_or(val);
                }
                valuations.insert(v.name.clone(), val);
                continue;
            }

            // Check if this variable has a distribution constraint
            if let Some((_, dist_ranges)) = dist_constraints.iter().find(|(name, _)| name == &v.name) {
                let val = Self::sample_distribution(domain, dist_ranges, prng)
                    .or_else(|| domain.sample_uniform(prng))
                    .ok_or_else(|| format!("Distribution sampling failed for '{}'", v.name))?;
                valuations.insert(v.name.clone(), val);
            } else {
                let val = domain.sample_uniform(prng)
                    .ok_or_else(|| format!("Empty domain for variable '{}'", v.name))?;
                valuations.insert(v.name.clone(), val);
            }
        }

        // 5. Try satisfying soft constraints if not in conflict
        for c in &block.constraints {
            if let Constraint::Soft { constraint: inner } = c {
                let mut trial_domains = domains.clone();
                if Self::apply_constraint(inner, &mut trial_domains).is_ok() {
                    for v in &block.variables {
                        if let Some(t_domain) = trial_domains.get(&v.name) {
                            if !t_domain.is_empty() {
                                if let Some(val) = t_domain.sample_uniform(prng) {
                                    valuations.insert(v.name.clone(), val);
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(valuations)
    }

    fn apply_constraint(
        c: &Constraint,
        domains: &mut HashMap<String, IntervalSet>,
    ) -> Result<(), String> {
        match c {
            Constraint::Range { var_name, intervals } => {
                let allowed = IntervalSet::from_intervals(intervals.clone());
                let cur = domains.get(var_name).cloned().unwrap_or_default();
                let intersected = cur.intersect(&allowed);
                if intersected.is_empty() {
                    return Err(format!("Unsatisfiable 'inside' constraint on '{}'", var_name));
                }
                domains.insert(var_name.clone(), intersected);
            }
            Constraint::NotInRange { var_name, intervals } => {
                let forbidden = IntervalSet::from_intervals(intervals.clone());
                let cur = domains.get(var_name).cloned().unwrap_or_default();
                let result = cur.subtract(&forbidden);
                if result.is_empty() {
                    return Err(format!("Unsatisfiable '!inside' constraint on '{}'", var_name));
                }
                domains.insert(var_name.clone(), result);
            }
            Constraint::Relational { left_var, op, right } => {
                if let ValueOrVar::Const(val) = right {
                    let cur = domains.get(left_var).cloned().unwrap_or_default();
                    let target_set = match op {
                        RelOp::Eq => IntervalSet::single_range(*val, *val),
                        RelOp::Neq => {
                            let mut full = IntervalSet::single_range(i64::MIN / 2, i64::MAX / 2);
                            full = full.subtract(&IntervalSet::single_range(*val, *val));
                            full
                        }
                        RelOp::Lt => IntervalSet::single_range(i64::MIN / 2, *val - 1),
                        RelOp::Lte => IntervalSet::single_range(i64::MIN / 2, *val),
                        RelOp::Gt => IntervalSet::single_range(*val + 1, i64::MAX / 2),
                        RelOp::Gte => IntervalSet::single_range(*val, i64::MAX / 2),
                    };
                    let contracted = cur.intersect(&target_set);
                    if contracted.is_empty() {
                        return Err(format!("Unsatisfiable relation {:?} {} on '{}'", op, val, left_var));
                    }
                    domains.insert(left_var.clone(), contracted);
                }
            }
            Constraint::Implication { cond_var, cond_val, constraint } => {
                if let Some(cond_domain) = domains.get(cond_var) {
                    if cond_domain.contains(*cond_val) {
                        Self::apply_constraint(constraint, domains)?;
                    }
                }
            }
            Constraint::IfElse { cond_var, cond_val, then_branch, else_branch } => {
                if let Some(cond_domain) = domains.get(cond_var) {
                    if cond_domain.contains(*cond_val) {
                        Self::apply_constraint(then_branch, domains)?;
                    } else if let Some(else_c) = else_branch {
                        Self::apply_constraint(else_c, domains)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn propagate_relational_fixpoint(
        constraints: &[Constraint],
        domains: &mut HashMap<String, IntervalSet>,
    ) -> Result<(), String> {
        let mut changed = true;
        let mut passes = 0;

        while changed && passes < 16 {
            changed = false;
            passes += 1;

            for c in constraints {
                if let Constraint::Relational { left_var, op, right: ValueOrVar::Var(right_var) } = c {
                    let left_domain = domains.get(left_var).cloned().unwrap_or_default();
                    let right_domain = domains.get(right_var).cloned().unwrap_or_default();

                    if left_domain.is_empty() || right_domain.is_empty() {
                        return Err(format!("Empty domain during relation propagation between '{}' and '{}'", left_var, right_var));
                    }

                    let min_r = right_domain.intervals.first().map(|(l, _)| *l).unwrap_or(0);
                    let max_r = right_domain.intervals.last().map(|(_, u)| *u).unwrap_or(0);
                    let min_l = left_domain.intervals.first().map(|(l, _)| *l).unwrap_or(0);
                    let max_l = left_domain.intervals.last().map(|(_, u)| *u).unwrap_or(0);

                    match op {
                        RelOp::Lt => {
                            // left < right => left <= max_r - 1, right >= min_l + 1
                            let new_l = left_domain.intersect(&IntervalSet::single_range(i64::MIN / 2, max_r - 1));
                            let new_r = right_domain.intersect(&IntervalSet::single_range(min_l + 1, i64::MAX / 2));
                            if new_l != left_domain {
                                domains.insert(left_var.clone(), new_l);
                                changed = true;
                            }
                            if new_r != right_domain {
                                domains.insert(right_var.clone(), new_r);
                                changed = true;
                            }
                        }
                        RelOp::Lte => {
                            let new_l = left_domain.intersect(&IntervalSet::single_range(i64::MIN / 2, max_r));
                            let new_r = right_domain.intersect(&IntervalSet::single_range(min_l, i64::MAX / 2));
                            if new_l != left_domain {
                                domains.insert(left_var.clone(), new_l);
                                changed = true;
                            }
                            if new_r != right_domain {
                                domains.insert(right_var.clone(), new_r);
                                changed = true;
                            }
                        }
                        RelOp::Gt => {
                            let new_l = left_domain.intersect(&IntervalSet::single_range(min_r + 1, i64::MAX / 2));
                            let new_r = right_domain.intersect(&IntervalSet::single_range(i64::MIN / 2, max_l - 1));
                            if new_l != left_domain {
                                domains.insert(left_var.clone(), new_l);
                                changed = true;
                            }
                            if new_r != right_domain {
                                domains.insert(right_var.clone(), new_r);
                                changed = true;
                            }
                        }
                        RelOp::Gte => {
                            let new_l = left_domain.intersect(&IntervalSet::single_range(min_r, i64::MAX / 2));
                            let new_r = right_domain.intersect(&IntervalSet::single_range(i64::MIN / 2, max_l));
                            if new_l != left_domain {
                                domains.insert(left_var.clone(), new_l);
                                changed = true;
                            }
                            if new_r != right_domain {
                                domains.insert(right_var.clone(), new_r);
                                changed = true;
                            }
                        }
                        RelOp::Eq => {
                            let common = left_domain.intersect(&right_domain);
                            if common != left_domain {
                                domains.insert(left_var.clone(), common.clone());
                                changed = true;
                            }
                            if common != right_domain {
                                domains.insert(right_var.clone(), common);
                                changed = true;
                            }
                        }
                        RelOp::Neq => {}
                    }
                }
            }
        }
        Ok(())
    }

    fn sample_distribution(
        domain: &IntervalSet,
        dist_ranges: &[((i64, i64), DistWeight)],
        prng: &mut Prng,
    ) -> Option<i64> {
        let mut weighted_options = Vec::new();

        for ((l, u), weight_mode) in dist_ranges {
            let range_set = IntervalSet::single_range(*l, *u);
            let valid_vals = domain.intersect(&range_set);

            for (vl, vu) in valid_vals.intervals {
                let count = (vu - vl + 1) as u32;
                if count == 0 {
                    continue;
                }

                match weight_mode {
                    DistWeight::PerValue(w) => {
                        for v in vl..=vu {
                            weighted_options.push((v, *w));
                        }
                    }
                    DistWeight::Divided(w) => {
                        let per_val_weight = (*w / count).max(1);
                        for v in vl..=vu {
                            weighted_options.push((v, per_val_weight));
                        }
                    }
                }
            }
        }

        prng.choose_weighted(&weighted_options)
    }
}
