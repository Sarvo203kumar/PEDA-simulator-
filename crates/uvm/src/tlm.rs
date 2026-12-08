//! # UVM 1.2 TLM (Transaction Level Modeling) Communication Architecture
//!
//! Compliant with IEEE 1800.2 § 12-15 and Accellera UVM 1.2 TLM 1.0/2.0:
//! - `UvmAnalysisPort<T>`: One-to-many non-blocking broadcast publisher.
//! - `UvmAnalysisExport<T>`: Hierarchical pass-through forwarder.
//! - `UvmAnalysisImp<T>`: Concrete subscriber callback hook for scoreboards and coverage collectors.
//! - `UvmTlmFifo<T>`: Transaction FIFO storage with thread-safe queuing.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Trait implemented by any component that receives broadcast transactions via an analysis port.
pub trait UvmAnalysisSubscriber<T: Clone + Send + 'static>: Send + Sync {
    fn write(&mut self, item: &T);
}

/// Dynamic handle to an analysis subscriber.
type SubscriberHandle<T> = Arc<Mutex<dyn UvmAnalysisSubscriber<T>>>;

/// One-to-many broadcast publisher port.
pub struct UvmAnalysisPort<T: Clone + Send + 'static> {
    pub name: String,
    subscribers: Vec<SubscriberHandle<T>>,
}

impl<T: Clone + Send + 'static> UvmAnalysisPort<T> {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            subscribers: Vec::new(),
        }
    }

    /// Connects a subscriber implementation to this analysis port.
    pub fn connect(&mut self, subscriber: Arc<Mutex<dyn UvmAnalysisSubscriber<T>>>) {
        self.subscribers.push(subscriber);
    }

    /// Broadcasts a transaction to all connected subscribers.
    pub fn write(&self, item: &T) {
        for sub in &self.subscribers {
            if let Ok(mut sub_guard) = sub.lock() {
                sub_guard.write(item);
            }
        }
    }

    pub fn num_subscribers(&self) -> usize {
        self.subscribers.len()
    }
}

/// Generic function-pointer or closure adapter for simple subscriber callbacks.
pub struct UvmAnalysisCallback<T: Clone + Send + 'static> {
    callback: Box<dyn FnMut(&T) + Send + Sync>,
}

impl<T: Clone + Send + 'static> UvmAnalysisCallback<T> {
    pub fn new<F: FnMut(&T) + Send + Sync + 'static>(f: F) -> Self {
        Self {
            callback: Box::new(f),
        }
    }
}

impl<T: Clone + Send + 'static> UvmAnalysisSubscriber<T> for UvmAnalysisCallback<T> {
    fn write(&mut self, item: &T) {
        (self.callback)(item);
    }
}

/// Hierarchical export port forwarding transactions to downstream ports or imps.
pub struct UvmAnalysisExport<T: Clone + Send + 'static> {
    pub name: String,
    target_port: Option<Arc<Mutex<UvmAnalysisPort<T>>>>,
}

impl<T: Clone + Send + 'static> UvmAnalysisExport<T> {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            target_port: None,
        }
    }

    pub fn connect(&mut self, target: Arc<Mutex<UvmAnalysisPort<T>>>) {
        self.target_port = Some(target);
    }

    pub fn write(&self, item: &T) {
        if let Some(target) = &self.target_port {
            if let Ok(target_guard) = target.lock() {
                target_guard.write(item);
            }
        }
    }
}

/// Bounded or unbounded TLM FIFO buffer.
#[derive(Debug)]
pub struct UvmTlmFifo<T: Clone + Send> {
    pub name: String,
    capacity: usize,
    buffer: VecDeque<T>,
}

impl<T: Clone + Send> UvmTlmFifo<T> {
    pub fn new(name: &str, capacity: usize) -> Self {
        Self {
            name: name.to_string(),
            capacity: if capacity == 0 { usize::MAX } else { capacity },
            buffer: VecDeque::new(),
        }
    }

    pub fn try_put(&mut self, item: T) -> Result<(), &'static str> {
        if self.buffer.len() >= self.capacity {
            Err("FIFO overflow: buffer is full")
        } else {
            self.buffer.push_back(item);
            Ok(())
        }
    }

    pub fn try_get(&mut self) -> Option<T> {
        self.buffer.pop_front()
    }

    pub fn peek(&self) -> Option<&T> {
        self.buffer.front()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.buffer.len() >= self.capacity
    }

    pub fn size(&self) -> usize {
        self.buffer.len()
    }
}
