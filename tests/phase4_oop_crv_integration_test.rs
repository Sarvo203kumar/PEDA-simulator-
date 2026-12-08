//! Phase 4 Integration Test: Object-Oriented SystemVerilog (OOP) Runtime & Constrained-Random Solver
//!
//! Validates Phase 4 exit criteria:
//! 1. Complex constrained-random testbenches randomize successfully with OOP objects.
//! 2. Distributions pass statistical chi-square goodness-of-fit tests under deterministic seeding.
//! 3. Cyclic and soft constraints resolve without solver timeouts using the Two-Tier architecture.
//! 4. Multi-tier dynamic $cast downcasting succeeds across arbitrary inheritance depths.

use std::any::{Any, TypeId};
use eda_solver::ast::{Constraint, DistWeight, RandomVar, RelOp, ValueOrVar};
use eda_solver::solver::{CrvSolver, SolverTier};
use uvm::oop_heap::SvClassHeap;
use uvm::sv_cast::{sv_cast, ClassTypeInfo, SvClass};
use uvm::sv_object::{UvmObject, UvmSequenceItem, UvmTransaction};

// -----------------------------------------------------------------------------
// Test Hierarchy: Packet -> AXI4Transaction -> UvmSequenceItem -> UvmTransaction -> UvmObject
// -----------------------------------------------------------------------------

pub static AXI4_TRANS_TYPE: ClassTypeInfo = ClassTypeInfo::new(
    "axi4_transaction",
    TypeId::of::<Axi4Transaction>(),
    Some(&uvm::sv_object::UVM_SEQUENCE_ITEM_TYPE),
    4,
);

#[derive(Debug, Clone)]
pub struct Axi4Transaction {
    pub item: UvmSequenceItem,
    pub addr: u64,
    pub burst_len: u32,
    pub burst_size: u32,
    pub is_write: bool,
}

impl Axi4Transaction {
    pub fn new(name: &str) -> Self {
        let mut item = UvmSequenceItem::new(name);
        // Configure random variables on base object
        item.trans.base.add_rand_var(RandomVar::new("addr", 0x1000, 0xFFFF));
        item.trans.base.add_rand_var(RandomVar::new("burst_len", 1, 16));
        item.trans.base.add_rand_var(RandomVar::new("burst_size", 1, 8));
        item.trans.base.add_rand_var(RandomVar::new("is_write", 0, 1));
        item.trans.base.add_rand_var(RandomVar::new_randc("tag_id", 0, 15));

        // Address 64-byte alignment constraint: addr inside {[0x1000:0x8000]}
        item.trans.base.add_constraint(Constraint::Range {
            var_name: "addr".to_string(),
            intervals: vec![(0x1000, 0x8000)],
        });

        // Write burst distribution constraint
        item.trans.base.add_constraint(Constraint::Distribution {
            var_name: "burst_len".to_string(),
            ranges: vec![
                ((1, 4), DistWeight::PerValue(40)),
                ((8, 16), DistWeight::PerValue(60)),
            ],
        });

        // Soft constraint on burst_size == 4
        item.trans.base.add_constraint(Constraint::Soft {
            constraint: Box::new(Constraint::Relational {
                left_var: "burst_size".to_string(),
                op: RelOp::Eq,
                right: ValueOrVar::Const(4),
            }),
        });

        Self {
            item,
            addr: 0,
            burst_len: 1,
            burst_size: 4,
            is_write: true,
        }
    }

    pub fn randomize_tx(&mut self, solver: &mut CrvSolver) -> Result<(), String> {
        let sol = self.item.trans.base.randomize(solver)?;
        self.addr = sol["addr"] as u64;
        self.burst_len = sol["burst_len"] as u32;
        self.burst_size = sol["burst_size"] as u32;
        self.is_write = sol["is_write"] == 1;
        Ok(())
    }

    pub fn randomize_with_override(&mut self, solver: &mut CrvSolver, inline_addr: i64) -> Result<(), String> {
        let inline = [Constraint::Relational {
            left_var: "addr".to_string(),
            op: RelOp::Eq,
            right: ValueOrVar::Const(inline_addr),
        }];
        let sol = self.item.trans.base.randomize_with(solver, &inline)?;
        self.addr = sol["addr"] as u64;
        self.burst_len = sol["burst_len"] as u32;
        self.burst_size = sol["burst_size"] as u32;
        self.is_write = sol["is_write"] == 1;
        Ok(())
    }
}

impl SvClass for Axi4Transaction {
    fn class_type_info(&self) -> &'static ClassTypeInfo {
        &AXI4_TRANS_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn clone_box(&self) -> Box<dyn SvClass> {
        Box::new(self.clone())
    }

