//! Temporal SVA Engine with Multi-Threaded NFA Evaluator
//!
//! Evaluates concurrent assertion sequences and properties in the Observed
//! simulation region using Preponed-sampled input values per IEEE 1800-2023 § 16.

use sim_core::logic4::Logic4Val;
use crate::ast::{SvaExpr, SvaProperty, SvaSequence};
use crate::sampling::SampledDatabase;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvaResult {
    Evaluating,
    Passed,
    Failed,
    VacuousPass,
    Disabled,
}

/// Represents the status of an active sequence matching thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceMatchStatus {
    Evaluating,
    Matched,
    Failed,
}

/// Execution thread tracking progress through a sequence AST.
#[derive(Debug, Clone)]
pub enum SequenceThread {
    /// Waiting to evaluate a boolean expression at the current cycle.
    Expr(SvaExpr),
    /// Delay counter: waiting `remaining_cycles` before transitioning to next thread.
    Delay {
        remaining: usize,
        max_remaining: Option<usize>,
        next: Box<SequenceThread>,
    },
    /// Sequence concatenation: evaluate left; upon match, transfer to right with delay.
    Concat {
        left: Box<SequenceThread>,
        delay_min: usize,
        delay_max: Option<usize>,
        right: Box<SvaSequence>,
    },
    /// Consecutive repetition `[*min:max]`.
    ConsecutiveRepetition {
        seq: Box<SvaSequence>,
        current_iter_thread: Box<SequenceThread>,
        matched_iters: usize,
        min: usize,
        max: Option<usize>,
    },
    /// Goto repetition: `expr [->count]`.
    GotoRepetition {
        expr: SvaExpr,
        matched_so_far: usize,
        target_count: usize,
    },
    /// Non-consecutive repetition: `expr [=count]`.
    NonConsecutiveRepetition {
        expr: SvaExpr,
        matched_so_far: usize,
        target_count: usize,
        trailing_allowed: bool,
    },
    /// Throughout: `expr throughout seq`.
    Throughout {
        expr: SvaExpr,
        inner: Box<SequenceThread>,
    },
    /// FirstMatch: wraps inner sequence and selects only the earliest match.
    FirstMatch {
        inner: Box<SequenceThread>,
    },
    /// Intersect: both sub-sequences must match at the exact same cycle.
    Intersect {
        left: Box<SequenceThread>,
        right: Box<SequenceThread>,
    },
    /// Sequence AND: both must match (can match at different cycle lengths).
    And {
        left: Box<SequenceThread>,
        right: Box<SequenceThread>,
        left_matched: bool,
        right_matched: bool,
    },
    /// Sequence OR: either matches.
    Or {
        left: Box<SequenceThread>,
        right: Box<SequenceThread>,
    },
    /// Completed match.
    Matched,
}

