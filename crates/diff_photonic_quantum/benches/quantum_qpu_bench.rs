//! Criterion Benchmarks for Quantum Photonic QPU Compilation & Ryser Permanents.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_quantum::boson_sampling::{compute_permanent, BosonSampler};
use diff_photonic_quantum::clements::ClementsMesh;

fn build_qft(n: usize) -> MatrixC64 {
    let mut mat = MatrixC64::zeros(n, n);
    let inv_sqrt_n = 1.0 / (n as f64).sqrt();
    for j in 0..n {
        for k in 0..n {
            let angle = 2.0 * std::f64::consts::PI * (j * k) as f64 / n as f64;
            mat.set(j, k, Complex::new(angle.cos() * inv_sqrt_n, angle.sin() * inv_sqrt_n));
        }
    }
    mat
}

fn bench_clements_decomposition(c: &mut Criterion) {
    let f4 = build_qft(4);
    let f8 = build_qft(8);

    c.bench_function("clements_decompose_4x4_qft", |b| {
        b.iter(|| {
            let mesh = ClementsMesh::decompose(black_box(&f4)).unwrap();
            black_box(mesh);
        });
    });

    c.bench_function("clements_decompose_8x8_qft", |b| {
        b.iter(|| {
            let mesh = ClementsMesh::decompose(black_box(&f8)).unwrap();
            black_box(mesh);
        });
    });
}

fn bench_ryser_matrix_permanent(c: &mut Criterion) {
    let f4 = build_qft(4);

    c.bench_function("ryser_permanent_4x4", |b| {
        b.iter(|| {
            let perm = compute_permanent(black_box(&f4));
            black_box(perm);
        });
    });

    let sampler = BosonSampler::new(4);
    let in_fock = [1, 1, 0, 0];
    let out_fock = [2, 0, 0, 0];

    c.bench_function("boson_sampling_transition_prob", |b| {
        b.iter(|| {
            let p = sampler
                .transition_probability(black_box(&f4), black_box(&in_fock), black_box(&out_fock))
                .unwrap();
            black_box(p);
        });
    });
}

criterion_group!(benches, bench_clements_decomposition, bench_ryser_matrix_permanent);
criterion_main!(benches);