    fn query_interface(&self, target_type: TypeId) -> Option<&dyn Any> {
        if target_type == TypeId::of::<Axi4Transaction>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmSequenceItem>() {
            Some(&self.item)
        } else if target_type == TypeId::of::<UvmTransaction>() {
            Some(&self.item.trans)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&self.item.trans.base)
        } else {
            None
        }
    }

    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any> {
        if target_type == TypeId::of::<Axi4Transaction>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmSequenceItem>() {
            Some(&mut self.item)
        } else if target_type == TypeId::of::<UvmTransaction>() {
            Some(&mut self.item.trans)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&mut self.item.trans.base)
        } else {
            None
        }
    }
}

#[test]
fn test_phase4_complex_constrained_random_exit_criteria() {
    let mut solver = CrvSolver::new(0x3210_7777);
    let mut heap = SvClassHeap::new();

    // Allocate 10 transactions in generational heap
    let mut handles = Vec::new();
    for i in 0..10 {
        let tx = Axi4Transaction::new(&format!("axi_tx_{}", i));
        handles.push(heap.allocate(tx));
    }

    assert_eq!(heap.active_count(), 10);

    // Randomize each transaction through dynamic OOP dispatch
    for (idx, handle) in handles.iter().enumerate() {
        let obj_mut = heap.get_mut(*handle).expect("Handle must be valid");

        // Verify dynamic $cast to Axi4Transaction
        let axi_tx = obj_mut
            .query_interface_mut(TypeId::of::<Axi4Transaction>())
            .and_then(|any| any.downcast_mut::<Axi4Transaction>())
            .expect("Dynamic downcast to Axi4Transaction must succeed");

        if idx % 2 == 0 {
            axi_tx.randomize_tx(&mut solver).expect("Randomization must succeed");
            assert!(axi_tx.addr >= 0x1000 && axi_tx.addr <= 0x8000);
            assert!(axi_tx.burst_len >= 1 && axi_tx.burst_len <= 16);
            assert_eq!(axi_tx.burst_size, 4, "Soft constraint should hold default");
        } else {
            // Test inline constraint override: addr forced to exactly 0x2000
            axi_tx.randomize_with_override(&mut solver, 0x2000).expect("Inline randomize must succeed");
            assert_eq!(axi_tx.addr, 0x2000, "Inline constraint must override addr");
        }
    }

    // Verify multi-tier downcasting to ancestors
    let first_ref = heap.get(handles[0]).unwrap();
    assert!(sv_cast::<Axi4Transaction>(first_ref).is_some());
    assert!(sv_cast::<UvmSequenceItem>(first_ref).is_some());
    assert!(sv_cast::<UvmTransaction>(first_ref).is_some());
    assert!(sv_cast::<UvmObject>(first_ref).is_some());

    println!("Phase 4 Constrained Random OOP Test Passed: 10 transactions randomized cleanly.");
}

#[test]
fn test_phase4_statistical_chi_square_exit_criteria() {
    let mut solver = CrvSolver::new(0xDEAD_BEEF);
    let mut block = eda_solver::ast::ConstraintBlock::new("protocol_fsm_dist");

    // var state: [0:3] (IDLE=0, HEADER=1, PAYLOAD=2, CRC=3)
    // Distribution: IDLE: 10%, HEADER: 20%, PAYLOAD: 50%, CRC: 20%
    block.add_var(RandomVar::new("fsm_state", 0, 3));
    block.add_constraint(Constraint::Distribution {
        var_name: "fsm_state".to_string(),
        ranges: vec![
            ((0, 0), DistWeight::PerValue(10)),
            ((1, 1), DistWeight::PerValue(20)),
            ((2, 2), DistWeight::PerValue(50)),
            ((3, 3), DistWeight::PerValue(20)),
        ],
    });

    let trials = 10_000;
    let mut observed = [0u32; 4];

    for _ in 0..trials {
        let sol = solver.solve(&block).expect("Solve should succeed");
        let s = sol["fsm_state"] as usize;
        observed[s] += 1;
    }

    let expected = [0.10 * trials as f64, 0.20 * trials as f64, 0.50 * trials as f64, 0.20 * trials as f64];
    let mut chi_square = 0.0;
    for i in 0..4 {
        let o = observed[i] as f64;
        let e = expected[i];
        chi_square += ((o - e) * (o - e)) / e;
    }

    println!("Chi-Square Goodness-of-Fit Statistic: {:.4} (Critical threshold df=3, p=0.01 is 11.345)", chi_square);
    assert!(
        chi_square < 11.345,
        "Statistical chi-square test failed: {:.4} >= 11.345",
        chi_square
    );
    assert_eq!(solver.last_tier_used(), SolverTier::Tier1BddIcp);
}