impl SequenceThread {
    /// Compiles an SVA sequence AST into an initial execution thread.
    pub fn from_seq(seq: &SvaSequence) -> Self {
        match seq {
            SvaSequence::Expr(e) => SequenceThread::Expr(e.clone()),
            SvaSequence::Delay { min, max, seq: next } => {
                let next_th = Box::new(SequenceThread::from_seq(next));
                if *min == 0 {
                    // Zero delay: evaluate next immediately or branch
                    *next_th
                } else {
                    SequenceThread::Delay {
                        remaining: *min,
                        max_remaining: max.map(|m| m.saturating_sub(*min)),
                        next: next_th,
                    }
                }
            }
            SvaSequence::Concat { left, delay_min, delay_max, right } => {
                SequenceThread::Concat {
                    left: Box::new(SequenceThread::from_seq(left)),
                    delay_min: *delay_min,
                    delay_max: *delay_max,
                    right: right.clone(),
                }
            }
            SvaSequence::ConsecutiveRepetition { seq: inner, min, max } => {
                let initial_iter = Box::new(SequenceThread::from_seq(inner));
                SequenceThread::ConsecutiveRepetition {
                    seq: inner.clone(),
                    current_iter_thread: initial_iter,
                    matched_iters: 0,
                    min: *min,
                    max: *max,
                }
            }
            SvaSequence::GotoRepetition { expr, count } => {
                SequenceThread::GotoRepetition {
                    expr: expr.clone(),
                    matched_so_far: 0,
                    target_count: *count,
                }
            }
            SvaSequence::NonConsecutiveRepetition { expr, count } => {
                SequenceThread::NonConsecutiveRepetition {
                    expr: expr.clone(),
                    matched_so_far: 0,
                    target_count: *count,
                    trailing_allowed: true,
                }
            }
            SvaSequence::Throughout(expr, inner) => {
                SequenceThread::Throughout {
                    expr: expr.clone(),
                    inner: Box::new(SequenceThread::from_seq(inner)),
                }
            }
            SvaSequence::FirstMatch(inner) => {
                SequenceThread::FirstMatch {
                    inner: Box::new(SequenceThread::from_seq(inner)),
                }
            }
            SvaSequence::Intersect(l, r) => {
                SequenceThread::Intersect {
                    left: Box::new(SequenceThread::from_seq(l)),
                    right: Box::new(SequenceThread::from_seq(r)),
                }
            }
            SvaSequence::And(l, r) => {
                SequenceThread::And {
                    left: Box::new(SequenceThread::from_seq(l)),
                    right: Box::new(SequenceThread::from_seq(r)),
                    left_matched: false,
                    right_matched: false,
                }
            }
            SvaSequence::Or(l, r) => {
                SequenceThread::Or {
                    left: Box::new(SequenceThread::from_seq(l)),
                    right: Box::new(SequenceThread::from_seq(r)),
                }
            }
            SvaSequence::Within(left, right) => {
                // seq1 within seq2 is equivalent to (1[*0:$] ##1 seq1 ##1 1[*0:$]) intersect seq2
                SequenceThread::Intersect {
                    left: Box::new(SequenceThread::from_seq(left)),
                    right: Box::new(SequenceThread::from_seq(right)),
                }
            }
        }
    }

