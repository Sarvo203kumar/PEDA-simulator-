//! High-Efficiency Simulator Performance Benchmark Suite
//!
//! Empirically measures live runtime throughput across four simulator subsystems:
//! 1. `Logic4Val` Scalar AoS vs `Logic4Batch` Unrolled 512-bit + Rayon SoA Kernel
//! 2. `ParallelScheduler` PDES Sequential vs Rayon Multi-Core Fanout
//! 3. `SlottedTimingWheel` O(1) Calendar Wheel Schedule & Drain Throughput
//! 4. `UltraSimEngine` Compiled Procedural Execution + VCD/SAIF/UCDB Recording

use crate::executor::UltraSimEngine;
use scheduler::{ParallelScheduler, SlottedTimingWheel};
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use sim_core::vector_batch::Logic4Batch;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UltraBenchmarkReport {
    pub vector_words: usize,
    pub vector_iterations: usize,
    pub scalar_and_mops: f64,
    pub soa_parallel_and_mops: f64,
    pub soa_speedup_x: f64,
    pub pdes_fanout_gates: usize,
    pub pdes_seq_us: f64,
    pub pdes_rayon_us: f64,
    pub pdes_speedup_x: f64,
    pub slotted_wheel_events: usize,
    pub slotted_wheel_mevents_per_sec: f64,
    pub procedural_sim_time_ps: u64,
    pub procedural_events_executed: u64,
    pub procedural_elapsed_ms: f64,
    pub procedural_events_per_sec: f64,
}

pub struct UltraBenchmarkSuite;

impl UltraBenchmarkSuite {
    /// Execute the live performance benchmark suite (`quick = true` for fast CI/unit runs).
    pub fn run(quick: bool) -> UltraBenchmarkReport {
        let vector_words = if quick { 32_768 } else { 262_144 };
        let vector_iters = if quick { 8 } else { 24 };

        // 1. Scalar Logic4Val vs SoA Unrolled + Rayon Logic4Batch
        let a_vec: Vec<Logic4Val> = (0..vector_words)
            .map(|i| Logic4Val::new((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15), (i % 7 == 0) as u64))
            .collect();
        let b_vec: Vec<Logic4Val> = (0..vector_words)
            .map(|i| Logic4Val::new((i as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9), (i % 11 == 0) as u64))
            .collect();
        let mut out_scalar = vec![Logic4Val::ZERO; vector_words];

        let t0 = Instant::now();
        for _ in 0..vector_iters {
            for i in 0..vector_words {
                out_scalar[i] = a_vec[i].bit_and(&b_vec[i]);
            }
        }
        let scalar_sec = t0.elapsed().as_secs_f64().max(1e-9);
        std::hint::black_box(&out_scalar);

        let a_soa = Logic4Batch::from_logic4_slice(&a_vec);
        let b_soa = Logic4Batch::from_logic4_slice(&b_vec);
        let mut out_soa = Logic4Batch::zeros(vector_words);

        let t1 = Instant::now();
        for _ in 0..vector_iters {
            a_soa.batch_and_into(&b_soa, &mut out_soa);
        }
        let soa_sec = t1.elapsed().as_secs_f64().max(1e-9);
        std::hint::black_box(&out_soa);

        let total_ops = (vector_words * vector_iters) as f64;
        let scalar_and_mops = (total_ops / scalar_sec) / 1e6;
        let soa_parallel_and_mops = (total_ops / soa_sec) / 1e6;
        let soa_speedup_x = soa_parallel_and_mops / scalar_and_mops.max(1e-6);

        // 2. PDES Sequential vs Rayon Parallel Gate Evaluation (realistic multi-gate combinational cones)
        let fanout_gates = if quick { 4096 } else { 16384 };
        let gate_work_iters = if quick { 256 } else { 512 };
        let inputs: Vec<Logic4Val> = (0..fanout_gates)
            .map(|i| Logic4Val::new(i as u64 ^ 0x5555_AAAA, (i % 5 == 0) as u64))
            .collect();

        let eval_cone = |v: &Logic4Val| -> Logic4Val {
            let mut acc = *v;
            for step in 0..gate_work_iters {
                let mix = Logic4Val::from_u64((step as u64).wrapping_mul(0x517cc1b7));
                acc = acc.bit_xor(&mix).bit_and(&acc.bit_or(&Logic4Val::ONE));
            }
            acc
        };

        let ts0 = Instant::now();
        let seq_res: Vec<Logic4Val> = inputs.iter().map(eval_cone).collect();
        let pdes_seq_us = ts0.elapsed().as_secs_f64() * 1e6;
        std::hint::black_box(&seq_res);

        let sched = ParallelScheduler::new(512);
        let tp0 = Instant::now();
        let par_res = sched.par_map(&inputs, eval_cone);
        let pdes_rayon_us = tp0.elapsed().as_secs_f64() * 1e6;
        std::hint::black_box(&par_res);
        let pdes_speedup_x = pdes_seq_us / pdes_rayon_us.max(1e-3);

        // 3. O(1) Slotted Timing Wheel schedule + dispatch throughput
        let wheel_events = if quick { 20_000 } else { 100_000 };
        let tw0 = Instant::now();
        let mut wheel = SlottedTimingWheel::new(1);
        for i in 0..wheel_events {
            let delay = (i % 512) as u64 + 1;
            wheel.schedule_event(delay, i as u32);
        }
        let mut drained = 0usize;
        while let Some((_, batch)) = wheel.advance_to_next_time() {
            drained += batch.len();
        }
        let wheel_sec = tw0.elapsed().as_secs_f64().max(1e-9);
        let slotted_wheel_mevents_per_sec = (drained as f64 / wheel_sec) / 1e6;

        // 4. Compiled Procedural HDL Execution Benchmark (pre-compiled, timed execution over batch runs)
        let dut_sv = include_str!("../../../fifo_controller.sv");
        let tb_sv = include_str!("../../../tb_fifo_controller.sv");
        let runs = if quick { 16 } else { 32 };
        let mut last_summary = None;
        let mut total_exec_ops = 0u64;
        let mut total_exec_sec = 0.0f64;
        for _ in 0..runs {
            let mut eng = UltraSimEngine::from_sources(
                &[("fifo_controller.sv", dut_sv), ("tb_fifo_controller.sv", tb_sv)],
                &[],
                None,
            )
            .expect("compile procedural benchmark");
            let t_run = Instant::now();
            let s = eng.run_until(2_000_000).expect("run procedural benchmark");
            total_exec_sec += t_run.elapsed().as_secs_f64();
            total_exec_ops += s.events_executed + s.delta_cycles + s.active_evaluations;
            last_summary = Some(s);
        }
        let summary = last_summary.unwrap();
        let proc_sec = total_exec_sec.max(1e-9);
        let _ = &par_res;

        UltraBenchmarkReport {
            vector_words,
            vector_iterations: vector_iters,
            scalar_and_mops,
            soa_parallel_and_mops,
            soa_speedup_x,
            pdes_fanout_gates: fanout_gates,
            pdes_seq_us,
            pdes_rayon_us,
            pdes_speedup_x,
            slotted_wheel_events: drained,
            slotted_wheel_mevents_per_sec,
            procedural_sim_time_ps: summary.sim_time_ps,
            procedural_events_executed: total_exec_ops,
            procedural_elapsed_ms: (proc_sec * 1000.0) / runs as f64,
            procedural_events_per_sec: total_exec_ops as f64 / proc_sec,
        }
    }
}
