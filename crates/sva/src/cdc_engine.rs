//! Multi-Clock CDC Coincident Edge Disambiguation
//!
//! Implements IEEE 1800-2023 § 16.13.1 non-overlapping implication (`|=>`) across clock domains:
//! Stages attempts in `staged_cdc_attempts`, tags `handoff_timestamp`, and suppresses
//! evaluation if the target clock edge arrives at the exact same simulation time step.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClockDomainId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvaAttempt {
    pub attempt_id: u64,
    pub target_domain: ClockDomainId,
    pub handoff_timestamp: u64,
    pub cycle_delay: u32,
    pub expression_id: u32,
}

pub struct CdcEngine {
    staged_cdc_attempts: HashMap<ClockDomainId, Vec<SvaAttempt>>,
    active_attempts: HashMap<ClockDomainId, Vec<SvaAttempt>>,
}

impl Default for CdcEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CdcEngine {
    pub fn new() -> Self {
        Self {
            staged_cdc_attempts: HashMap::new(),
            active_attempts: HashMap::new(),
        }
    }

    /// Stages a multi-clock assertion attempt crossing into a new clock domain.
    pub fn handoff_cdc_attempt(&mut self, attempt: SvaAttempt) {
        self.staged_cdc_attempts
            .entry(attempt.target_domain)
            .or_default()
            .push(attempt);
    }

    /// Advances the given clock domain, suppressing evaluation on coincident timestamps.
    /// Returns the list of attempts that are eligible for evaluation on this clock edge.
    pub fn step_clock_domain(
        &mut self,
        domain: ClockDomainId,
        current_time: u64,
    ) -> Vec<SvaAttempt> {
        let mut ready_for_eval = Vec::new();

        // 1. Evaluate already active attempts for this domain
        if let Some(attempts) = self.active_attempts.get_mut(&domain) {
            let mut remaining = Vec::new();
            for mut attempt in attempts.drain(..) {
                if attempt.cycle_delay > 1 {
                    attempt.cycle_delay -= 1;
                    remaining.push(attempt);
                } else {
                    ready_for_eval.push(attempt);
                }
            }
            *attempts = remaining;
        }

        // 2. Promote staged attempts whose handoff timestamp was strictly in the past
        if let Some(staged) = self.staged_cdc_attempts.get_mut(&domain) {
            let mut still_staged = Vec::new();
            for attempt in staged.drain(..) {
                // IEEE 1800 § 16.13.1: suppress evaluation on coincident edge
                if attempt.handoff_timestamp == current_time {
                    still_staged.push(attempt);
                } else {
                    self.active_attempts
                        .entry(domain)
                        .or_default()
                        .push(attempt);
                }
            }
            *staged = still_staged;
        }

        ready_for_eval
    }

    /// Post-Observed region commit of staged CDC attempts.
    pub fn commit_staged_cdc_attempts(&mut self) {
        for (domain, staged) in self.staged_cdc_attempts.iter_mut() {
            let active = self.active_attempts.entry(*domain).or_default();
            active.append(staged);
        }
    }
}
