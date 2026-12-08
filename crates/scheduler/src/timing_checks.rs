//! IEEE 1800-2023 § 31 Dynamic Timing Checks & GLS Notifier Engine
//!
//! Evaluates $setup, $hold, $setuphold, $recovery, $removal, $recrem,
//! $width, $period, and $skew checks during simulation, modeling negative delay
//! compensation and notifier-driven standard cell UDP X-propagation.

use std::collections::HashMap;
use sim_core::logic4::Logic4Val;

/// Edge transition recorded on a signal pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeType {
    Posedge,
    Negedge,
    Any,
}

/// Timestamped edge record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalEdge {
    pub time_ps: f64,
    pub edge: EdgeType,
    pub val: Logic4Val,
}

/// Specific timing check specification.
#[derive(Debug, Clone)]
pub enum TimingCheckKind {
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

/// Registered dynamic timing check descriptor on a cell instance.
#[derive(Debug, Clone)]
pub struct TimingCheckDescriptor {
    pub id: u64,
    pub instance_path: String,
    pub check: TimingCheckKind,
    pub notifier_name: Option<String>,
    pub output_port_to_corrupt: Option<String>,
    pub violations_count: u64,
}

/// Timing violation report.
#[derive(Debug, Clone, PartialEq)]
pub struct TimingViolation {
    pub check_name: String,
    pub instance_path: String,
    pub time_ps: f64,
    pub delta_ps: f64,
    pub limit_ps: f64,
    pub message: String,
    pub notifier_name: Option<String>,
    pub output_to_corrupt: Option<String>,
}

/// Engine tracking signal transitions and executing dynamic timing checks.
pub struct TimingCheckEngine {
    checks: Vec<TimingCheckDescriptor>,
    edge_history: HashMap<String, Vec<SignalEdge>>,
    notifiers: HashMap<String, Logic4Val>,
    output_overrides: HashMap<String, Logic4Val>,
    current_time_ps: f64,
    next_check_id: u64,
    timing_checks_enabled: bool,
}

impl Default for TimingCheckEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TimingCheckEngine {
    pub fn new() -> Self {
        Self {
            checks: Vec::new(),
            edge_history: HashMap::new(),
            notifiers: HashMap::new(),
            output_overrides: HashMap::new(),
            current_time_ps: 0.0,
            next_check_id: 1,
            timing_checks_enabled: true,
        }
    }

    pub fn set_timing_checks_enabled(&mut self, enabled: bool) {
        self.timing_checks_enabled = enabled;
    }

    pub fn set_current_time(&mut self, time_ps: f64) {
        self.current_time_ps = time_ps;
    }

    /// Returns `true` when no timing checks are registered.
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }

    /// Registers a new timing check on a cell instance.
    pub fn add_timing_check(
        &mut self,
        instance_path: impl Into<String>,
        check: TimingCheckKind,
        notifier_name: Option<String>,
        output_port_to_corrupt: Option<String>,
    ) -> u64 {
        let id = self.next_check_id;
        self.next_check_id += 1;
        self.checks.push(TimingCheckDescriptor {
            id,
            instance_path: instance_path.into(),
            check,
            notifier_name,
            output_port_to_corrupt,
            violations_count: 0,
        });
        id
    }

    /// Records an edge transition on a signal port/net.
    pub fn record_signal_transition(
        &mut self,
        full_port_name: &str,
        new_val: Logic4Val,
    ) -> Vec<TimingViolation> {
        let prev_val = self
            .edge_history
            .get(full_port_name)
            .and_then(|h| h.last())
            .map(|e| e.val)
            .unwrap_or(Logic4Val::SCALAR_X);

        if prev_val == new_val {
            return Vec::new();
        }

        let edge = if prev_val == Logic4Val::SCALAR_0 && new_val == Logic4Val::SCALAR_1 {
            EdgeType::Posedge
        } else if prev_val == Logic4Val::SCALAR_1 && new_val == Logic4Val::SCALAR_0 {
            EdgeType::Negedge
        } else {
            EdgeType::Any
        };

        let record = SignalEdge {
            time_ps: self.current_time_ps,
            edge,
            val: new_val,
        };

        let hist = self
            .edge_history
            .entry(full_port_name.to_string())
            .or_default();
        hist.push(record);
        if hist.len() > 16 {
            hist.remove(0);
        }

        if !self.timing_checks_enabled {
            return Vec::new();
        }

        // Evaluate all registered checks affected by this transition
        self.evaluate_checks_for_transition(full_port_name, edge, new_val)
    }