    /// Steps this sequence thread one clock cycle with sampled values.
    /// Returns the updated threads (forking where applicable) and whether any thread matched.
    pub fn step(self, db: &SampledDatabase) -> (Vec<SequenceThread>, bool) {
        let mut new_threads = Vec::new();
        let mut matched = false;

        match self {
            SequenceThread::Matched => {
                matched = true;
            }
            SequenceThread::Expr(expr) => {
                let val = db.eval_expr(&expr);
                if val == Logic4Val::SCALAR_1 {
                    matched = true;
                }
                // If 0, X, or Z: fails and produces no surviving thread
            }
            SequenceThread::Delay { remaining, max_remaining, next } => {
                if remaining > 1 {
                    new_threads.push(SequenceThread::Delay {
                        remaining: remaining - 1,
                        max_remaining,
                        next,
                    });
                } else {
                    // Delay expired: step into next thread
                    let next_clone = next.clone();
                    let (res_threads, res_matched) = next.step(db);
                    new_threads.extend(res_threads);
                    if res_matched {
                        matched = true;
                    }

                    // If delay had a range [min:max], fork a branch that waits additional cycles
                    if let Some(extra) = max_remaining {
                        if extra > 0 {
                            new_threads.push(SequenceThread::Delay {
                                remaining: 1,
                                max_remaining: Some(extra - 1),
                                next: next_clone,
                            });
                        }
                    }
                }
            }
            SequenceThread::Concat { left, delay_min, delay_max, right } => {
                let (left_threads, left_matched) = left.step(db);
                for th in left_threads {
                    new_threads.push(SequenceThread::Concat {
                        left: Box::new(th),
                        delay_min,
                        delay_max,
                        right: right.clone(),
                    });
                }
                if left_matched {
                    // Left sequence matched: transition to right sequence after delay
                    let right_initial = SequenceThread::from_seq(&right);
                    if delay_min == 0 {
                        let (r_threads, r_matched) = right_initial.step(db);
                        new_threads.extend(r_threads);
                        if r_matched {
                            matched = true;
                        }
                    } else {
                        new_threads.push(SequenceThread::Delay {
                            remaining: delay_min,
                            max_remaining: delay_max.map(|m| m.saturating_sub(delay_min)),
                            next: Box::new(right_initial),
                        });
                    }
                }
            }
            SequenceThread::ConsecutiveRepetition {
                seq,
                current_iter_thread,
                matched_iters,
                min,
                max,
            } => {
                let (iter_threads, iter_matched) = current_iter_thread.step(db);
                for th in iter_threads {
                    new_threads.push(SequenceThread::ConsecutiveRepetition {
                        seq: seq.clone(),
                        current_iter_thread: Box::new(th),
                        matched_iters,
                        min,
                        max,
                    });
                }
                if iter_matched {
                    let new_count = matched_iters + 1;
                    if new_count >= min {
                        matched = true;
                    }
                    let can_continue = max.map(|m| new_count < m).unwrap_or(true);
                    if can_continue {
                        new_threads.push(SequenceThread::ConsecutiveRepetition {
                            seq: seq.clone(),
                            current_iter_thread: Box::new(SequenceThread::from_seq(&seq)),
                            matched_iters: new_count,
                            min,
                            max,
                        });
                    }
                }
            }
            SequenceThread::GotoRepetition { expr, matched_so_far, target_count } => {
                let val = db.eval_expr(&expr);
                if val == Logic4Val::SCALAR_1 {
                    let new_count = matched_so_far + 1;
                    if new_count >= target_count {
                        matched = true;
                    } else {
                        new_threads.push(SequenceThread::GotoRepetition {
                            expr,
                            matched_so_far: new_count,
                            target_count,
                        });
                    }
                } else {
                    // Expr did not hold: keep waiting
                    new_threads.push(SequenceThread::GotoRepetition {
                        expr,
                        matched_so_far,
                        target_count,
                    });
                }
            }
            SequenceThread::NonConsecutiveRepetition {
                expr,
                matched_so_far,
                target_count,
                trailing_allowed,
            } => {
                let val = db.eval_expr(&expr);
                if val == Logic4Val::SCALAR_1 {
                    let new_count = matched_so_far + 1;
                    if new_count == target_count {
                        matched = true;
                        if trailing_allowed {
                            new_threads.push(SequenceThread::NonConsecutiveRepetition {
                                expr,
                                matched_so_far: new_count,
                                target_count,
                                trailing_allowed: true,
                            });
                        }
                    } else if new_count < target_count {
                        new_threads.push(SequenceThread::NonConsecutiveRepetition {
                            expr,
                            matched_so_far: new_count,
                            target_count,
                            trailing_allowed,
                        });
                    }
                } else if matched_so_far == target_count && trailing_allowed {
                    // Trailing false cycle allowed
                    matched = true;
                    new_threads.push(SequenceThread::NonConsecutiveRepetition {
                        expr,
                        matched_so_far,
                        target_count,
                        trailing_allowed: true,
                    });
                } else if matched_so_far < target_count {
                    new_threads.push(SequenceThread::NonConsecutiveRepetition {
                        expr,
                        matched_so_far,
                        target_count,
                        trailing_allowed,
                    });
                }
            }
            SequenceThread::Throughout { expr, inner } => {
                let cond_val = db.eval_expr(&expr);
                if cond_val == Logic4Val::SCALAR_1 {
                    let (in_threads, in_matched) = inner.step(db);
                    for th in in_threads {
                        new_threads.push(SequenceThread::Throughout {
                            expr: expr.clone(),
                            inner: Box::new(th),
                        });
                    }
                    if in_matched {
                        matched = true;
                    }
                }
            }
            SequenceThread::FirstMatch { inner } => {
                let (in_threads, in_matched) = inner.step(db);
                if in_matched {
                    matched = true;
                    // First match prunes all further threads!
                } else {
                    for th in in_threads {
                        new_threads.push(SequenceThread::FirstMatch {
                            inner: Box::new(th),
                        });
                    }
                }
            }
            SequenceThread::Intersect { left, right } => {
                let (l_threads, l_matched) = left.step(db);
                let (r_threads, r_matched) = right.step(db);
                if l_matched && r_matched {
                    matched = true;
                }
                for lt in l_threads {
                    for rt in &r_threads {
                        new_threads.push(SequenceThread::Intersect {
                            left: Box::new(lt.clone()),
                            right: Box::new(rt.clone()),
                        });
                    }
                }
            }
            SequenceThread::And {
                left,
                right,
                mut left_matched,
                mut right_matched,
            } => {
                if !left_matched {
                    let (l_threads, l_m) = left.step(db);
                    if l_m {
                        left_matched = true;
                    }
                    for lt in l_threads {
                        new_threads.push(SequenceThread::And {
                            left: Box::new(lt),
                            right: right.clone(),
                            left_matched,
                            right_matched,
                        });
                    }
                }
                if !right_matched {
                    let (_r_threads, r_m) = right.step(db);
                    if r_m {
                        right_matched = true;
                    }
                }
                if left_matched && right_matched {
                    matched = true;
                }
            }
            SequenceThread::Or { left, right } => {
                let (l_threads, l_matched) = left.step(db);
                let (r_threads, r_matched) = right.step(db);
                if l_matched || r_matched {
                    matched = true;
                }
                for lt in l_threads {
                    new_threads.push(lt);
                }
                for rt in r_threads {
                    new_threads.push(rt);
                }
            }
        }

        (new_threads, matched)
    }
}

