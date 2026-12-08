//! Benchmark: 4-State Logic (`Logic4Val` Scalar vs `Logic4Batch` SoA/Rayon) & PDES Dispatch
//!
//! Measures vector throughput of IEEE 1800 4-state operations:
//! - Scalar `Logic4Val` vs Unrolled 512-bit + Rayon Multi-Core `Logic4Batch`
//! - Adaptive PDES sequential vs Rayon parallel fanout (`ParallelScheduler`)
//! - 1024-Slot O(1) Calendar Wheel (`SlottedTimingWheel`)

use scheduler::{ParallelScheduler, SlottedTimingWheel};
use sim_core::logic4::Logic4Val;
use sim_core::reductions::{reduction_and, reduction_or, reduction_xor};
use sim_core::vector_batch::Logic4Batch;
use std::time::Instant;

fn main() {
    println!("=== 4-State SIMD/SoA & Rayon PDES Simulator Benchmark ===");
    let vector_size = 1_000_000;
    let iterations = 20;

    println!(
        "Allocating {} vectors ({:.1} M words)...",
        vector_size,
        vector_size as f64 / 1e6
    );
    let a_vec: Vec<Logic4Val> = (0..vector_size)
        .map(|i| Logic4Val::new(i as u64, (i % 3) as u64))
        .collect();
    let b_vec: Vec<Logic4Val> = (0..vector_size)
        .map(|i| Logic4Val::new((i * 7) as u64, (i % 2) as u64))
        .collect();
    let mut out_vec = vec![Logic4Val::ZERO; vector_size];

    let start = Instant::now();
    for _ in 0..iterations {
        for i in 0..vector_size {
            out_vec[i] = a_vec[i].bit_and(&b_vec[i]);
        }
    }
    let scalar_and_elapsed = start.elapsed();
    let total_ops = (vector_size * iterations) as f64;
    let scalar_and_mops = (total_ops / scalar_and_elapsed.as_secs_f64()) / 1e6;
    println!("[+] Scalar Bitwise AND     : {:>8.2} M ops/sec ({:?})", scalar_and_mops, scalar_and_elapsed);

    let a_soa = Logic4Batch::from_logic4_slice(&a_vec);
    let b_soa = Logic4Batch::from_logic4_slice(&b_vec);
    let mut out_soa = Logic4Batch::zeros(vector_size);

    let start = Instant::now();
    for _ in 0..iterations {
        a_soa.batch_and_into(&b_soa, &mut out_soa);
    }
    let soa_and_elapsed = start.elapsed();
    let soa_and_mops = (total_ops / soa_and_elapsed.as_secs_f64()) / 1e6;
    println!(
        "[+] SoA+Rayon Bitwise AND  : {:>8.2} M ops/sec ({:?}, {:.2}x vs scalar)",
        soa_and_mops,
        soa_and_elapsed,
        soa_and_mops / scalar_and_mops.max(1e-6)
    );

    let start = Instant::now();
    for _ in 0..iterations {
        a_soa.batch_xor_into(&b_soa, &mut out_soa);
    }
    let soa_xor_elapsed = start.elapsed();
    let soa_xor_mops = (total_ops / soa_xor_elapsed.as_secs_f64()) / 1e6;
    println!("[+] SoA+Rayon Bitwise XOR  : {:>8.2} M ops/sec ({:?})", soa_xor_mops, soa_xor_elapsed);

    let start = Instant::now();
    let mut red_accum = Logic4Val::ZERO;
    for _ in 0..iterations {
        for i in 0..vector_size {
            let r1 = reduction_or(&a_vec[i], !0);
            let r2 = reduction_and(&b_vec[i], !0);
            let r3 = reduction_xor(&out_vec[i], !0);
            red_accum = red_accum.bit_or(&r1).bit_or(&r2).bit_or(&r3);
        }
    }
    let red_elapsed = start.elapsed();
    let red_mops = ((total_ops * 3.0) / red_elapsed.as_secs_f64()) / 1e6;
    println!("[+] Reductions (OR/AND/XOR): {:>8.2} M ops/sec ({:?})", red_mops, red_elapsed);

    let pdes = ParallelScheduler::new(512);
    let par_res = pdes.par_map(&a_vec[..16_384], |v| v.bit_xor(&Logic4Val::ONE));
    let mut wheel = SlottedTimingWheel::new(1);
    for idx in 0..50_000usize {
        wheel.schedule_event((idx % 512) as u64 + 1, idx);
    }
    let tw_start = Instant::now();
    let mut drained = 0usize;
    while let Some((_, evs)) = wheel.advance_to_next_time() {
        drained += evs.len();
    }
    let tw_sec = tw_start.elapsed().as_secs_f64().max(1e-9);
    println!(
        "[+] Slotted Wheel 50k ev   : {:>8.2} M events/sec (PDES batches par={}, par_res[0]={:?})",
        (drained as f64 / tw_sec) / 1e6,
        pdes.stats().parallel_batches,
        par_res[0]
    );
    println!("Benchmark completed successfully. Anti-DCE: {:?} | SoA[0]: {:?}", red_accum, out_soa.get(0));
}
