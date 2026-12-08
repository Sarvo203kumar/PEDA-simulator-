//! Dockable Workbench Panel abstraction & Cross-Domain Event Bus.

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_gui::{PixelBuffer, PhotonicWorkbench, Rgba, ViewTab};
use diff_photonic_pdk::{DrcReport, PdkDrcEngine, PhotonicPdk, QpuMeshLayoutSynthesizer};
use diff_photonic_quantum::clements::ClementsMesh;
use electro_photonic_bridge::{
    CoSimStepOutput, CoSimTraceSample, PhotonicSnapshot, PhysicalMultiphysicsReport,
};
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use std::collections::HashMap;

/// Events emitted across the unified shell when state changes in any domain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CrossDomainEvent {
    PhaseAnglesComputed {
        heater_id: String,
        theta_rad: f64,
        phi_rad: f64,
    },
    DacRegistersUpdated {
        channel: usize,
        hdl_net: String,
        code: u16,
    },
    GdsiiCellSelected {
        cell_name: String,
    },
    WaveformTimeChanged {
        time_fs: u64,
    },
    PhotonStateChanged {
        fock_state: Vec<usize>,
        bar_transmission: f64,
        cross_transmission: f64,
    },
    OptimizationConverged {
        verified_transmission: f64,
        dac_codes: Vec<u16>,
    },
}

/// Shared panel trait enabling composition of HDL, Photonic, and Physical workbenches
/// inside one shell without merging their internal renderers.
pub trait WorkbenchPanel {
    fn title(&self) -> &str;
    fn render_panel(&self, buf: &mut PixelBuffer);
    fn on_event(&mut self, event: &CrossDomainEvent);
    fn on_command(&mut self, cmd: &str) -> Vec<CrossDomainEvent>;
}

/// Panel 1: HDL Discrete-Event Simulation, DAC Register Inspector & Mixed-Signal Waveform Scope.
pub struct HdlSimPanel {
    pub top_module: String,
    pub current_time_fs: u64,
    pub registers: HashMap<String, Logic4Val>,
    pub history: Vec<(u64, String, Logic4Val)>,
    pub trace_history: Vec<CoSimTraceSample>,
    pub selected_register: Option<String>,
    pub scrubbed_time_fs: Option<u64>,
    pub last_status: String,
}

impl HdlSimPanel {
    pub fn new(top_module: impl Into<String>) -> Self {
        let mut registers = HashMap::new();
        registers.insert("dac_driver_top.heater_dac_0".into(), Logic4Val::from_u64(0x0000));
        registers.insert("dac_driver_top.heater_dac_1".into(), Logic4Val::from_u64(0x0000));
        registers.insert("dac_driver_top.det_out_0".into(), Logic4Val::SCALAR_0);
        Self {
            top_module: top_module.into(),
            current_time_fs: 0,
            registers,
            history: Vec::new(),
            trace_history: Vec::new(),
            selected_register: None,
            scrubbed_time_fs: None,
            last_status: "IDLE".to_string(),
        }
    }

    pub fn set_register(&mut self, net: &str, val: Logic4Val) {
        self.registers.insert(net.to_string(), val);
        self.history.push((self.current_time_fs, net.to_string(), val));
    }

    pub fn sorted_register_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.registers.keys().cloned().collect();
        keys.sort();
        keys
    }
}

impl WorkbenchPanel for HdlSimPanel {
    fn title(&self) -> &str {
        "HDL SIMULATOR"
    }