    fn evaluate_checks_for_transition(
        &mut self,
        trigger_port: &str,
        edge: EdgeType,
        _new_val: Logic4Val,
    ) -> Vec<TimingViolation> {
        let mut violations = Vec::new();
        let mut violated_check_indices = Vec::new();
        let now = self.current_time_ps;
        let edge_history = &self.edge_history;

        for (idx, check_desc) in self.checks.iter().enumerate() {
            let inst = &check_desc.instance_path;

            match &check_desc.check {
                TimingCheckKind::Setup { data_port, clk_port, limit_ps } => {
                    let full_clk = format!("{}.{}", inst, clk_port);
                    let full_data = format!("{}.{}", inst, data_port);

                    if trigger_port == full_clk && edge == EdgeType::Posedge {
                        // Clock posedge: check last data transition
                        if let Some(last_data) = Self::get_last_transition(edge_history, &full_data) {
                            let delta = now - last_data.time_ps;
                            if delta < *limit_ps {
                                let msg = format!(
                                    "** Error: $setup( {}: {:.1} ps, posedge {}: {:.1} ps, {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    data_port, last_data.time_ps, clk_port, now, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$setup".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::Hold { clk_port, data_port, limit_ps } => {
                    let full_clk = format!("{}.{}", inst, clk_port);
                    let full_data = format!("{}.{}", inst, data_port);

                    if trigger_port == full_data {
                        // Data transition: check how long after last clock edge
                        if let Some(last_clk) = Self::get_last_edge(edge_history, &full_clk, EdgeType::Posedge) {
                            let delta = now - last_clk.time_ps;
                            if delta < *limit_ps {
                                let msg = format!(
                                    "** Error: $hold( posedge {}: {:.1} ps, {}: {:.1} ps, {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    clk_port, last_clk.time_ps, data_port, now, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$hold".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::SetupHold {
                    clk_port,
                    data_port,
                    setup_limit_ps,
                    hold_limit_ps,
                } => {
                    let full_clk = format!("{}.{}", inst, clk_port);
                    let full_data = format!("{}.{}", inst, data_port);

                    // Setup portion: checked on clock posedge
                    if trigger_port == full_clk && edge == EdgeType::Posedge {
                        if let Some(last_data) = Self::get_last_transition(edge_history, &full_data) {
                            let delta = now - last_data.time_ps;
                            if delta < *setup_limit_ps {
                                let msg = format!(
                                    "** Error: $setuphold( posedge {}: {:.1} ps, {}: {:.1} ps, setup limit: {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    clk_port, now, data_port, last_data.time_ps, setup_limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$setuphold (setup)".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *setup_limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }

                    // Hold portion: checked on data transition
                    if trigger_port == full_data {
                        if let Some(last_clk) = Self::get_last_edge(edge_history, &full_clk, EdgeType::Posedge) {
                            let delta = now - last_clk.time_ps;
                            if delta < *hold_limit_ps {
                                let msg = format!(
                                    "** Error: $setuphold( posedge {}: {:.1} ps, {}: {:.1} ps, hold limit: {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    clk_port, last_clk.time_ps, data_port, now, hold_limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$setuphold (hold)".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *hold_limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::Recovery { rst_port, clk_port, limit_ps } => {
                    let full_clk = format!("{}.{}", inst, clk_port);
                    let full_rst = format!("{}.{}", inst, rst_port);

                    if trigger_port == full_clk && edge == EdgeType::Posedge {
                        if let Some(last_rst) = Self::get_last_edge(edge_history, &full_rst, EdgeType::Posedge) {
                            let delta = now - last_rst.time_ps;
                            if delta < *limit_ps {
                                let msg = format!(
                                    "** Error: $recovery( {}: {:.1} ps, posedge {}: {:.1} ps, {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    rst_port, last_rst.time_ps, clk_port, now, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$recovery".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::Removal { rst_port, clk_port, limit_ps } => {
                    let full_clk = format!("{}.{}", inst, clk_port);
                    let full_rst = format!("{}.{}", inst, rst_port);

                    if trigger_port == full_rst && edge == EdgeType::Posedge {
                        if let Some(last_clk) = Self::get_last_edge(edge_history, &full_clk, EdgeType::Posedge) {
                            let delta = now - last_clk.time_ps;
                            if delta < *limit_ps {
                                let msg = format!(
                                    "** Error: $removal( posedge {}: {:.1} ps, {}: {:.1} ps, {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    clk_port, last_clk.time_ps, rst_port, now, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$removal".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::RecRem { rst_port, clk_port, rec_limit_ps, rem_limit_ps } => {
                    let full_clk = format!("{}.{}", inst, clk_port);
                    let full_rst = format!("{}.{}", inst, rst_port);

                    if trigger_port == full_clk && edge == EdgeType::Posedge {
                        if let Some(last_rst) = Self::get_last_edge(edge_history, &full_rst, EdgeType::Posedge) {
                            let delta = now - last_rst.time_ps;
                            if delta < *rec_limit_ps {
                                let msg = format!(
                                    "** Error: $recrem (recovery)( {}: {:.1} ps, posedge {}: {:.1} ps, {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    rst_port, last_rst.time_ps, clk_port, now, rec_limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$recrem (recovery)".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *rec_limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }

                    if trigger_port == full_rst && edge == EdgeType::Posedge {
                        if let Some(last_clk) = Self::get_last_edge(edge_history, &full_clk, EdgeType::Posedge) {
                            let delta = now - last_clk.time_ps;
                            if delta < *rem_limit_ps {
                                let msg = format!(
                                    "** Error: $recrem (removal)( posedge {}: {:.1} ps, {}: {:.1} ps, {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    clk_port, last_clk.time_ps, rst_port, now, rem_limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$recrem (removal)".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: delta,
                                    limit_ps: *rem_limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::Width { port, is_high_pulse, limit_ps } => {
                    let full_port = format!("{}.{}", inst, port);
                    if trigger_port == full_port {
                        let expected_prior = if *is_high_pulse { EdgeType::Posedge } else { EdgeType::Negedge };
                        if let Some(prior) = Self::get_prior_edge(edge_history, &full_port, expected_prior) {
                            let duration = now - prior.time_ps;
                            if duration < *limit_ps {
                                let pulse_type = if *is_high_pulse { "HIGH" } else { "LOW" };
                                let msg = format!(
                                    "** Error: $width( {} {} pulse: {:.1} ps, minimum: {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    port, pulse_type, duration, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$width".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: duration,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::Period { port, limit_ps } => {
                    let full_port = format!("{}.{}", inst, port);
                    if trigger_port == full_port && edge == EdgeType::Posedge {
                        if let Some(prior_posedge) = Self::get_prior_edge(edge_history, &full_port, EdgeType::Posedge) {
                            let period = now - prior_posedge.time_ps;
                            if period < *limit_ps {
                                let msg = format!(
                                    "** Error: $period( posedge {}: period {:.1} ps, minimum: {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    port, period, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$period".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: period,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
                TimingCheckKind::Skew { sig1_port, sig2_port, limit_ps } => {
                    let full_sig1 = format!("{}.{}", inst, sig1_port);
                    let full_sig2 = format!("{}.{}", inst, sig2_port);

                    if trigger_port == full_sig2 && edge == EdgeType::Posedge {
                        if let Some(last_sig1) = Self::get_last_edge(edge_history, &full_sig1, EdgeType::Posedge) {
                            let skew = (now - last_sig1.time_ps).abs();
                            if skew > *limit_ps {
                                let msg = format!(
                                    "** Error: $skew( {}: {:.1} ps, {}: {:.1} ps, skew {:.1} ps, max: {:.1} ps );\n   Time: {:.1} ps  Scope: {}",
                                    sig1_port, last_sig1.time_ps, sig2_port, now, skew, limit_ps, now, inst
                                );
                                violated_check_indices.push(idx);
                                violations.push(TimingViolation {
                                    check_name: "$skew".to_string(),
                                    instance_path: inst.clone(),
                                    time_ps: now,
                                    delta_ps: skew,
                                    limit_ps: *limit_ps,
                                    message: msg,
                                    notifier_name: check_desc.notifier_name.clone(),
                                    output_to_corrupt: check_desc.output_port_to_corrupt.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }

        // Increment violation counters
        for idx in violated_check_indices {
            self.checks[idx].violations_count += 1;
        }

        // Apply notifier toggling and output X-propagation for each violation
        for viol in &violations {
            if let Some(ref notif) = viol.notifier_name {
                let full_notif = format!("{}.{}", viol.instance_path, notif);
                let current = self.notifiers.get(&full_notif).copied().unwrap_or(Logic4Val::SCALAR_0);
                let toggled = if current == Logic4Val::SCALAR_0 {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_0
                };
                self.notifiers.insert(full_notif, toggled);
            }

            if let Some(ref out_port) = viol.output_to_corrupt {
                let full_out = format!("{}.{}", viol.instance_path, out_port);
                self.output_overrides.insert(full_out, Logic4Val::SCALAR_X);
            }
        }

        violations
    }

    fn get_last_transition(edge_history: &HashMap<String, Vec<SignalEdge>>, port: &str) -> Option<SignalEdge> {
        edge_history.get(port)?.last().copied()
    }

    fn get_last_edge(edge_history: &HashMap<String, Vec<SignalEdge>>, port: &str, edge: EdgeType) -> Option<SignalEdge> {
        edge_history
            .get(port)?
            .iter()
            .rev()
            .find(|e| e.edge == edge)
            .copied()
    }

    fn get_prior_edge(edge_history: &HashMap<String, Vec<SignalEdge>>, port: &str, edge: EdgeType) -> Option<SignalEdge> {
        let hist = edge_history.get(port)?;
        // Find second-to-last or prior edge
        hist.iter().rev().skip(1).find(|e| e.edge == edge).copied()
    }

    /// Queries whether a cell output port has been driven to X due to dynamic timing violation.
    pub fn get_output_override(&self, full_port: &str) -> Option<Logic4Val> {
        self.output_overrides.get(full_port).copied()
    }

    /// Queries the current value of a notifier register.
    pub fn get_notifier_value(&self, full_notifier: &str) -> Logic4Val {
        self.notifiers
            .get(full_notifier)
            .copied()
            .unwrap_or(Logic4Val::SCALAR_0)
    }

    /// Generates timing check summary report.
    pub fn generate_summary_report(&self) -> String {
        let mut report = String::new();
        report.push_str("================================================================================\n");
        report.push_str("                   Dynamic Timing Check Violation Summary                       \n");
        report.push_str("================================================================================\n");
        report.push_str(&format!(
            "{:<36} {:<24} {:<12}\n",
            "Instance Scope", "Check Type", "Violations"
        ));
        report.push_str("--------------------------------------------------------------------------------\n");

        let mut total_violations = 0;
        for c in &self.checks {
            let check_name = match &c.check {
                TimingCheckKind::Setup { .. } => "$setup",
                TimingCheckKind::Hold { .. } => "$hold",
                TimingCheckKind::SetupHold { .. } => "$setuphold",
                TimingCheckKind::Recovery { .. } => "$recovery",
                TimingCheckKind::Removal { .. } => "$removal",
                TimingCheckKind::RecRem { .. } => "$recrem",
                TimingCheckKind::Width { .. } => "$width",
                TimingCheckKind::Period { .. } => "$period",
                TimingCheckKind::Skew { .. } => "$skew",
            };
            report.push_str(&format!(
                "{:<36} {:<24} {:<12}\n",
                c.instance_path, check_name, c.violations_count
            ));
            total_violations += c.violations_count;
        }

        report.push_str("--------------------------------------------------------------------------------\n");
        report.push_str(&format!(
            "{:<36} {:<24} {:<12}\n",
            "TOTAL VIOLATIONS", "", total_violations
        ));
        report.push_str("================================================================================\n");
        report
    }
}
