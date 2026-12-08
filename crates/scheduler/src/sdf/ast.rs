//! IEEE 1497 Standard Delay Format (SDF v3.0) AST
//!
//! Strongly typed representation of SDF delay files, timing specifications,
//! interconnect delays, cell path delays (IOPATH), and dynamic timing check limits.

/// Selection mode for (min:typ:max) timing triplets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdfMode {
    Min,
    Typ,
    Max,
}

/// (min:typ:max) Timing Triplet in picoseconds or user timescale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SdfTriple {
    pub min: f64,
    pub typ: f64,
    pub max: f64,
}

impl SdfTriple {
    pub fn new(min: f64, typ: f64, max: f64) -> Self {
        Self { min, typ, max }
    }

    pub fn single(val: f64) -> Self {
        Self {
            min: val,
            typ: val,
            max: val,
        }
    }

    /// Resolves the triplet to a concrete delay based on the selected mode.
    #[inline]
    pub fn resolve(&self, mode: SdfMode) -> f64 {
        match mode {
            SdfMode::Min => self.min,
            SdfMode::Typ => self.typ,
            SdfMode::Max => self.max,
        }
    }
}

/// Delay specification entry in an SDF file.
#[derive(Debug, Clone, PartialEq)]
pub enum SdfDelayEntry {
    /// Pin-to-pin propagation delay through a cell: `(IOPATH in out (rise) (fall))`
    IOPath {
        from_pin: String,
        to_pin: String,
        rise: SdfTriple,
        fall: SdfTriple,
        turnoff: Option<SdfTriple>,
    },
    /// Port delay: `(PORT port (delay))`
    Port {
        port_name: String,
        delay: SdfTriple,
    },
    /// Distributed or lumped interconnect delay: `(INTERCONNECT driver load (delay))`
    Interconnect {
        driver_port: String,
        load_port: String,
        delay: SdfTriple,
    },
}

/// Dynamic timing check limit specification in an SDF file.
#[derive(Debug, Clone, PartialEq)]
pub enum SdfTimingCheckEntry {
    /// Setup check: `(SETUP data clk (limit))`
    Setup {
        data_port: String,
        clk_port: String,
        limit: SdfTriple,
    },
    /// Hold check: `(HOLD data clk (limit))`
    Hold {
        clk_port: String,
        data_port: String,
        limit: SdfTriple,
    },
    /// Setup and Hold check: `(SETUPHOLD data clk (setup_lim) (hold_lim))`
    SetupHold {
        clk_port: String,
        data_port: String,
        setup_limit: SdfTriple,
        hold_limit: SdfTriple,
    },
    /// Recovery check: `(RECOVERY rst clk (limit))`
    Recovery {
        rst_port: String,
        clk_port: String,
        limit: SdfTriple,
    },
    /// Removal check: `(REMOVAL rst clk (limit))`
    Removal {
        rst_port: String,
        clk_port: String,
        limit: SdfTriple,
    },
    /// Recovery and Removal check: `(RECREM rst clk (rec_lim) (rem_lim))`
    RecRem {
        rst_port: String,
        clk_port: String,
        rec_limit: SdfTriple,
        rem_limit: SdfTriple,
    },
    /// Pulse width check: `(WIDTH (posedge/negedge clk) (limit))`
    Width {
        port: String,
        is_high_pulse: bool,
        limit: SdfTriple,
    },
    /// Clock period check: `(PERIOD (posedge/negedge clk) (limit))`
    Period {
        port: String,
        limit: SdfTriple,
    },
    /// Signal skew check: `(SKEW sig1 sig2 (limit))`
    Skew {
        sig1_port: String,
        sig2_port: String,
        limit: SdfTriple,
    },
}

/// An annotated cell instance or generic cell type block in SDF.
#[derive(Debug, Clone, PartialEq)]
pub struct SdfCell {
    pub celltype: String,
    pub instance: String,
    pub delays: Vec<SdfDelayEntry>,
    pub timing_checks: Vec<SdfTimingCheckEntry>,
}

/// Complete parsed IEEE 1497 Standard Delay File.
#[derive(Debug, Clone, PartialEq)]
pub struct SdfDelayFile {
    pub sdf_version: String,
    pub design: String,
    pub date: Option<String>,
    pub vendor: Option<String>,
    pub divider: char,
    pub timescale: String,
    pub timescale_factor_ps: f64,
    pub cells: Vec<SdfCell>,
}

impl Default for SdfDelayFile {
    fn default() -> Self {
        Self {
            sdf_version: "3.0".to_string(),
            design: "top".to_string(),
            date: None,
            vendor: None,
            divider: '/',
            timescale: "1ps".to_string(),
            timescale_factor_ps: 1.0,
            cells: Vec::new(),
        }
    }
}