    fn render_panel(&self, buf: &mut PixelBuffer) {
        buf.clear(Rgba::DARK_BG);
        buf.draw_rect(0, 0, buf.width as i32, 24, Rgba::GRID_LINE, Some(Rgba::PANEL_BG));
        buf.draw_text(
            8,
            8,
            &format!(
                "HDL: {} ({} NS) [SAMPLES:{}]",
                self.top_module.to_uppercase(),
                self.current_time_fs / 1_000_000,
                self.trace_history.len()
            ),
            Rgba::CYAN,
        );

        let keys = self.sorted_register_keys();
        let has_scope = buf.height >= 200;
        let reg_bottom = if has_scope {
            (buf.height as i32 / 2).max(96)
        } else {
            buf.height as i32 - 8
        };

        let mut y = 34;
        for k in &keys {
            if y + 18 >= reg_bottom {
                break;
            }
            let val = self.registers[k];
            let val_str = if val.is_2state() {
                format!("0X{:04X}", val.aval)
            } else {
                "XXXX".to_string()
            };
            let is_sel = self.selected_register.as_deref() == Some(k.as_str());
            let color = if is_sel {
                Rgba::YELLOW
            } else if val.is_2state() {
                Rgba::GREEN
            } else {
                Rgba::RED
            };
            if is_sel {
                buf.draw_rect(4, y - 4, buf.width as i32 - 8, 18, Rgba::YELLOW, None);
            }
            let short_name = k.split('.').last().unwrap_or(k).to_uppercase();
            buf.draw_text(10, y, &format!("{}: {}", short_name, val_str), color);
            let bar_x = 180;
            let bar_w = (buf.width as i32 - 196).max(20);
            let frac = (val.aval & 0xFFFF) as f64 / 65535.0;
            buf.draw_progress_bar(bar_x, y - 2, bar_w, 12, frac, color);
            y += 22;
        }

        if has_scope {
            let scope_y = reg_bottom + 4;
            let scope_h = (buf.height as i32 - scope_y - 6).max(40);
            let scope_x = 8;
            let scope_w = (buf.width as i32 - 16).max(60);
            buf.draw_rect(scope_x, scope_y, scope_w, scope_h, Rgba::GRID_LINE, Some(Rgba::PANEL_BG));
            buf.draw_text(scope_x + 6, scope_y + 4, "MIXED-SIGNAL TRACE (BAR=GRN CRS=YLW)", Rgba::CYAN);

            if !self.trace_history.is_empty() {
                let n = self.trace_history.len();
                let plot_x0 = scope_x + 8;
                let plot_w = (scope_w - 16).max(20);
                let plot_y0 = scope_y + 20;
                let plot_h = (scope_h - 28).max(16);

                let t_min = self.trace_history.first().map(|s| s.time_fs).unwrap_or(0);
                let t_max = self.trace_history.last().map(|s| s.time_fs).unwrap_or(1).max(t_min + 1);

                for idx in 0..n {
                    let s = &self.trace_history[idx];
                    let px = if n == 1 {
                        plot_x0 + plot_w / 2
                    } else {
                        plot_x0 + ((idx as i32 * plot_w) / (n as i32 - 1).max(1))
                    };
                    let py_bar = plot_y0 + ((1.0 - s.bar_transmission.clamp(0.0, 1.0)) * plot_h as f64) as i32;
                    let py_crs = plot_y0 + ((1.0 - s.cross_transmission.clamp(0.0, 1.0)) * plot_h as f64) as i32;
                    buf.draw_rect(px - 1, py_bar - 1, 3, 3, Rgba::GREEN, Some(Rgba::GREEN));
                    buf.draw_rect(px - 1, py_crs - 1, 3, 3, Rgba::YELLOW, Some(Rgba::YELLOW));
                }

                if let Some(cur_t) = self.scrubbed_time_fs {
                    let frac = ((cur_t.saturating_sub(t_min)) as f64 / (t_max - t_min) as f64).clamp(0.0, 1.0);
                    let cx = plot_x0 + (frac * plot_w as f64) as i32;
                    buf.draw_line(cx, plot_y0, cx, plot_y0 + plot_h, Rgba::WHITE);
                }
            }
        }
    }

    fn on_event(&mut self, event: &CrossDomainEvent) {
        match event {
            CrossDomainEvent::DacRegistersUpdated { hdl_net, code, .. } => {
                self.set_register(hdl_net, Logic4Val::from_u64(*code as u64));
            }
            CrossDomainEvent::WaveformTimeChanged { time_fs } => {
                self.current_time_fs = *time_fs;
            }
            _ => {}
        }
    }

    fn on_command(&mut self, cmd: &str) -> Vec<CrossDomainEvent> {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            return Vec::new();
        }
        if parts[0] == "step" {
            self.current_time_fs += 1_000_000;
            self.last_status = format!("STEPPED TO {} FS", self.current_time_fs);
            return vec![CrossDomainEvent::WaveformTimeChanged {
                time_fs: self.current_time_fs,
            }];
        }
        Vec::new()
    }
}

/// Panel 2: Photonic & Quantum Co-Simulation Panel wrapping `PhotonicWorkbench`.
pub struct PhotonicPanel {
    pub inner: PhotonicWorkbench,
    pub last_snapshot: Option<PhotonicSnapshot>,
    pub selected_heater: Option<String>,
}

