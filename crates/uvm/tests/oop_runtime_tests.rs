use eda_solver::ast::{Constraint, RandomVar, RelOp, ValueOrVar};
use eda_solver::solver::CrvSolver;
use uvm::oop_heap::SvClassHeap;
use uvm::sv_cast::{sv_cast, ClassTypeInfo, SvClass};
use uvm::sv_object::{UvmObject, UvmSequenceItem, UvmTransaction};
use uvm::vtable::VTable;
use std::any::{Any, TypeId};

// Define custom derived class: EthPacket extends UvmSequenceItem
pub static ETH_PACKET_TYPE: ClassTypeInfo = ClassTypeInfo::new(
    "eth_packet",
    TypeId::of::<EthPacket>(),
    Some(&uvm::sv_object::UVM_SEQUENCE_ITEM_TYPE),
    4,
);

#[derive(Debug, Clone)]
pub struct EthPacket {
    pub seq_item: UvmSequenceItem,
    pub src_mac: u64,
    pub dst_mac: u64,
}

impl EthPacket {
    pub fn new(name: &str) -> Self {
        Self {
            seq_item: UvmSequenceItem::new(name),
            src_mac: 0x00_11_22_33_44_55,
            dst_mac: 0xFF_FF_FF_FF_FF_FF,
        }
    }
}

impl SvClass for EthPacket {
    fn class_type_info(&self) -> &'static ClassTypeInfo {
        &ETH_PACKET_TYPE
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
        if target_type == TypeId::of::<EthPacket>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmSequenceItem>() {
            Some(&self.seq_item)
        } else if target_type == TypeId::of::<UvmTransaction>() {
            Some(&self.seq_item.trans)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&self.seq_item.trans.base)
        } else {
            None
        }
    }

    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any> {
        if target_type == TypeId::of::<EthPacket>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmSequenceItem>() {
            Some(&mut self.seq_item)
        } else if target_type == TypeId::of::<UvmTransaction>() {
            Some(&mut self.seq_item.trans)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&mut self.seq_item.trans.base)
        } else {
            None
        }
    }

    fn convert2string(&self) -> String {
        format!("eth_packet '{}' (src: {:012X}, dst: {:012X})", self.seq_item.trans.base.name, self.src_mac, self.dst_mac)
    }
}

#[test]
fn test_oop_heap_and_generational_safety() {
    let mut heap = SvClassHeap::new();
    assert_eq!(heap.active_count(), 0);

    // 1. Allocate objects
    let h1 = heap.allocate(UvmObject::new("obj1"));
    let h2 = heap.allocate(EthPacket::new("pkt2"));
    assert_eq!(heap.active_count(), 2);
    assert_eq!(heap.total_allocations(), 2);

    // 2. Access objects
    let obj1 = heap.get(h1).expect("h1 must exist");
    assert_eq!(obj1.class_type_info().name, "uvm_object");

    let pkt2 = heap.get(h2).expect("h2 must exist");
    assert_eq!(pkt2.class_type_info().name, "eth_packet");

    // 3. Clone object
    let _h3 = heap.clone_object(h2).expect("h2 clone must succeed");
    assert_eq!(heap.active_count(), 3);
    assert_eq!(heap.total_allocations(), 3);

    // 4. Free object and test generational protection
    assert!(heap.free(h1));
    assert_eq!(heap.active_count(), 2);

    // Accessing freed handle returns None (prevents use-after-free!)
    assert!(heap.get(h1).is_none(), "Stale handle access must return None");

    // Re-allocating produces a distinct handle with new generation
    let h4 = heap.allocate(UvmTransaction::new("trans4"));
    assert_ne!(h1, h4, "SlotMap ensures generational key distinction");
}

#[test]
fn test_oop_dynamic_cast_inheritance_lineage() {
    let eth_pkt = EthPacket::new("my_eth_pkt");
    let class_ref: &dyn SvClass = &eth_pkt;

    // Upcasting / downcasting across inheritance depths:
    // EthPacket -> UvmSequenceItem -> UvmTransaction -> UvmObject

    // 1. Cast to EthPacket (self)
    let as_eth = sv_cast::<EthPacket>(class_ref);
    assert!(as_eth.is_some(), "Cast to EthPacket must succeed");
    assert_eq!(as_eth.unwrap().src_mac, 0x00_11_22_33_44_55);

    // 2. Cast to UvmSequenceItem (direct parent)
    let as_seq_item = sv_cast::<UvmSequenceItem>(class_ref);
    assert!(as_seq_item.is_some(), "Cast to UvmSequenceItem must succeed");
    assert_eq!(as_seq_item.unwrap().sequence_id, 0);

    // 3. Cast to UvmTransaction (grandparent)
    let as_trans = sv_cast::<UvmTransaction>(class_ref);
    assert!(as_trans.is_some(), "Cast to UvmTransaction must succeed");
    assert_eq!(as_trans.unwrap().transaction_id, 1);

    // 4. Cast to UvmObject (great-grandparent)
    let as_obj = sv_cast::<UvmObject>(class_ref);
    assert!(as_obj.is_some(), "Cast to UvmObject must succeed");
    assert_eq!(as_obj.unwrap().name, "my_eth_pkt");

    // 5. Incompatible cast: trying to cast a pure UvmObject to EthPacket fails safely!
    let pure_obj = UvmObject::new("pure_obj");
    let pure_ref: &dyn SvClass = &pure_obj;
    let failed_cast = sv_cast::<EthPacket>(pure_ref);
    assert!(failed_cast.is_none(), "Incompatible cast must return None without panicking");
}

#[test]
fn test_oop_vtable_dynamic_dispatch() {
    let mut vtable = VTable::new("uvm_object");
    vtable.register_method("get_type_name", |_args| {
        b"uvm_object".to_vec()
    });

    let res = vtable.call("get_type_name", &[]).unwrap();
    assert_eq!(res, b"uvm_object");
    assert!(vtable.has_method("get_type_name"));
    assert!(!vtable.has_method("unknown_method"));
}

#[test]
fn test_oop_constrained_randomization_on_object() {
    let mut solver = CrvSolver::new(0x4242_4242);
    let mut obj = UvmObject::new("bus_transaction");

    // Add random variables to object
    obj.add_rand_var(RandomVar::new("burst_len", 1, 16));
    obj.add_rand_var(RandomVar::new("bus_width", 32, 64));

    // Add constraint: burst_len inside {[4:8]}
    obj.add_constraint(Constraint::Range {
        var_name: "burst_len".to_string(),
        intervals: vec![(4, 8)],
    });

    // 1. Regular randomize()
    let sol1 = obj.randomize(&mut solver).expect("Randomize should succeed");
    let b_len = sol1["burst_len"];
    assert!((4..=8).contains(&b_len), "burst_len {} out of bounds", b_len);

    // 2. Inline randomize() with { burst_len == 6; }
    let inline = [Constraint::Relational {
        left_var: "burst_len".to_string(),
        op: RelOp::Eq,
        right: ValueOrVar::Const(6),
    }];
    let sol2 = obj.randomize_with(&mut solver, &inline).expect("Inline randomize should succeed");
    assert_eq!(sol2["burst_len"], 6, "Inline constraint should force burst_len to 6");
}
