//! Adaptive PDES Concurrency Switch (Rayon Multi-Core Parallel Engine)
//!
//! Evaluates active gate/process density before dispatching to Rayon thread pools:
//! - For sparse delta cycles ($N_{\text{active}} < \text{threshold}$, default 512),
//!   executes sequentially on the master core to avoid thread synchronization overhead.
//! - For dense bursts ($N_{\text{active}} \ge \text{threshold}$), dispatches across
//!   Rayon work-stealing threads (`into_par_iter` / `par_chunks`).

use rayon::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// Runtime telemetry snapshot from the Adaptive PDES Concurrency Switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelDispatchStats {
    pub sequential_batches: u64,
    pub parallel_batches: u64,
    pub parallel_items_processed: u64,
    pub threshold: usize,
}

pub struct ParallelScheduler {
    pub threshold: usize,
    seq_batches: AtomicU64,
    par_batches: AtomicU64,
    par_items: AtomicU64,
}

impl Default for ParallelScheduler {
    fn default() -> Self {
        Self {
            threshold: Self::DEFAULT_THRESHOLD,
            seq_batches: AtomicU64::new(0),
            par_batches: AtomicU64::new(0),
            par_items: AtomicU64::new(0),
        }
    }
}

impl ParallelScheduler {
    pub const DEFAULT_THRESHOLD: usize = 512;

    pub fn new(threshold: usize) -> Self {
        Self {
            threshold: threshold.max(1),
            seq_batches: AtomicU64::new(0),
            par_batches: AtomicU64::new(0),
            par_items: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn should_parallelize(&self, active_event_count: usize) -> bool {
        active_event_count >= self.threshold
    }

    /// Snapshot cumulative sequential vs Rayon parallel PDES dispatch statistics.
    pub fn stats(&self) -> ParallelDispatchStats {
        ParallelDispatchStats {
            sequential_batches: self.seq_batches.load(Ordering::Relaxed),
            parallel_batches: self.par_batches.load(Ordering::Relaxed),
            parallel_items_processed: self.par_items.load(Ordering::Relaxed),
            threshold: self.threshold,
        }
    }

    /// Backwards-compatible thunk dispatch wrapper.
    pub fn dispatch<F>(&self, task_count: usize, mut sequential_fn: F)
    where
        F: FnMut(),
    {
        if !self.should_parallelize(task_count) {
            self.seq_batches.fetch_add(1, Ordering::Relaxed);
            sequential_fn();
        } else {
            self.par_batches.fetch_add(1, Ordering::Relaxed);
            self.par_items.fetch_add(task_count as u64, Ordering::Relaxed);
            sequential_fn();
        }
    }

    /// Execute an indexed workload either sequentially or in parallel via Rayon workers.
    pub fn execute_indexed<F>(&self, count: usize, op: F)
    where
        F: Fn(usize) + Sync + Send,
    {
        if count == 0 {
            return;
        }
        if !self.should_parallelize(count) {
            self.seq_batches.fetch_add(1, Ordering::Relaxed);
            for idx in 0..count {
                op(idx);
            }
        } else {
            self.par_batches.fetch_add(1, Ordering::Relaxed);
            self.par_items.fetch_add(count as u64, Ordering::Relaxed);
            (0..count).into_par_iter().for_each(op);
        }
    }

    /// Map `items` into results sequentially (sparse) or via Rayon parallel workers (dense).
    pub fn par_map<T, R, F>(&self, items: &[T], op: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T) -> R + Sync + Send,
    {
        if items.is_empty() {
            return Vec::new();
        }
        if !self.should_parallelize(items.len()) {
            self.seq_batches.fetch_add(1, Ordering::Relaxed);
            items.iter().map(op).collect()
        } else {
            self.par_batches.fetch_add(1, Ordering::Relaxed);
            self.par_items
                .fetch_add(items.len() as u64, Ordering::Relaxed);
            items.par_iter().map(op).collect()
        }
    }

    /// Mutably process `items` in cache-friendly chunks sequentially or across Rayon workers.
    pub fn par_for_each_mut<T, F>(&self, items: &mut [T], chunk_size: usize, op: F)
    where
        T: Send,
        F: Fn(&mut T) + Sync + Send,
    {
        if items.is_empty() {
            return;
        }
        if !self.should_parallelize(items.len()) {
            self.seq_batches.fetch_add(1, Ordering::Relaxed);
            for item in items.iter_mut() {
                op(item);
            }
        } else {
            self.par_batches.fetch_add(1, Ordering::Relaxed);
            self.par_items
                .fetch_add(items.len() as u64, Ordering::Relaxed);
            items
                .par_chunks_mut(chunk_size.max(32))
                .for_each(|chunk| {
                    for item in chunk.iter_mut() {
                        op(item);
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adaptive_pdes_sequential_vs_rayon_parallel() {
        let sched = ParallelScheduler::new(512);

        let small: Vec<u64> = (0..64).collect();
        let res_small = sched.par_map(&small, |x| x.wrapping_mul(3).wrapping_add(1));
        assert_eq!(res_small.len(), 64);

        let large: Vec<u64> = (0..4096).collect();
        let res_large = sched.par_map(&large, |x| x.wrapping_mul(3).wrapping_add(1));
        assert_eq!(res_large.len(), 4096);
        assert_eq!(res_large[4095], 4095 * 3 + 1);

        let stats = sched.stats();
        assert_eq!(stats.sequential_batches, 1);
        assert_eq!(stats.parallel_batches, 1);
        assert_eq!(stats.parallel_items_processed, 4096);
    }
}