impl PhotonicPanel {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            inner: PhotonicWorkbench::new(width, height),
            last_snapshot: None,
            selected_heater: None,
        }
    }

    pub fn update_from_cosim(&mut self, out: &CoSimStepOutput) {
        let phase0 = out.snapshot.phase_angles_rad.first().copied().unwrap_or(0.0);
        let phase1 = out.snapshot.phase_angles_rad.get(1).copied().unwrap_or(0.0);
        self.inner.phase_offset_rad = phase1 - phase0;
        self.last_snapshot = Some(out.snapshot.clone());
        let t_bar = out.snapshot.transmission_matrix.get(0, 0).norm_sqr();
        self.inner.status_text = format!(
            "T={}NS BAR={:.3} DPHI={:.2}",
            out.time_fs / 1_000_000,
            t_bar,
            phase1 - phase0
        );
    }

    pub fn set_mode_profile_tab(&mut self) {
        self.inner.active_tab = ViewTab::ModeProfile;
    }
}

impl WorkbenchPanel for PhotonicPanel {
    fn title(&self) -> &str {
        "PHOTONIC QUANTUM"
    }

    fn render_panel(&self, buf: &mut PixelBuffer) {
        self.inner.render_frame(buf);
        if let Some(ref snap) = self.last_snapshot {
            let t_bar = snap.transmission_matrix.get(0, 0).norm_sqr();
            let t_cross = snap.transmission_matrix.get(1, 0).norm_sqr();
            let info = if snap.is_unknown_x {
                "BRIDGE: X-STATE PROPAGATED".to_string()
            } else {
                format!("BRIDGE: TBAR={:.2} TCROSS={:.2}", t_bar, t_cross)
            };
            buf.draw_text(10, 42, &info, Rgba::YELLOW);
        }
    }

    fn on_event(&mut self, event: &CrossDomainEvent) {
        match event {
            CrossDomainEvent::PhaseAnglesComputed { heater_id, theta_rad, .. } => {
                self.selected_heater = Some(heater_id.clone());
                self.inner.status_text = format!("HEATER {}: {:.3} RAD", heater_id.to_uppercase(), theta_rad);
            }
            CrossDomainEvent::GdsiiCellSelected { cell_name } => {
                self.selected_heater = Some(cell_name.clone());
            }
            _ => {}
        }
    }

    fn on_command(&mut self, cmd: &str) -> Vec<CrossDomainEvent> {
        let lower = cmd.trim().to_ascii_lowercase();
        match lower.as_str() {
            "tab spectrum" | "sweep" => {
                self.inner.set_tab(ViewTab::CircuitSpectrum);
            }
            "tab mode" => {
                self.inner.set_tab(ViewTab::ModeProfile);
            }
            "tab hom" | "tab quantum" => {
                self.inner.set_tab(ViewTab::QuantumHom);
            }
            _ => {}
        }
        Vec::new()
    }
}

/// Panel 3: Physical PDK Layout, Thermal Hotspot & DRC/LVS/PEX Panel.
pub struct PhysicalLayoutPanel {
    pub pdk: PhotonicPdk,
    pub last_drc: Option<DrcReport>,
    pub multiphysics: Option<PhysicalMultiphysicsReport>,
    pub last_gds_bytes: usize,
    pub cell_count: usize,
    pub selected_cell: String,
}

impl PhysicalLayoutPanel {
    pub fn new(pdk_name: &str) -> Self {
        let pdk = match pdk_name.to_ascii_lowercase().as_str() {
            s if s.contains("siepic") => PhotonicPdk::siepic_ubc(),
            s if s.contains("gf") || s.contains("fotonix") => PhotonicPdk::gf_fotonix(),
            _ => PhotonicPdk::aim_photonics(),
        };
        let mut panel = Self {
            pdk,
            last_drc: None,
            multiphysics: None,
            last_gds_bytes: 0,
            cell_count: 0,
            selected_cell: "mzi_0".to_string(),
        };
        panel.synthesize_and_check();
        panel
    }

