use std::collections::HashSet;
use eda_solver::ast::{
    Constraint, ConstraintBlock, DistWeight, RandomVar, RelOp, ValueOrVar,
};
use eda_solver::prng::Prng;
use eda_solver::solver::{CrvSolver, SolverTier};
use eda_solver::tier1_icp::RandcState;

#[test]
fn test_crv_linear_ranges_and_inside() {
    let mut solver = CrvSolver::new(0x1234_5678_9ABC_DEF0);
    let mut block = ConstraintBlock::new("test_packet");

    // var addr: [0:255]
    block.add_var(RandomVar::new("addr", 0, 255));
    // var len: [1:64]
    block.add_var(RandomVar::new("len", 1, 64));

    // addr inside {[10:30], [100:120]}
    block.add_constraint(Constraint::Range {
        var_name: "addr".to_string(),
        intervals: vec![(10, 30), (100, 120)],
    });

    // len > 16
    block.add_constraint(Constraint::Relational {
        left_var: "len".to_string(),
        op: RelOp::Gt,
        right: ValueOrVar::Const(16),
    });

    for _ in 0..100 {
        let sol = solver.solve(&block).expect("Constraint should be satisfiable");
        let addr = sol["addr"];
        let len = sol["len"];

        assert!((10..=30).contains(&addr) || (100..=120).contains(&addr), "addr {} out of range", addr);
        assert!(len > 16 && len <= 64, "len {} out of bounds", len);
    }

    assert_eq!(solver.last_tier_used(), SolverTier::Tier1BddIcp);
}

#[test]
fn test_crv_randc_cyclic_permutation() {
    let mut prng = Prng::new(0xCAFE_BABE);
    let mut randc = RandcState::new(0, 7, &mut prng);

    // First cycle: 8 draws must produce all values {0..7} without duplicate
    let mut seen = HashSet::new();
    for _ in 0..8 {
        let val = randc.next_value(&mut prng);
        assert!(val >= 0 && val <= 7);
        let inserted = seen.insert(val);
        assert!(inserted, "Duplicate value {} in randc cycle!", val);
    }
    assert_eq!(seen.len(), 8, "Expected 8 unique values in first cycle");

    // Second cycle: should reset and produce another permutation of {0..7}
    let mut seen2 = HashSet::new();
    for _ in 0..8 {
        let val = randc.next_value(&mut prng);
        seen2.insert(val);
    }
    assert_eq!(seen2.len(), 8, "Expected 8 unique values in second cycle");
}

#[test]
fn test_crv_chi_square_distribution() {
    let mut solver = CrvSolver::new(0x5EED_0001);
    let mut block = ConstraintBlock::new("dist_block");

    // var mode: [0:2]
    block.add_var(RandomVar::new("mode", 0, 2));

    // mode dist { 0 := 20, 1 := 50, 2 := 30 } (20%, 50%, 30%)
    block.add_constraint(Constraint::Distribution {
        var_name: "mode".to_string(),
        ranges: vec![
            ((0, 0), DistWeight::PerValue(20)),
            ((1, 1), DistWeight::PerValue(50)),
            ((2, 2), DistWeight::PerValue(30)),
        ],
    });

    let trials = 10_000;
    let mut counts = [0u32; 3];

    for _ in 0..trials {
        let sol = solver.solve(&block).expect("Solve should succeed");
        let m = sol["mode"] as usize;
        counts[m] += 1;
    }

    println!("Distribution results ({} trials):", trials);
    println!("  mode 0 (expected 20% = 2000): {}", counts[0]);
    println!("  mode 1 (expected 50% = 5000): {}", counts[1]);
    println!("  mode 2 (expected 30% = 3000): {}", counts[2]);

    // Pearson's Chi-Square Test
    let expected = [0.20 * trials as f64, 0.50 * trials as f64, 0.30 * trials as f64];
    let mut chi_square = 0.0;
    for i in 0..3 {
        let o = counts[i] as f64;
        let e = expected[i];
        chi_square += ((o - e) * (o - e)) / e;
    }

    println!("Chi-Square value: {:.4} (critical threshold for df=2, p=0.01 is 9.21)", chi_square);
    assert!(
        chi_square < 9.21,
        "Chi-square test failed with {:.4} >= 9.21 (distribution is biased)",
        chi_square
    );
}

#[test]
fn test_crv_tier2_cyclic_dependencies() {
    let mut solver = CrvSolver::new(0x9999_8888);
    let mut block = ConstraintBlock::new("cyclic_block");

    // var a: [1:10], b: [1:10], c: [1:10]
    block.add_var(RandomVar::new("a", 1, 10));
    block.add_var(RandomVar::new("b", 1, 10));
    block.add_var(RandomVar::new("c", 1, 10));

    // Cyclic constraints: a < b, b < c, c < a + 5
    block.add_constraint(Constraint::Relational {
        left_var: "a".to_string(),
        op: RelOp::Lt,
        right: ValueOrVar::Var("b".to_string()),
    });
    block.add_constraint(Constraint::Relational {
        left_var: "b".to_string(),
        op: RelOp::Lt,
        right: ValueOrVar::Var("c".to_string()),
    });
    block.add_constraint(Constraint::LinearSum {
        terms: vec![(1, "c".to_string()), (-1, "a".to_string())],
        op: RelOp::Lt,
        bound: 5,
    });

    let sol = solver.solve(&block).expect("Tier 2 SMT should resolve cyclic constraints");
    let a = sol["a"];
    let b = sol["b"];
    let c = sol["c"];

    println!("Solved cyclic constraint: a={}, b={}, c={}", a, b, c);
    assert!(a < b, "Expected a < b");
    assert!(b < c, "Expected b < c");
    assert!(c - a < 5, "Expected c - a < 5");
    assert_eq!(solver.last_tier_used(), SolverTier::Tier2SmtFallback);
}

#[test]
fn test_crv_soft_and_inline_randomize_with() {
    let mut solver = CrvSolver::new(0x1122_3344);
    let mut block = ConstraintBlock::new("soft_block");

    block.add_var(RandomVar::new("priority", 0, 100));

    // Soft constraint: default priority == 10
    block.add_constraint(Constraint::Soft {
        constraint: Box::new(Constraint::Relational {
            left_var: "priority".to_string(),
            op: RelOp::Eq,
            right: ValueOrVar::Const(10),
        }),
    });

    // Solve without inline: soft constraint applies
    let sol1 = solver.solve(&block).unwrap();
    assert_eq!(sol1["priority"], 10, "Soft constraint should set priority to 10");

    // Inline randomize() with: overrides soft constraint with priority == 99
    let inline = [Constraint::Relational {
        left_var: "priority".to_string(),
        op: RelOp::Eq,
        right: ValueOrVar::Const(99),
    }];
    let sol2 = solver.solve_with(&block, &inline).unwrap();
    assert_eq!(sol2["priority"], 99, "Inline constraint should override soft constraint to 99");
}
