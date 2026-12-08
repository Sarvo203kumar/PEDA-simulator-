//! SVA Abstract Syntax Tree (AST)
//!
//! Implements IEEE 1800-2023 § 16 SystemVerilog Assertions expressions,
//! temporal sequence operators, and property specifications.

use sim_core::logic4::Logic4Val;

/// Boolean or sampled expression within SVA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvaExpr {
    /// Constant 4-state literal.
    Literal(Logic4Val),
    /// Signal identifier name (hierarchical or simple).
    Signal(String),
    /// Logical inversion: `!expr` or `~expr`.
    Not(Box<SvaExpr>),
    /// Logical AND: `expr && expr`.
    And(Box<SvaExpr>, Box<SvaExpr>),
    /// Logical OR: `expr || expr`.
    Or(Box<SvaExpr>, Box<SvaExpr>),
    /// Equality comparison: `expr == expr`.
    Eq(Box<SvaExpr>, Box<SvaExpr>),
    /// Inequality comparison: `expr != expr`.
    Neq(Box<SvaExpr>, Box<SvaExpr>),
    /// Sampled value in Preponed region: `$sampled(expr)`.
    Sampled(Box<SvaExpr>),
    /// Rising edge detection: `$rose(sig)`.
    Rose(String),
    /// Falling edge detection: `$fell(sig)`.
    Fell(String),
    /// Stability check: `$stable(sig)`.
    Stable(String),
    /// Prior sampled value: `$past(sig, [cycles])`.
    Past(String, usize),
    /// Unknown check: `$isunknown(sig)`.
    IsUnknown(String),
}

/// Temporal sequence expression in SVA (§ 16.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvaSequence {
    /// Single cycle boolean expression.
    Expr(SvaExpr),
    /// Delay range prefix: `##[min:max] seq` or `##delay seq`.
    /// `max: None` represents unbounded delay `##[min:$]`.
    Delay {
        min: usize,
        max: Option<usize>,
        seq: Box<SvaSequence>,
    },
    /// Sequence concatenation: `seq1 ##1 seq2` or `seq1 ##[min:max] seq2`.
    Concat {
        left: Box<SvaSequence>,
        delay_min: usize,
        delay_max: Option<usize>,
        right: Box<SvaSequence>,
    },
    /// Consecutive repetition: `seq [*count]` or `seq [*min:max]`.
    ConsecutiveRepetition {
        seq: Box<SvaSequence>,
        min: usize,
        max: Option<usize>,
    },
    /// Non-consecutive repetition: `expr [=count]`.
    NonConsecutiveRepetition {
        expr: SvaExpr,
        count: usize,
    },
    /// Goto repetition: `expr [->count]`.
    GotoRepetition {
        expr: SvaExpr,
        count: usize,
    },
    /// Non-length-matching sequence AND: `seq1 and seq2`.
    And(Box<SvaSequence>, Box<SvaSequence>),
    /// Length-matching sequence intersection: `seq1 intersect seq2`.
    Intersect(Box<SvaSequence>, Box<SvaSequence>),
    /// Sequence OR: `seq1 or seq2`.
    Or(Box<SvaSequence>, Box<SvaSequence>),
    /// First-match operator: `first_match(seq)`.
    FirstMatch(Box<SvaSequence>),
    /// Throughout condition: `expr throughout seq`.
    Throughout(SvaExpr, Box<SvaSequence>),
    /// Sequence containment: `seq1 within seq2`.
    Within(Box<SvaSequence>, Box<SvaSequence>),
}

/// SVA Property expression (§ 16.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvaProperty {
    /// Pure sequence evaluated as a property.
    Seq(SvaSequence),
    /// Overlapping implication: `seq |-> prop`.
    OverlappingImplication {
        antecedent: SvaSequence,
        consequent: Box<SvaProperty>,
    },
    /// Non-overlapping implication: `seq |=> prop`.
    NonOverlappingImplication {
        antecedent: SvaSequence,
        consequent: Box<SvaProperty>,
    },
    /// Disable condition: `disable iff (condition) prop`.
    DisableIff {
        condition: SvaExpr,
        property: Box<SvaProperty>,
    },
    /// Inverted property: `not prop`.
    Not(Box<SvaProperty>),
    /// Invariant: `always prop`.
    Always(Box<SvaProperty>),
    /// Eventual property: `s_eventually prop`.
    Eventually(Box<SvaProperty>),
}

/// SVA Directive type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvaDirectiveKind {
    Assert,
    Assume,
    Cover,
}

/// Verification directive binding a property to a label and action block.
#[derive(Debug, Clone)]
pub struct SvaDirective {
    pub name: String,
    pub kind: SvaDirectiveKind,
    pub clock_signal: String,
    pub is_posedge: bool,
    pub property: SvaProperty,
    pub error_msg: Option<String>,
}

impl SvaDirective {
    pub fn new_assert(
        name: impl Into<String>,
        clock_signal: impl Into<String>,
        is_posedge: bool,
        property: SvaProperty,
        error_msg: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            kind: SvaDirectiveKind::Assert,
            clock_signal: clock_signal.into(),
            is_posedge,
            property,
            error_msg,
        }
    }

    pub fn new_cover(
        name: impl Into<String>,
        clock_signal: impl Into<String>,
        is_posedge: bool,
        property: SvaProperty,
    ) -> Self {
        Self {
            name: name.into(),
            kind: SvaDirectiveKind::Cover,
            clock_signal: clock_signal.into(),
            is_posedge,
            property,
            error_msg: None,
        }
    }
}