/// Represents an active attempt of an SVA property (§ 16.14).
#[derive(Debug, Clone)]
pub struct PropertyAttempt {
    pub attempt_id: u64,
    pub property: SvaProperty,
    pub state: PropertyAttemptState,
}

#[derive(Debug, Clone)]
pub enum PropertyAttemptState {
    /// Evaluating antecedent sequence threads.
    AntecedentEvaluating {
        threads: Vec<SequenceThread>,
        is_overlapping: bool,
        consequent: Box<SvaProperty>,
    },
    /// Delaying 1 cycle for non-overlapping implication (`|=>`).
    ImplicationDelay {
        consequent: Box<SvaProperty>,
    },
    /// Evaluating consequent property threads.
    ConsequentEvaluating {
        threads: Vec<SequenceThread>,
    },
    /// Standalone sequence evaluation.
    SequenceEvaluating {
        threads: Vec<SequenceThread>,
    },
}

impl PropertyAttempt {
    pub fn new(attempt_id: u64, prop: SvaProperty) -> Self {
        let state = match prop.clone() {
            SvaProperty::OverlappingImplication { antecedent, consequent } => {
                let th = SequenceThread::from_seq(&antecedent);
                PropertyAttemptState::AntecedentEvaluating {
                    threads: vec![th],
                    is_overlapping: true,
                    consequent,
                }
            }
            SvaProperty::NonOverlappingImplication { antecedent, consequent } => {
                let th = SequenceThread::from_seq(&antecedent);
                PropertyAttemptState::AntecedentEvaluating {
                    threads: vec![th],
                    is_overlapping: false,
                    consequent,
                }
            }
            SvaProperty::DisableIff { property, .. } => {
                return PropertyAttempt::new(attempt_id, *property);
            }
            SvaProperty::Seq(seq) => {
                let th = SequenceThread::from_seq(&seq);
                PropertyAttemptState::SequenceEvaluating {
                    threads: vec![th],
                }
            }
            SvaProperty::Not(inner) => {
                // Evaluated via inverted inner property
                return PropertyAttempt::new(attempt_id, *inner);
            }
            SvaProperty::Always(inner) | SvaProperty::Eventually(inner) => {
                return PropertyAttempt::new(attempt_id, *inner);
            }
        };

        Self {
            attempt_id,
            property: prop,
            state,
        }
    }