    pub fn synthesize_and_check(&mut self) -> Vec<u8> {
        let mut target_u = MatrixC64::zeros(4, 4);
        for j in 0..4 {
            for k in 0..4 {
                let angle = 2.0 * std::f64::consts::PI * ((j * k) as f64) / 4.0;
                target_u.set(j, k, Complex::exp_i(angle) * Complex::real(0.5));
            }
        }
        let mesh = ClementsMesh::decompose(&target_u).expect("QFT mesh");
        let synth = QpuMeshLayoutSynthesizer::new(self.pdk.clone());
        let (mut gds, placed_cells, _) = synth.synthesize(&mesh, "PHOTON_EDA_QPU");
        let bytes = gds.finalize().to_vec();
        self.last_gds_bytes = bytes.len();
        self.cell_count = placed_cells.len();
        self.last_drc = Some(PdkDrcEngine::new(&self.pdk).verify_drc(&placed_cells));
        bytes
    }
}

impl WorkbenchPanel for PhysicalLayoutPanel {
    fn title(&self) -> &str {
        "PHYSICAL LAYOUT"
    }

    fn render_panel(&self, buf: &mut PixelBuffer) {
        buf.clear(Rgba::DARK_BG);
        buf.draw_rect(0, 0, buf.width as i32, 24, Rgba::GRID_LINE, Some(Rgba::ELEVATED_BG));
        buf.draw_text(8, 8, &format!("PHYSICAL PDK CELLS: {}", self.cell_count), Rgba::CYAN);

        // Draw schematic representation of MZI cells shaded by thermal hotspot temperature
        let cols = 4;
        let cell_w = ((buf.width as i32 - 40) / cols).max(30);
        let cell_h = 36;
        for i in 0..self.cell_count {
            let col = (i % 4) as i32;
            let row = (i / 4) as i32;
            let x = 20 + col * (cell_w + 6);
            let y = 40 + row * (cell_h + 12);
            let is_sel = self.selected_cell == format!("mzi_{i}");
            let cell_temp = self
                .multiphysics
                .as_ref()
                .and_then(|mp| mp.per_cell_temp_c.get(i).copied())
                .unwrap_or(25.0);
            let fill = if cell_temp > 60.0 {
                Rgba::new(71, 25, 31, 255) // #47191F coral tint
            } else if cell_temp > 35.0 {
                Rgba::new(66, 46, 13, 255) // #422E0D amber tint
            } else {
                Rgba::ELEVATED_BG
            };
            let border = if is_sel {
                Rgba::YELLOW
            } else if cell_temp > 60.0 {
                Rgba::RED
            } else if cell_temp > 35.0 {
                Rgba::YELLOW
            } else {
                Rgba::STRONG_BORDER
            };
            buf.draw_rect(x, y, cell_w - 6, cell_h, border, Some(fill));
            if self.multiphysics.is_some() {
                buf.draw_text(x + 6, y + 8, &format!("MZI {}", i), Rgba::WHITE);
                buf.draw_text(x + 6, y + 20, &format!("{:.0}C", cell_temp), Rgba::YELLOW);
            } else {
                buf.draw_text(x + 6, y + 14, &format!("MZI {}", i), Rgba::WHITE);
            }
        }

        if let Some(ref mp) = self.multiphysics {
            buf.draw_text(
                10,
                buf.height as i32 - 36,
                &format!(
                    "TMAX:{:.1}C IR:{:.1}MV LVS:{} PEX:{:.1}PS",
                    mp.peak_temp_c,
                    mp.max_ir_drop_mv,
                    if mp.lvs_matched { "OK" } else { "DIFF" },
                    mp.pex_elmore_delay_ps
                ),
                Rgba::CYAN,
            );
        }

        let drc_text = match &self.last_drc {
            Some(r) if r.is_clean => format!("DRC CLEAN ({} RULES) GDS {}B", r.rules_checked, self.last_gds_bytes),
            Some(r) => format!("DRC FAIL ({} VIOLATIONS)", r.violations.len()),
            None => "DRC NOT RUN".to_string(),
        };
        let drc_col = match &self.last_drc {
            Some(r) if r.is_clean => Rgba::GREEN,
            _ => Rgba::RED,
        };
        buf.draw_text(10, buf.height as i32 - 20, &drc_text, drc_col);
    }

    fn on_event(&mut self, event: &CrossDomainEvent) {
        if let CrossDomainEvent::GdsiiCellSelected { cell_name } = event {
            self.selected_cell = cell_name.clone();
        }
    }

    fn on_command(&mut self, cmd: &str) -> Vec<CrossDomainEvent> {
        if cmd.trim().eq_ignore_ascii_case("drc") {
            self.synthesize_and_check();
            return vec![CrossDomainEvent::GdsiiCellSelected {
                cell_name: self.selected_cell.clone(),
            }];
        }
        Vec::new()
    }
}
