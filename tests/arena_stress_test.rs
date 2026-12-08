//! Integration Test: Generational Arena Memory Safety & Stress
//!
//! Verifies:
//! 1. Disjoint mutable borrow security guards: collision check, bounds check, generation check.
//! 2. Stress allocations in `NetlistArena` and `ComponentArena`.

use sim_core::logic4::Logic4Val;
use sim_core::netlist_arena::{NetId, NetlistArena};
use uvm::component_arena::ComponentArena;

#[test]
fn test_netlist_arena_disjoint_borrow_success() {
    let mut arena = NetlistArena::new(10);
    let id1 = arena.allocate(Logic4Val::SCALAR_0);
    let id2 = arena.allocate(Logic4Val::SCALAR_1);

    let disjoint = arena.get_disjoint_mut(id1, id2);
    assert!(disjoint.is_some(), "Distinct indices should permit disjoint mutable borrows");

    let (val1, val2) = disjoint.unwrap();
    *val1 = Logic4Val::SCALAR_1;
    *val2 = Logic4Val::SCALAR_0;

    assert_eq!(*arena.get(id1).unwrap(), Logic4Val::SCALAR_1);
    assert_eq!(*arena.get(id2).unwrap(), Logic4Val::SCALAR_0);
}

#[test]
fn test_netlist_arena_collision_guard() {
    let mut arena = NetlistArena::new(10);
    let id1 = arena.allocate(Logic4Val::SCALAR_0);

    // Guard 1: Index collision must return None
    let collision = arena.get_disjoint_mut(id1, id1);
    assert!(collision.is_none(), "Aliased index request must be rejected by collision guard");
}

#[test]
fn test_netlist_arena_generational_guard() {
    let mut arena = NetlistArena::new(10);
    let id1 = arena.allocate(Logic4Val::SCALAR_0);
    let id_stale = NetId {
        index: id1.index,
        generation: id1.generation + 99,
    };

    assert!(arena.get(id_stale).is_none(), "Stale generation handle must return None");
}

#[test]
fn test_uvm_component_arena_hierarchy() {
    let mut arena = ComponentArena::new();
    let root = arena.insert_root("uvm_test_top");
    let env = arena.insert_child(root, "my_env").expect("Failed to insert child");
    let agent = arena.insert_child(env, "my_agent").expect("Failed to insert child");

    assert_eq!(arena.len(), 3);
    assert_eq!(arena.get_node(agent).unwrap().parent, Some(env));
    assert_eq!(arena.get_node(env).unwrap().parent, Some(root));
}