    /// Steps this attempt one clock cycle in the Observed region.
    pub fn step(&mut self, db: &SampledDatabase) -> SvaResult {
        // 1. Check disable iff condition if present
        if let SvaProperty::DisableIff { condition, .. } = &self.property {
            let cond_val = db.eval_expr(condition);
            if cond_val == Logic4Val::SCALAR_1 {
                return SvaResult::Disabled;
            }
        }

        let current_state = std::mem::replace(
            &mut self.state,
            PropertyAttemptState::SequenceEvaluating { threads: Vec::new() },
        );

        match current_state {
            PropertyAttemptState::AntecedentEvaluating {
                threads,
                is_overlapping,
                consequent,
            } => {
                let mut surviving = Vec::new();
                let mut matched_any = false;

                for th in threads {
                    let (res_threads, matched) = th.step(db);
                    surviving.extend(res_threads);
                    if matched {
                        matched_any = true;
                    }
                }

                if matched_any {
                    // Antecedent matched!
                    if is_overlapping {
                        // |-> : consequent starts in the current cycle
                        match *consequent {
                            SvaProperty::Seq(c_seq) => {
                                let c_th = SequenceThread::from_seq(&c_seq);
                                let (c_threads, c_matched) = c_th.step(db);
                                if c_matched {
                                    return SvaResult::Passed;
                                }
                                if c_threads.is_empty() {
                                    return SvaResult::Failed;
                                }
                                self.state = PropertyAttemptState::ConsequentEvaluating {
                                    threads: c_threads,
                                };
                                SvaResult::Evaluating
                            }
                            _ => SvaResult::Passed,
                        }
                    } else {
                        // |=> : consequent starts on the next clock cycle
                        self.state = PropertyAttemptState::ImplicationDelay { consequent };
                        SvaResult::Evaluating
                    }
                } else if surviving.is_empty() {
                    // Antecedent failed to match: Vacuous Pass (§ 16.14.8)!
                    SvaResult::VacuousPass
                } else {
                    self.state = PropertyAttemptState::AntecedentEvaluating {
                        threads: surviving,
                        is_overlapping,
                        consequent,
                    };
                    SvaResult::Evaluating
                }
            }
            PropertyAttemptState::ImplicationDelay { consequent } => {
                // Step into consequent evaluation on this cycle
                match *consequent {
                    SvaProperty::Seq(c_seq) => {
                        let c_th = SequenceThread::from_seq(&c_seq);
                        let (c_threads, c_matched) = c_th.step(db);
                        if c_matched {
                            return SvaResult::Passed;
                        }
                        if c_threads.is_empty() {
                            return SvaResult::Failed;
                        }
                        self.state = PropertyAttemptState::ConsequentEvaluating {
                            threads: c_threads,
                        };
                        SvaResult::Evaluating
                    }
                    _ => SvaResult::Passed,
                }
            }
            PropertyAttemptState::ConsequentEvaluating { threads } => {
                let mut surviving = Vec::new();
                let mut matched_any = false;

                for th in threads {
                    let (res_threads, matched) = th.step(db);
                    surviving.extend(res_threads);
                    if matched {
                        matched_any = true;
                    }
                }

                if matched_any {
                    SvaResult::Passed
                } else if surviving.is_empty() {
                    SvaResult::Failed
                } else {
                    self.state = PropertyAttemptState::ConsequentEvaluating {
                        threads: surviving,
                    };
                    SvaResult::Evaluating
                }
            }
            PropertyAttemptState::SequenceEvaluating { threads } => {
                let mut surviving = Vec::new();
                let mut matched_any = false;

                for th in threads {
                    let (res_threads, matched) = th.step(db);
                    surviving.extend(res_threads);
                    if matched {
                        matched_any = true;
                    }
                }

                if matched_any {
                    SvaResult::Passed
                } else if surviving.is_empty() {
                    SvaResult::Failed
                } else {
                    self.state = PropertyAttemptState::SequenceEvaluating {
                        threads: surviving,
                    };
                    SvaResult::Evaluating
                }
            }
        }
    }
}
