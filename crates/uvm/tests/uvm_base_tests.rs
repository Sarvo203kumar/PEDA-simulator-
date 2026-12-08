//! # UVM 1.2 Base Architecture Unit Tests
//!
//! Validates:
//! - Reporting server with verbosity filtering and max quit count.
//! - TLM 1.0/2.0 analysis broadcast ports and TLM FIFO queues.
//! - Factory pattern with type overrides and instance overrides.
//! - Phasing state machine and objection life-cycle.

use std::any::Any;
use std::sync::{Arc, Mutex};
use uvm::component::{UvmComponent, UvmComponentTrait, UvmObjection};
use uvm::factory::UvmFactory;
use uvm::phase_context::TransactionalPhaseContext;
use uvm::phase_runner::{UvmPhaseId, UvmPhaseRunner};
use uvm::tlm::{UvmAnalysisCallback, UvmAnalysisPort, UvmTlmFifo};
use uvm::uvm_report::{UvmReportServer, UvmSeverity, UvmVerbosity};

#[test]
fn test_uvm_report_server_verbosity_and_quit_count() {
    let mut server = UvmReportServer::new();
    server.set_verbosity_level(UvmVerbosity::Medium);
    server.set_max_quit_count(2);

    // Info at Medium -> logged
    let res1 = server.report(UvmSeverity::Info, "DRV", "Starting test", UvmVerbosity::Medium, "test.sv", 10, 0, "top");
    assert!(res1.is_ok());
    assert!(!res1.unwrap().is_empty());

    // Info at High -> filtered out (empty string)
    let res2 = server.report(UvmSeverity::Info, "DRV", "Debug packet trace", UvmVerbosity::High, "test.sv", 12, 0, "top");
    assert!(res2.is_ok());
    assert!(res2.unwrap().is_empty());

    // Warning
    let res3 = server.report(UvmSeverity::Warning, "MON", "CRC mismatch soft", UvmVerbosity::None, "test.sv", 20, 100, "top");
    assert!(res3.is_ok());

    // Error 1 -> below max quit count (2)
    let res4 = server.report(UvmSeverity::Error, "SCBD", "Data mismatch 1", UvmVerbosity::None, "test.sv", 30, 200, "top");
    assert!(res4.is_ok());

    // Error 2 -> reaches max quit count 2 -> must return Err
    let res5 = server.report(UvmSeverity::Error, "SCBD", "Data mismatch 2", UvmVerbosity::None, "test.sv", 35, 250, "top");
    assert!(res5.is_err());
    assert!(res5.unwrap_err().contains("max quit count"));

    assert_eq!(server.get_severity_count(UvmSeverity::Info), 1);
    assert_eq!(server.get_severity_count(UvmSeverity::Warning), 1);
    assert_eq!(server.get_severity_count(UvmSeverity::Error), 2);
    assert!(server.has_errors_or_fatal());

    let summary = server.summarize();
    assert!(summary.contains("UVM Report Summary"));
    assert!(summary.contains("UVM_ERROR"));
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestPacket {
    pub addr: u32,
    pub data: u32,
}

#[test]
fn test_uvm_tlm_analysis_ports_and_fifo() {
    let mut port: UvmAnalysisPort<TestPacket> = UvmAnalysisPort::new("analysis_port");

    let received_1 = Arc::new(Mutex::new(Vec::new()));
    let rec_clone_1 = Arc::clone(&received_1);
    let sub1 = Arc::new(Mutex::new(UvmAnalysisCallback::new(move |pkt: &TestPacket| {
        rec_clone_1.lock().unwrap().push(pkt.clone());
    })));

    let received_2 = Arc::new(Mutex::new(Vec::new()));
    let rec_clone_2 = Arc::clone(&received_2);
    let sub2 = Arc::new(Mutex::new(UvmAnalysisCallback::new(move |pkt: &TestPacket| {
        rec_clone_2.lock().unwrap().push(pkt.clone());
    })));

    port.connect(sub1);
    port.connect(sub2);
    assert_eq!(port.num_subscribers(), 2);

    let pkt = TestPacket { addr: 0x1000, data: 0xDEADBEEF };
    port.write(&pkt);

    assert_eq!(received_1.lock().unwrap().len(), 1);
    assert_eq!(received_1.lock().unwrap()[0], pkt);
    assert_eq!(received_2.lock().unwrap().len(), 1);
    assert_eq!(received_2.lock().unwrap()[0], pkt);

    // TLM FIFO test
    let mut fifo: UvmTlmFifo<TestPacket> = UvmTlmFifo::new("tlm_fifo", 2);
    assert!(fifo.is_empty());
    assert!(fifo.try_put(pkt.clone()).is_ok());
    assert!(fifo.try_put(TestPacket { addr: 0x2000, data: 0xCAFEBABE }).is_ok());
    assert!(fifo.is_full());
    assert!(fifo.try_put(TestPacket { addr: 0x3000, data: 0 }).is_err()); // Overflow error

    let popped = fifo.try_get().unwrap();
    assert_eq!(popped.addr, 0x1000);
    assert_eq!(fifo.size(), 1);
}

#[test]
fn test_uvm_factory_type_and_inst_overrides() {
    let mut factory = UvmFactory::new();

    // Register Base Driver and Specialized Driver
    factory.register("base_driver", |_name| Box::new("base_driver_instance".to_string()));
    factory.register("enhanced_driver", |_name| Box::new("enhanced_driver_instance".to_string()));
    factory.register("mock_driver", |_name| Box::new("mock_driver_instance".to_string()));

    // 1. Without override
    let obj1 = factory.create_object("base_driver", "uvm_test_top.env", "drv").unwrap();
    assert_eq!(*obj1.downcast_ref::<String>().unwrap(), "base_driver_instance");

    // 2. Global Type Override: base_driver -> enhanced_driver
    factory.set_type_override("base_driver", "enhanced_driver");
    let obj2 = factory.create_object("base_driver", "uvm_test_top.env", "drv").unwrap();
    assert_eq!(*obj2.downcast_ref::<String>().unwrap(), "enhanced_driver_instance");

    // 3. Instance Override for specific hierarchical path
    factory.set_inst_override("base_driver", "mock_driver", "uvm_test_top.env.agent_b.drv");
    let obj3 = factory.create_object("base_driver", "uvm_test_top.env.agent_b.drv", "drv").unwrap();
    assert_eq!(*obj3.downcast_ref::<String>().unwrap(), "mock_driver_instance");

    // Other paths still get enhanced_driver
    let obj4 = factory.create_object("base_driver", "uvm_test_top.env.agent_a.drv", "drv").unwrap();
    assert_eq!(*obj4.downcast_ref::<String>().unwrap(), "enhanced_driver_instance");

    let printout = factory.print_overrides();
    assert!(printout.contains("Factory Configuration"));
    assert!(printout.contains("Type Overrides"));
    assert!(printout.contains("Instance Overrides"));
}

struct DummyUvmTest {
    base: UvmComponent,
    built: bool,
    connected: bool,
    run_executed: bool,
    checked: bool,
}

impl DummyUvmTest {
    pub fn new(name: &str) -> Self {
        Self {
            base: UvmComponent::new(name, ""),
            built: false,
            connected: false,
            run_executed: false,
            checked: false,
        }
    }
}

impl UvmComponentTrait for DummyUvmTest {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn build_phase(&mut self, _phase: &mut TransactionalPhaseContext) {
        self.built = true;
    }

    fn connect_phase(&mut self) {
        self.connected = true;
    }

    fn run_phase(&mut self, objection: &Arc<Mutex<UvmObjection>>) {
        if let Ok(mut obj) = objection.lock() {
            obj.raise_objection("dummy_test", 1, "Executing stimulus");
        }
        self.run_executed = true;
        if let Ok(mut obj) = objection.lock() {
            obj.drop_objection("dummy_test", 1, "Stimulus complete");
        }
    }

    fn check_phase(&mut self) {
        self.checked = true;
    }
}

#[test]
fn test_uvm_phase_runner_lifecycle() {
    let test_node = Arc::new(Mutex::new(DummyUvmTest::new("my_test")));
    let mut runner = UvmPhaseRunner::new();

    let res = runner.run_test_phases(Arc::clone(&test_node) as Arc<Mutex<dyn UvmComponentTrait>>);
    assert!(res.is_ok());

    let executed = runner.executed_phases();
    assert_eq!(executed.len(), 9);
    assert_eq!(executed[0], UvmPhaseId::Build);
    assert_eq!(executed[1], UvmPhaseId::Connect);
    assert_eq!(executed[4], UvmPhaseId::Run);
    assert_eq!(executed[8], UvmPhaseId::Final);

    let test_guard = test_node.lock().unwrap();
    assert!(test_guard.built);
    assert!(test_guard.connected);
    assert!(test_guard.run_executed);
    assert!(test_guard.checked);
}
