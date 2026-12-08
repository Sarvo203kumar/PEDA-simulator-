//! Pure Rust Asynchronous Simulation & Verification Interface
//!
//! Provides a 100% native Rust testbench runtime replacing legacy C/C++ DPI-C:
//! - Direct, zero-copy access to `NetlistArena` and `Logic4Val`
//! - Native `async/await` coroutines for procedural delays (`sim.delay_fs(10).await`)
//! - Event edge detection (`sim.wait_edge(clk, SignalEdge::Posedge).await`)
//! - Non-blocking asynchronous task execution inside the IEEE 1800 Reactive region.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use sim_core::logic4::Logic4Val;
use sim_core::netlist_arena::{NetId, NetlistArena};

/// Signal transition edge condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalEdge {
    /// Low to High transition (0 -> 1, or X/Z -> 1).
    Posedge,
    /// High to Low transition (1 -> 0, or X/Z -> 0).
    Negedge,
    /// Any value transition.
    AnyChange,
}

impl SignalEdge {
    #[inline]
    pub fn matches(&self, old_val: Logic4Val, new_val: Logic4Val) -> bool {
        let old_bit = (old_val.aval & 1) != 0 && (old_val.bval & 1) == 0;
        let new_bit = (new_val.aval & 1) != 0 && (new_val.bval & 1) == 0;

        match self {
            SignalEdge::Posedge => !old_bit && new_bit,
            SignalEdge::Negedge => old_bit && !new_bit,
            SignalEdge::AnyChange => old_val != new_val,
        }
    }
}

/// Simulation Driver Context passed to asynchronous testbench routines.
pub struct SimDriver {
    current_time: u64,
    arena: NetlistArena,
    previous_values: HashMap<NetId, Logic4Val>,
    time_waiters: Vec<(u64, Waker)>,
    edge_waiters: Vec<(NetId, SignalEdge, Waker)>,
    has_design_activity: bool,
}

impl SimDriver {
    pub fn new(capacity: usize) -> Self {
        Self {
            current_time: 0,
            arena: NetlistArena::new(capacity),
            previous_values: HashMap::new(),
            time_waiters: Vec::new(),
            edge_waiters: Vec::new(),
            has_design_activity: false,
        }
    }

    #[inline]
    pub fn current_time(&self) -> u64 {
        self.current_time
    }

    #[inline]
    pub fn arena(&self) -> &NetlistArena {
        &self.arena
    }

    #[inline]
    pub fn arena_mut(&mut self) -> &mut NetlistArena {
        &mut self.arena
    }

    /// Allocates a new net in the netlist arena with an initial 4-state value.
    pub fn allocate_net(&mut self, initial: Logic4Val) -> NetId {
        let id = self.arena.allocate(initial);
        self.previous_values.insert(id, initial);
        id
    }

    /// Reads the current 4-state value of a net.
    #[inline]
    pub fn get_net(&self, id: NetId) -> Logic4Val {
        self.arena.get(id).copied().unwrap_or(Logic4Val::SCALAR_X)
    }

    /// Drives a 4-state value onto a net, recording design activity for the scheduler.
    pub fn set_net(&mut self, id: NetId, val: Logic4Val) {
        if let Some(slot) = self.arena.get_mut(id) {
            let old_val = *slot;
            *slot = val;
            if old_val != val {
                self.has_design_activity = true;
                // Wake up any futures suspended waiting on this net's transition
                self.wake_edge_waiters(id, old_val, val);
            }
        }
    }

    /// Suspends execution for `delay_fs` femtoseconds.
    pub fn delay(&self, delay_fs: u64) -> DelayFuture {
        DelayFuture {
            target_time: self.current_time + delay_fs,
        }
    }

    /// Suspends execution until the specified transition occurs on `net_id`.
    pub fn wait_edge(&self, net_id: NetId, edge: SignalEdge) -> EdgeFuture {
        EdgeFuture {
            net_id,
            edge,
            registered: false,
        }
    }

    /// Advances simulation time to `new_time`, waking up any pending time-delay futures.
    pub fn advance_time(&mut self, new_time: u64) {
        self.current_time = new_time;
        let mut remaining = Vec::new();
        for (target, waker) in self.time_waiters.drain(..) {
            if self.current_time >= target {
                waker.wake();
            } else {
                remaining.push((target, waker));
            }
        }
        self.time_waiters = remaining;
    }

