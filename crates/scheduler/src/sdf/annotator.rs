//! Hierarchical SDF Back-Annotation Engine
//!
//! Applies IEEE 1497 SDF delays to netlist gates, pins, interconnects,
//! and timing check limit registers with min:typ:max selection and hierarchy mapping.

use std::collections::HashMap;
use crate::sdf::ast::{
    SdfDelayEntry, SdfDelayFile, SdfMode, SdfTimingCheckEntry,
};

/// Resolved dynamic timing check limit bound to a cell instance.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedTimingCheck {
    Setup {
        data_port: String,
        clk_port: String,
        limit_ps: f64,
    },
    Hold {
        clk_port: String,
        data_port: String,
        limit_ps: f64,
    },
    SetupHold {
        clk_port: String,
        data_port: String,
        setup_limit_ps: f64,
        hold_limit_ps: f64,
    },
    Recovery {
        rst_port: String,
        clk_port: String,
        limit_ps: f64,
    },
    Removal {
        rst_port: String,
        clk_port: String,
        limit_ps: f64,
    },
    RecRem {
        rst_port: String,
        clk_port: String,
        rec_limit_ps: f64,
        rem_limit_ps: f64,
    },
    Width {
        port: String,
        is_high_pulse: bool,
        limit_ps: f64,
    },
    Period {
        port: String,
        limit_ps: f64,
    },
    Skew {
        sig1_port: String,
        sig2_port: String,
        limit_ps: f64,
    },
}

/// Back-annotated database storing delays for Gate-Level Simulation (GLS).
#[derive(Debug, Clone, Default)]
pub struct BackAnnotatedDatabase {
    /// Interconnect delays: (driver_port, load_port) -> delay_ps
    pub interconnects: HashMap<(String, String), f64>,
    /// Cell IOPATH propagation delays: (instance_path, from_pin, to_pin) -> (rise_ps, fall_ps)
    pub iopaths: HashMap<(String, String, String), (f64, f64)>,
    /// Port input/output delays: (instance_path, port_name) -> delay_ps
    pub port_delays: HashMap<(String, String), f64>,
    /// Timing check limits per instance: instance_path -> list of checks
    pub timing_checks: HashMap<String, Vec<ResolvedTimingCheck>>,
}

pub struct SdfAnnotator {
    mode: SdfMode,
    scope_prefix: String,
}

impl SdfAnnotator {
    pub fn new(mode: SdfMode, scope_prefix: impl Into<String>) -> Self {
        let mut prefix = scope_prefix.into();
        if !prefix.is_empty() && !prefix.ends_with('.') && !prefix.ends_with('/') {
            prefix.push('.');
        }
        Self {
            mode,
            scope_prefix: prefix,
        }
    }

    /// Annotates an `SdfDelayFile` into a `BackAnnotatedDatabase`.
    pub fn annotate(&self, sdf: &SdfDelayFile) -> BackAnnotatedDatabase {
        let mut db = BackAnnotatedDatabase::default();

        for cell in &sdf.cells {
            let inst_path = self.normalize_instance_path(&cell.instance, sdf.divider);

            // 1. Process delays (IOPATH, PORT, INTERCONNECT)
            for delay in &cell.delays {
                match delay {
                    SdfDelayEntry::IOPath {
                        from_pin,
                        to_pin,
                        rise,
                        fall,
                        ..
                    } => {
                        let rise_ps = rise.resolve(self.mode);
                        let fall_ps = fall.resolve(self.mode);
                        db.iopaths.insert(
                            (inst_path.clone(), from_pin.clone(), to_pin.clone()),
                            (rise_ps, fall_ps),
                        );
                    }
                    SdfDelayEntry::Port { port_name, delay } => {
                        let d_ps = delay.resolve(self.mode);
                        db.port_delays
                            .insert((inst_path.clone(), port_name.clone()), d_ps);
                    }
                    SdfDelayEntry::Interconnect {
                        driver_port,
                        load_port,
                        delay,
                    } => {
                        let d_ps = delay.resolve(self.mode);
                        let drv = self.normalize_hierarchical_port(driver_port, sdf.divider);
                        let load = self.normalize_hierarchical_port(load_port, sdf.divider);
                        db.interconnects.insert((drv, load), d_ps);
                    }
                }
            }

            // 2. Process timing checks (SETUP, HOLD, SETUPHOLD, etc.)
            for tc in &cell.timing_checks {
                if let Some(resolved) = self.resolve_timing_check(tc) {
                    db.timing_checks
                        .entry(inst_path.clone())
                        .or_default()
                        .push(resolved);
                }
            }
        }

        db
    }

    fn resolve_timing_check(&self, tc: &SdfTimingCheckEntry) -> Option<ResolvedTimingCheck> {
        match tc {
            SdfTimingCheckEntry::Setup {
                data_port,
                clk_port,
                limit,
            } => Some(ResolvedTimingCheck::Setup {
                data_port: data_port.clone(),
                clk_port: clk_port.clone(),
                limit_ps: limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::Hold {
                clk_port,
                data_port,
                limit,
            } => Some(ResolvedTimingCheck::Hold {
                clk_port: clk_port.clone(),
                data_port: data_port.clone(),
                limit_ps: limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::SetupHold {
                clk_port,
                data_port,
                setup_limit,
                hold_limit,
            } => Some(ResolvedTimingCheck::SetupHold {
                clk_port: clk_port.clone(),
                data_port: data_port.clone(),
                setup_limit_ps: setup_limit.resolve(self.mode),
                hold_limit_ps: hold_limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::Recovery {
                rst_port,
                clk_port,
                limit,
            } => Some(ResolvedTimingCheck::Recovery {
                rst_port: rst_port.clone(),
                clk_port: clk_port.clone(),
                limit_ps: limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::Removal {
                rst_port,
                clk_port,
                limit,
            } => Some(ResolvedTimingCheck::Removal {
                rst_port: rst_port.clone(),
                clk_port: clk_port.clone(),
                limit_ps: limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::RecRem {
                rst_port,
                clk_port,
                rec_limit,
                rem_limit,
            } => Some(ResolvedTimingCheck::RecRem {
                rst_port: rst_port.clone(),
                clk_port: clk_port.clone(),
                rec_limit_ps: rec_limit.resolve(self.mode),
                rem_limit_ps: rem_limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::Width {
                port,
                is_high_pulse,
                limit,
            } => Some(ResolvedTimingCheck::Width {
                port: port.clone(),
                is_high_pulse: *is_high_pulse,
                limit_ps: limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::Period { port, limit } => Some(ResolvedTimingCheck::Period {
                port: port.clone(),
                limit_ps: limit.resolve(self.mode),
            }),
            SdfTimingCheckEntry::Skew {
                sig1_port,
                sig2_port,
                limit,
            } => Some(ResolvedTimingCheck::Skew {
                sig1_port: sig1_port.clone(),
                sig2_port: sig2_port.clone(),
                limit_ps: limit.resolve(self.mode),
            }),
        }
    }

    fn normalize_instance_path(&self, raw: &str, divider: char) -> String {
        if raw == "*" {
            return "*".to_string();
        }
        let replaced = raw.replace(divider, ".");
        if self.scope_prefix.is_empty() {
            replaced
        } else {
            format!("{}{}", self.scope_prefix, replaced)
        }
    }

    fn normalize_hierarchical_port(&self, raw: &str, divider: char) -> String {
        let replaced = raw.replace(divider, ".");
        if self.scope_prefix.is_empty() {
            replaced
        } else {
            format!("{}{}", self.scope_prefix, replaced)
        }
    }
}
