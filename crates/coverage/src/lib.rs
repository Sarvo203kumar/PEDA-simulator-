//! # coverage: Accellera UCIS Coverage Database & Waveform Streaming
//!
//! Layer 6 of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! Implements Accellera Unified Coverage Interoperability Standard (UCIS) metrics
//! (line, branch, toggle, and MCDC coverage models), functional coverage (`covergroup`, `coverpoint`, `cross`),
//! binary `.ucdb` persistence and parallel regression merging (`vcover merge`),
//! automated 8-gate pre-silicon signoff verification, and high-speed asynchronous
//! VCD/FST waveform generation in the Postponed simulation region.

pub mod line_coverage;
pub mod branch_coverage;
pub mod toggle_coverage;
pub mod fsm_coverage;
pub mod functional;
pub mod ucis;
pub mod signoff;

pub use line_coverage::*;
pub use branch_coverage::*;
pub use toggle_coverage::*;
pub use fsm_coverage::*;
pub use functional::*;
pub use ucis::*;
pub use signoff::*;

use std::collections::HashMap;
use std::io::{self, Write};
use sim_core::logic4::Logic4Val;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverageKind {
    Line,
    Branch,
    Toggle,
    Mcdc,
}

#[derive(Debug, Clone)]
pub struct CoveragePoint {
    pub id: u32,
    pub kind: CoverageKind,
    pub description: String,
    pub hit_count: u64,
}

pub struct UcisCoverageDatabase {
    points: HashMap<u32, CoveragePoint>,
}

impl Default for UcisCoverageDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl UcisCoverageDatabase {
    pub fn new() -> Self {
        Self {
            points: HashMap::new(),
        }
    }

    pub fn register_point(&mut self, id: u32, kind: CoverageKind, desc: &str) {
        self.points.insert(
            id,
            CoveragePoint {
                id,
                kind,
                description: desc.to_string(),
                hit_count: 0,
            },
        );
    }

    pub fn record_hit(&mut self, id: u32) {
        if let Some(point) = self.points.get_mut(&id) {
            point.hit_count += 1;
        }
    }

    pub fn calculate_summary(&self) -> (usize, usize, f64) {
        let total = self.points.len();
        if total == 0 {
            return (0, 0, 100.0);
        }
        let covered = self.points.values().filter(|p| p.hit_count > 0).count();
        let percentage = (covered as f64 / total as f64) * 100.0;
        (total, covered, percentage)
    }
}

/// Asynchronous VCD Waveform Dumper
pub struct VcdWaveformDumper<W: Write> {
    writer: W,
    current_time: u64,
}

impl<W: Write> VcdWaveformDumper<W> {
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            current_time: 0,
        }
    }

    pub fn write_header(&mut self, timescale: &str) -> io::Result<()> {
        writeln!(self.writer, "$date\n   November 12, 2026\n$end")?;
        writeln!(self.writer, "$version\n   IEEE 1800 Native Rust Simulator\n$end")?;
        writeln!(self.writer, "$timescale\n   {}\n$end", timescale)?;
        writeln!(self.writer, "$scope module top $end")?;
        writeln!(self.writer, "$var wire 1 ! clk $end")?;
        writeln!(self.writer, "$var wire 1 \" rst_n $end")?;
        writeln!(self.writer, "$upscope $end")?;
        writeln!(self.writer, "$enddefinitions $end")?;
        writeln!(self.writer, "#0\n$dumpvars\n0!\n0\"\n$end")?;
        Ok(())
    }

    pub fn dump_value_change(&mut self, time: u64, symbol: char, val: Logic4Val) -> io::Result<()> {
        if time != self.current_time {
            writeln!(self.writer, "#{}", time)?;
            self.current_time = time;
        }
        let char_val = if val == Logic4Val::SCALAR_1 {
            '1'
        } else if val == Logic4Val::SCALAR_0 {
            '0'
        } else if val == Logic4Val::SCALAR_Z {
            'z'
        } else {
            'x'
        };
        writeln!(self.writer, "{}{}", char_val, symbol)?;
        Ok(())
    }
}
