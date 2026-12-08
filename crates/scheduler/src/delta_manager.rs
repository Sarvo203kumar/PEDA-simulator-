//! Two-Tier Oscillation Guard (`DeltaManager`)
//!
//! Enforces deterministic termination on zero-delay feedback loops:
//! - Tier 1: Active evaluation guard (`max_active_evaluations = 100_000`)
//! - Tier 2: Global delta cycle guard (`max_delta = 10_000`)
//! Aborts immediately with `SimulatorFatalError::OscillationLimitReached` and exit code 2.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorFatalError {
    OscillationLimitReached {
        culprit_process: Option<u32>,
        culprit_net: Option<u32>,
        evaluations: u64,
        delta_iteration: u64,
        exit_code: i32,
    },
}

impl std::fmt::Display for SimulatorFatalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OscillationLimitReached {
                culprit_process,
                culprit_net,
                evaluations,
                delta_iteration,
                exit_code,
            } => {
                write!(
                    f,
                    "FATAL [EXIT {}]: Simulation oscillation limit reached! Delta: {}, Evals: {}, Process: {:?}, Net: {:?}",
                    exit_code, delta_iteration, evaluations, culprit_process, culprit_net
                )
            }
        }
    }
}

impl std::error::Error for SimulatorFatalError {}

pub struct DeltaManager {
    pub max_active_evaluations: u64,
    pub max_delta: u64,
    current_delta: u64,
    intra_delta_eval_count: u64,
}

impl DeltaManager {
    pub const DEFAULT_MAX_ACTIVE_EVALS: u64 = 100_000;
    pub const DEFAULT_MAX_DELTA: u64 = 10_000;
    pub const OSCILLATION_EXIT_CODE: i32 = 2;

    pub fn new(max_active: u64, max_delta: u64) -> Self {
        Self {
            max_active_evaluations: max_active,
            max_delta,
            current_delta: 0,
            intra_delta_eval_count: 0,
        }
    }

    pub fn default_limits() -> Self {
        Self::new(Self::DEFAULT_MAX_ACTIVE_EVALS, Self::DEFAULT_MAX_DELTA)
    }

    #[inline]
    pub fn current_delta(&self) -> u64 {
        self.current_delta
    }

    #[inline]
    pub fn intra_delta_eval_count(&self) -> u64 {
        self.intra_delta_eval_count
    }

    /// Records an active continuous/procedural evaluation inside the current delta cycle.
    #[inline]
    pub fn record_active_evaluation(
        &mut self,
        process_id: u32,
        net_id: u32,
    ) -> Result<(), SimulatorFatalError> {
        self.intra_delta_eval_count += 1;
        if self.intra_delta_eval_count >= self.max_active_evaluations {
            return Err(SimulatorFatalError::OscillationLimitReached {
                culprit_process: Some(process_id),
                culprit_net: Some(net_id),
                evaluations: self.intra_delta_eval_count,
                delta_iteration: self.current_delta,
                exit_code: Self::OSCILLATION_EXIT_CODE,
            });
        }
        Ok(())
    }

    /// Advances to the next delta cycle iteration.
    #[inline]
    pub fn record_iteration(&mut self) -> Result<(), SimulatorFatalError> {
        self.current_delta += 1;
        self.intra_delta_eval_count = 0;
        if self.current_delta >= self.max_delta {
            return Err(SimulatorFatalError::OscillationLimitReached {
                culprit_process: None,
                culprit_net: None,
                evaluations: self.intra_delta_eval_count,
                delta_iteration: self.current_delta,
                exit_code: Self::OSCILLATION_EXIT_CODE,
            });
        }
        Ok(())
    }

    #[inline]
    pub fn reset_time_step(&mut self) {
        self.current_delta = 0;
        self.intra_delta_eval_count = 0;
    }
}
