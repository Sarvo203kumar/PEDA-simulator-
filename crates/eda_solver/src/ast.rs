//! Constrained-Random Verification (CRV) Abstract Syntax Tree (AST)
//!
//! Strongly typed representation of random variables (`rand`, `randc`),
//! set membership (`inside`), relations, implications, distributions (`dist`),
//! soft constraints, and inline `with` blocks per IEEE 1800-2023 § 18.

/// Random variable definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RandomVar {
    pub name: String,
    pub min_val: i64,
    pub max_val: i64,
    pub is_randc: bool,
}

impl RandomVar {
    pub fn new(name: impl Into<String>, min_val: i64, max_val: i64) -> Self {
        Self {
            name: name.into(),
            min_val,
            max_val,
            is_randc: false,
        }
    }

    pub fn new_randc(name: impl Into<String>, min_val: i64, max_val: i64) -> Self {
        Self {
            name: name.into(),
            min_val,
            max_val,
            is_randc: true,
        }
    }
}

/// Relational comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelOp {
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
}

/// Right-hand side operand: integer constant or another variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueOrVar {
    Const(i64),
    Var(String),
}

/// Weight allocation mode for distribution constraints (`dist`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistWeight {
    /// `:=` operator: assigns weight to every individual value in the range.
    PerValue(u32),
    /// `:/` operator: divides weight equally among all values in the range.
    Divided(u32),
}

/// SystemVerilog constraint expression (§ 18.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Constraint {
    /// Set membership constraint: `var inside {[lower:upper], val, ...}`
    Range {
        var_name: String,
        intervals: Vec<(i64, i64)>,
    },
    /// Inverted set membership: `!(var inside {[...]})`
    NotInRange {
        var_name: String,
        intervals: Vec<(i64, i64)>,
    },
    /// Relational constraint between a variable and a value/variable: `a < b`, `x == 10`
    Relational {
        left_var: String,
        op: RelOp,
        right: ValueOrVar,
    },
    /// Linear combination constraint: `c1*v1 + c2*v2 + ... op bound`
    LinearSum {
        terms: Vec<(i64, String)>,
        op: RelOp,
        bound: i64,
    },
    /// Implication constraint: `cond_var == cond_val -> constraint`
    Implication {
        cond_var: String,
        cond_val: i64,
        constraint: Box<Constraint>,
    },
    /// Conditional if-else constraint: `if (cond) { ... } else { ... }`
    IfElse {
        cond_var: String,
        cond_val: i64,
        then_branch: Box<Constraint>,
        else_branch: Option<Box<Constraint>>,
    },
    /// Distribution constraint: `var dist { range := weight, range :/ weight, ... }`
    Distribution {
        var_name: String,
        ranges: Vec<((i64, i64), DistWeight)>,
    },
    /// Soft constraint: can be overridden if conflict occurs with hard constraints
    Soft {
        constraint: Box<Constraint>,
    },
    /// All variables in the list must take distinct values: `unique { a, b, c }`
    Unique {
        var_names: Vec<String>,
    },
}

/// Complete named constraint block in a SystemVerilog class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintBlock {
    pub name: String,
    pub variables: Vec<RandomVar>,
    pub constraints: Vec<Constraint>,
}

impl ConstraintBlock {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            variables: Vec::new(),
            constraints: Vec::new(),
        }
    }

    pub fn add_var(&mut self, var: RandomVar) {
        self.variables.push(var);
    }

    pub fn add_constraint(&mut self, c: Constraint) {
        self.constraints.push(c);
    }
}