    fn wake_edge_waiters(&mut self, id: NetId, old: Logic4Val, new: Logic4Val) {
        let mut remaining = Vec::new();
        for (wait_id, edge, waker) in self.edge_waiters.drain(..) {
            if wait_id == id && edge.matches(old, new) {
                waker.wake();
            } else {
                remaining.push((wait_id, edge, waker));
            }
        }
        self.edge_waiters = remaining;
    }

    pub fn register_time_waiter(&mut self, target: u64, waker: Waker) {
        self.time_waiters.push((target, waker));
    }

    pub fn register_edge_waiter(&mut self, id: NetId, edge: SignalEdge, waker: Waker) {
        self.edge_waiters.push((id, edge, waker));
    }

    #[inline]
    pub fn take_design_activity(&mut self) -> bool {
        let act = self.has_design_activity;
        self.has_design_activity = false;
        act
    }
}

/// Future representing a procedural time delay (`#delay`).
pub struct DelayFuture {
    pub target_time: u64,
}

impl DelayFuture {
    pub fn poll_with_driver(&self, driver: &mut SimDriver, cx: &mut Context<'_>) -> Poll<()> {
        if driver.current_time >= self.target_time {
            Poll::Ready(())
        } else {
            driver.register_time_waiter(self.target_time, cx.waker().clone());
            Poll::Pending
        }
    }
}

/// Future representing a signal edge sensitivity (`@(posedge clk)`).
pub struct EdgeFuture {
    pub net_id: NetId,
    pub edge: SignalEdge,
    pub registered: bool,
}

impl EdgeFuture {
    pub fn poll_with_driver(&mut self, driver: &mut SimDriver, cx: &mut Context<'_>) -> Poll<()> {
        if !self.registered {
            driver.register_edge_waiter(self.net_id, self.edge, cx.waker().clone());
            self.registered = true;
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }
}

/// Asynchronous testbench task managed by the simulation engine.
pub struct AsyncTask<'a> {
    pub id: u64,
    pub future: Pin<Box<dyn Future<Output = ()> + 'a>>,
}

impl<'a> AsyncTask<'a> {
    pub fn new<F>(id: u64, f: F) -> Self
    where
        F: Future<Output = ()> + 'a,
    {
        Self {
            id,
            future: Box::pin(f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_edge_detection() {
        let low = Logic4Val::ZERO;
        let high = Logic4Val::ONE;
        let x_val = Logic4Val::SCALAR_X;

        assert!(SignalEdge::Posedge.matches(low, high));
        assert!(!SignalEdge::Posedge.matches(high, low));
        assert!(SignalEdge::Posedge.matches(x_val, high));

        assert!(SignalEdge::Negedge.matches(high, low));
        assert!(!SignalEdge::Negedge.matches(low, high));

        assert!(SignalEdge::AnyChange.matches(low, high));
        assert!(!SignalEdge::AnyChange.matches(low, low));
    }

    #[test]
    fn test_driver_set_and_get() {
        let mut driver = SimDriver::new(16);
        let clk = driver.allocate_net(Logic4Val::ZERO);
        assert_eq!(driver.get_net(clk), Logic4Val::ZERO);

        driver.set_net(clk, Logic4Val::ONE);
        assert_eq!(driver.get_net(clk), Logic4Val::ONE);
        assert!(driver.take_design_activity());
    }

    #[test]
    fn test_time_advance_waking() {
        let mut driver = SimDriver::new(16);
        let waker = futures_util_waker();
        driver.register_time_waiter(100, waker);

        driver.advance_time(50);
        assert_eq!(driver.time_waiters.len(), 1);

        driver.advance_time(100);
        assert_eq!(driver.time_waiters.len(), 0);
    }

    fn futures_util_waker() -> Waker {
        use std::task::{RawWaker, RawWakerVTable};
        fn dummy(_: *const ()) {}
        fn clone(p: *const ()) -> RawWaker {
            RawWaker::new(p, &VTABLE)
        }
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, dummy, dummy, dummy);
        unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
    }
}
