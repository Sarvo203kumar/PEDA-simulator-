//! SVA Vacuous Pass Truncation
//!
//! Implements IEEE 1800-2023 § 16.14.8 vacuous success semantics:
//! If the antecedent of an implication (`P |-> Q` or `P |=> Q`) evaluates to false,
//! the assertion attempt succeeds vacuously. It is truncated immediately without scheduling
//! action blocks to the Reactive region and without incrementing functional coverage bins.

use sim_core::logic4::Logic4Val;
use crate::temporal_automata::SvaResult;

pub struct VacuousEvaluator {
    pub vacuous_attempts_count: u64,
    pub non_vacuous_passes: u64,
    pub failures: u64,
}

impl Default for VacuousEvaluator {
    fn default() -> Self {
        Self::new()
    }
}

impl VacuousEvaluator {
    pub fn new() -> Self {
        Self {
            vacuous_attempts_count: 0,
            non_vacuous_passes: 0,
            failures: 0,
        }
    }

    /// Evaluates an implication attempt given antecedent and consequent outcomes.
    pub fn evaluate_implication(
        &mut self,
        antecedent: Logic4Val,
        consequent: Option<Logic4Val>,
    ) -> SvaResult {
        // § 16.14.8: False or unknown antecedent produces a vacuous pass
        if antecedent != Logic4Val::SCALAR_1 {
            self.vacuous_attempts_count += 1;
            SvaResult::VacuousPass
        } else {
            // Antecedent satisfied: evaluate consequent
            match consequent {
                Some(Logic4Val::SCALAR_1) => {
                    self.non_vacuous_passes += 1;
                    SvaResult::Passed
                }
                Some(_) | None => {
                    self.failures += 1;
                    SvaResult::Failed
                }
            }
        }
    }
}
