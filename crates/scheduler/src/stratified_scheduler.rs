//! 17-Region Stratified Scheduler State Machine
//!
//! Implements IEEE 1800-2023 § 4 stratified simulation regions:
//! - Preponed: Stable signal sampling (e.g. SVA Preponed value sampling)
//! - Pre-Active, Active, Inactive, Pre-NBA, NBA, Post-NBA: Design execution & commits
//! - Pre-Observed, Observed, Post-Observed: Assertion evaluation
//! - Reactive, Re-Inactive, Pre-Re-NBA, Re-NBA, Post-Re-NBA: Testbench & verification execution
//! - Pre-Postponed, Postponed: Read-only waveform dumping and logging

use crate::delta_manager::{DeltaManager, SimulatorFatalError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SchedulingRegion {
    Preponed,
    PreActive,
    Active,
    Inactive,
    PreNBA,
    NBA,
    PostNBA,
    PreObserved,
    Observed,
    PostObserved,
    Reactive,
    ReInactive,
    PreReNBA,
    ReNBA,
    PostReNBA,
    PrePostponed,
    Postponed,
}

pub struct StratifiedScheduler {
    pub current_region: SchedulingRegion,
    pub delta_manager: DeltaManager,
    has_active_events: bool,
    has_inactive_events: bool,
    has_nba_events: bool,
    has_reactive_events: bool,
}

impl Default for StratifiedScheduler {
    fn default() -> Self {
        Self::new(DeltaManager::default_limits())
    }
}

impl StratifiedScheduler {
    pub fn new(delta_manager: DeltaManager) -> Self {
        Self {
            current_region: SchedulingRegion::Preponed,
            delta_manager,
            has_active_events: false,
            has_inactive_events: false,
            has_nba_events: false,
            has_reactive_events: false,
        }
    }

    #[inline]
    pub fn set_event_flags(&mut self, active: bool, inactive: bool, nba: bool, reactive: bool) {
        self.has_active_events = active;
        self.has_inactive_events = inactive;
        self.has_nba_events = nba;
        self.has_reactive_events = reactive;
    }

    /// Advances the simulation state machine to the next region per IEEE 1800-2023 § 4.
    pub fn step_region(&mut self) -> Result<SchedulingRegion, SimulatorFatalError> {
        let next = match self.current_region {
            SchedulingRegion::Preponed => SchedulingRegion::PreActive,
            SchedulingRegion::PreActive => SchedulingRegion::Active,
            SchedulingRegion::Active => {
                if self.has_active_events {
                    SchedulingRegion::Active
                } else if self.has_inactive_events {
                    SchedulingRegion::Inactive
                } else {
                    SchedulingRegion::PreNBA
                }
            }
            SchedulingRegion::Inactive => {
                // Inactive (#0) events migrate into the active queue
                self.has_active_events = true;
                self.has_inactive_events = false;
                SchedulingRegion::Active
            }
            SchedulingRegion::PreNBA => SchedulingRegion::NBA,
            SchedulingRegion::NBA => SchedulingRegion::PostNBA,
            SchedulingRegion::PostNBA => {
                if self.has_active_events {
                    self.delta_manager.record_iteration()?;
                    SchedulingRegion::Active
                } else if self.has_inactive_events {
                    SchedulingRegion::Inactive
                } else {
                    SchedulingRegion::PreObserved
                }
            }
            SchedulingRegion::PreObserved => SchedulingRegion::Observed,
            SchedulingRegion::Observed => SchedulingRegion::PostObserved,
            SchedulingRegion::PostObserved => SchedulingRegion::Reactive,
            SchedulingRegion::Reactive => {
                if self.has_reactive_events {
                    SchedulingRegion::Reactive
                } else {
                    SchedulingRegion::ReInactive
                }
            }
            SchedulingRegion::ReInactive => {
                // Verification #0 events migrate into Reactive
                SchedulingRegion::PreReNBA
            }
            SchedulingRegion::PreReNBA => SchedulingRegion::ReNBA,
            SchedulingRegion::ReNBA => SchedulingRegion::PostReNBA,
            SchedulingRegion::PostReNBA => {
                if self.has_active_events {
                    self.delta_manager.record_iteration()?;
                    SchedulingRegion::Active
                } else if self.has_reactive_events {
                    SchedulingRegion::Reactive
                } else {
                    SchedulingRegion::PrePostponed
                }
            }
            SchedulingRegion::PrePostponed => SchedulingRegion::Postponed,
            SchedulingRegion::Postponed => {
                // Advancing past Postponed completes the current time step.
                // Reset intra-delta and delta iteration counters for the new timestamp.
                self.delta_manager.reset_time_step();
                SchedulingRegion::Preponed
            }
        };

        self.current_region = next;
        Ok(next)
    }

    /// Execute one complete IEEE 1800-2023 stratified pass from `Preponed` back to `Preponed`,
    /// returning the count of region steps traversed (with no infinite active loop).
    pub fn step_full_timestep(&mut self) -> Result<usize, SimulatorFatalError> {
        self.set_event_flags(false, false, false, false);
        let mut count = 0;
        loop {
            let next = self.step_region()?;
            count += 1;
            if next == SchedulingRegion::Preponed || count >= 32 {
                break;
            }
        }
        Ok(count)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stratified_progression_no_events() {
        let mut scheduler = StratifiedScheduler::default();
        assert_eq!(scheduler.current_region, SchedulingRegion::Preponed);

        let expected_regions = [
            SchedulingRegion::PreActive,
            SchedulingRegion::Active,
            SchedulingRegion::PreNBA,
            SchedulingRegion::NBA,
            SchedulingRegion::PostNBA,
            SchedulingRegion::PreObserved,
            SchedulingRegion::Observed,
            SchedulingRegion::PostObserved,
            SchedulingRegion::Reactive,
            SchedulingRegion::ReInactive,
            SchedulingRegion::PreReNBA,
            SchedulingRegion::ReNBA,
            SchedulingRegion::PostReNBA,
            SchedulingRegion::PrePostponed,
            SchedulingRegion::Postponed,
            SchedulingRegion::Preponed,
        ];

        for expected in expected_regions {
            let next = scheduler.step_region().expect("Scheduler step failed");
            assert_eq!(next, expected);
        }
    }

    #[test]
    fn test_delta_reset_on_timestep_boundary() {
        let mut scheduler = StratifiedScheduler::default();
        // Artificially simulate some delta iterations
        scheduler.delta_manager.record_iteration().unwrap();
        scheduler.delta_manager.record_iteration().unwrap();
        assert_eq!(scheduler.delta_manager.current_delta(), 2);

        // Advance to Postponed
        scheduler.current_region = SchedulingRegion::Postponed;
        let next = scheduler.step_region().expect("Step failed");
        assert_eq!(next, SchedulingRegion::Preponed);

        // Verify delta counter was reset!
        assert_eq!(scheduler.delta_manager.current_delta(), 0);
    }
}
