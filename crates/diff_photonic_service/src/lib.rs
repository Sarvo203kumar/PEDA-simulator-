//! # diff_photonic_service
//!
//! Photonic Simulation REST API Service Daemon:
//! - REST API for netlist compilation, wavelength sweeps, Monte Carlo yield, 2D mode solving, and quantum HOM interference.
//! - Pure-Rust HTTP/1.1 protocol engine and JSON serialization.
//! - Multi-threaded TCP listener daemon with graceful shutdown.

pub mod handlers;
pub mod http;
pub mod schemas;
pub mod server;

pub use handlers::*;
pub use http::{HttpMethod, HttpRequest, HttpResponse};
pub use schemas::*;
pub use server::PhotonicServiceServer;
