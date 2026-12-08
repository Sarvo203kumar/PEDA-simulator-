//! Unified Multi-Domain Simulator State & Core Engine Bridge for Photon-EDA 3D.
//!
//! Coordinates:
//! - `UnifiedWorkbench` (CMOS DAC RTL co-sim, MZI optical Schur bridge, multiphysics, PDK DRC/LVS, QPU, Signoff G1-G8, Research R1-R9)
//! - `UltraSimEngine` (compiled IEEE 1800-2023 SystemVerilog PDES kernel, SVA engine, Accellera UCIS coverage)
//! - `ModeSolver2D` (2D TE eigenmode solver) & `HongOuMandelEngine` (quantum two-photon visibility)
//! - Dynamic 3D GDSII scene source & thermal hotspot state

use crate::ui::theme::ThemeMode;
use crate::worker::{
    ensure_functional_covergroups, execute_job_sync, sample_functional_covergroups,
    WorkerEnvelope, WorkerRequest, WorkerResponse,
};
use crate::workspace_paths;
use bevy::prelude::*;
use coverage::{PreSiliconSignoffReport, UcisDatabase};
use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_pdk::{PhotonicPdk, QpuMeshLayoutSynthesizer};
use diff_photonic_quantum::{ClementsMesh, HomResult, HongOuMandelEngine};
use diff_photonic_solvers::{Mode2D, ModeSolver2D};
use electro_photonic_bridge::TargetUnitaryPreset;
use frontend::{MixedElaborator, VerilogParser, VhdlParser};
use layout_sim::{Box2D, Layout, Orientation, PackedSpatialIndex, Transform as LayoutTransform};
use serde::Serialize;
use sim_core::netlist_engine::FlatNetId;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use sva::SvaDirectiveKind;
use ultra_sim::UltraSimEngine;
use unified_shell::UnifiedWorkbench;

const EMBEDDED_FIFO_SV: &str = include_str!("../../../fifo_controller.sv");
const EMBEDDED_TB_FIFO_SV: &str = include_str!("../../../tb_fifo_controller.sv");
const EMBEDDED_DAC_DRIVER_SV: &str =
    include_str!("../../../examples/photonic_qpu_with_cmos_driver/dac_driver_top.sv");
const EMBEDDED_VHDL_HEATER: &str = r#"-- Photonic Thermal Phase Shifter DAC Controller (IEEE 1076 VHDL-2008)
entity heater_dac_ctrl is
    generic (
        CHANNELS : integer := 4;
        DAC_WIDTH : integer := 16
    );
    port (
        clk : in std_logic;
        rst_n : in std_logic;
        phase_cmd : in std_logic_vector(15 downto 0);
        dac_out : out std_logic_vector(15 downto 0);
        ready_flag : out std_logic
    );
end entity heater_dac_ctrl;

architecture rtl of heater_dac_ctrl is
    signal reg_code : std_logic_vector(15 downto 0);
begin
    process(clk)
    begin
        reg_code <= phase_cmd;
    end process;
end architecture rtl;
"#;

const EMBEDDED_APB_SV: &str = r#"`timescale 1ns / 1ps

module apb_slave #(
    parameter int ADDR_WIDTH = 8,
    parameter int DATA_WIDTH = 32
) (
    input  logic                   pclk,
    input  logic                   presetn,
    input  logic                   psel,
    input  logic                   penable,
    input  logic                   pwrite,
    input  logic [ADDR_WIDTH-1:0]  paddr,
    input  logic [DATA_WIDTH-1:0]  pwdata,
    output logic [DATA_WIDTH-1:0]  prdata,
    output logic                   pready,
    output logic                   pslverr
);

    typedef enum logic [1:0] { IDLE = 2'b00, SETUP = 2'b01, ACCESS = 2'b10 } apb_state_t;
    apb_state_t apb_state, next_state;
    logic [DATA_WIDTH-1:0] reg_bank [0:15];
    logic wait_pending;

    always_comb begin
        next_state = apb_state;
        pready = 1'b0;
        case (apb_state)
            IDLE: begin
                if (psel && !penable) begin
                    next_state = SETUP;
                end
            end
            SETUP: begin
                if (psel && penable) begin
                    next_state = ACCESS;
                end else if (!psel) begin
                    next_state = IDLE;
                end
            end
            ACCESS: begin
                if (!wait_pending) begin
                    pready = 1'b1;
                    if (psel && !penable) begin
                        next_state = SETUP;
                    end else begin
                        next_state = IDLE;
                    end
                end
            end
            default: next_state = IDLE;
        endcase
    end

    always_ff @(posedge pclk or negedge presetn) begin
        if (!presetn) begin
            apb_state    <= IDLE;
            wait_pending <= 1'b0;
            prdata       <= 32'd0;
            pslverr      <= 1'b0;
        end else begin
            apb_state <= next_state;
            if (apb_state == SETUP && psel && penable) begin
                // Insert 1 wait state on upper register page paddr[4] == 1
                wait_pending <= paddr[4];
                pslverr      <= (paddr[7:6] != 2'b00);
            end else if (apb_state == ACCESS) begin
                if (wait_pending) begin
                    wait_pending <= 1'b0;
                end else begin
                    if (paddr[7:6] == 2'b00) begin
                        if (pwrite) begin
                            reg_bank[paddr[5:2]] <= pwdata;
                        end else begin
                            prdata <= reg_bank[paddr[5:2]];
                        end
                    end
                    pslverr <= 1'b0;
                end
            end else begin
                wait_pending <= 1'b0;
                pslverr      <= 1'b0;
            end
        end
    end

    property p_apb_penable_needs_psel;
        @(posedge pclk) disable iff (!presetn)
        penable |-> psel;
    endproperty
    assert_apb_penable_psel: assert property (p_apb_penable_needs_psel);

    property p_apb_setup_to_access;
        @(posedge pclk) disable iff (!presetn)
        psel && !penable |=> penable;
    endproperty
    assert_apb_setup_access: assert property (p_apb_setup_to_access);

endmodule
"#;

const EMBEDDED_TB_APB_SV: &str = r#"`timescale 1ns / 1ps

module tb_apb;
    logic        pclk;
    logic        presetn;
    logic        psel;
    logic        penable;
    logic        pwrite;
    logic [7:0]  paddr;
    logic [31:0] pwdata;
    logic [31:0] prdata;
    logic        pready;
    logic        pslverr;

    apb_slave #(
        .ADDR_WIDTH(8),
        .DATA_WIDTH(32)
    ) dut (
        .pclk(pclk),
        .presetn(presetn),
        .psel(psel),
        .penable(penable),
        .pwrite(pwrite),
        .paddr(paddr),
        .pwdata(pwdata),
        .prdata(prdata),
        .pready(pready),
        .pslverr(pslverr)
    );

    always #5 pclk = ~pclk;

    initial begin
        #5000;
        $display("[APB TB] Watchdog timeout reached.");
        $finish;
    end

    initial begin
        $display("[APB TB] Starting AMBA APB Pure-Electronics Verification...");
        pclk    = 0;
        presetn = 0;
        psel    = 0;
        penable = 0;
        pwrite  = 0;
        paddr   = 8'h00;
        pwdata  = 32'd0;

        #20;
        presetn = 1;
        $display("[APB TB] Reset released at %0t ps", $time);

        // 1. APB Write 0xDEAD_BEEF -> 0x00
        @(posedge pclk);
        psel    = 1;
        penable = 0;
        pwrite  = 1;
        paddr   = 8'h00;
        pwdata  = 32'hDEAD_BEEF;
        @(posedge pclk);
        penable = 1;
        @(posedge pclk);
        while (!pready) @(posedge pclk);
        psel    = 0;
        penable = 0;

        // 2. APB Write with wait-state 0xCAFE_1234 -> 0x10 (paddr[4]=1 triggers wait state)
        @(posedge pclk);
        psel    = 1;
        penable = 0;
        pwrite  = 1;
        paddr   = 8'h10;
        pwdata  = 32'hCAFE_1234;
        @(posedge pclk);
        penable = 1;
        @(posedge pclk);
        while (!pready) @(posedge pclk);
        psel    = 0;
        penable = 0;

        // 3. APB Read back from 0x10
        @(posedge pclk);
        psel    = 1;
        penable = 0;
        pwrite  = 0;
        paddr   = 8'h10;
        @(posedge pclk);
        penable = 1;
        @(posedge pclk);
        while (!pready) @(posedge pclk);
        psel    = 0;
        penable = 0;

        // 4. APB out-of-range error probe 0x80
        @(posedge pclk);
        psel    = 1;
        penable = 0;
        pwrite  = 1;
        paddr   = 8'h80;
        pwdata  = 32'hBAD0_0001;
        @(posedge pclk);
        penable = 1;
        @(posedge pclk);
        while (!pready) @(posedge pclk);
        psel    = 0;
        penable = 0;

        repeat(6) @(posedge pclk);
        $display("[APB TB] APB Verification Complete prdata=0x%08x at %0t ps", prdata, $time);
        $finish;
    end

endmodule
"#;
const FS_PER_PS: u64 = 1_000;
const FS_PER_NS: u64 = 1_000_000;
const MAX_TRACE_SAMPLES: usize = 50_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceTab {
    Composite3d,
    HdlWaveform,
    PhotonicQuantum,
    PhysicalPdk,
    ResearchSignoff,
}

impl WorkspaceTab {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Composite3d => "Composite 3D",
            Self::HdlWaveform => "HDL & Wave",
            Self::PhotonicQuantum => "Photonic QPU",
            Self::PhysicalPdk => "Physical PDK",
            Self::ResearchSignoff => "Research R1-R4, R6-R9",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomScopeTab {
    Waveform,
    FsmViewer,
    PhotonicPlots,
    RtlEditor,
    ResearchGates,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraPreset {
    Iso3D,
    Top2D,
    CrossSection,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveRadix {
    Hex,
    Dec,
    Bin,
}

impl WaveRadix {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Hex => "HEX",
            Self::Dec => "DEC",
            Self::Bin => "BIN",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GdsSceneSource {
    SynthesizedQft4Qpu,
    WorkspaceFile(String),
    DemoSoc,
}

impl GdsSceneSource {
    pub fn label(&self) -> String {
        match self {
            Self::SynthesizedQft4Qpu => "QFT-4 Clements QPU (Synthesized)".to_string(),
            Self::WorkspaceFile(p) => p.clone(),
            Self::DemoSoc => "CMOS+Photonic SoC (Procedural)".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GdsStats {
    pub top_cell: String,
    pub cell_count: usize,
    pub box_count: usize,
    pub polygon_count: usize,
    pub layer_count: usize,
    pub span_um: f64,
    pub truncated: bool,
    pub dropped_shapes: usize,
}

#[derive(Clone, Debug)]
pub struct TraceEntry {
    pub name: String,
    pub width: u32,
    pub is_analog: bool,
    pub analog_min: f64,
    pub analog_max: f64,
    pub analog_unit: &'static str,
    pub net_idx: Option<usize>,
    /// (time_ns, aval, bval) for 4-state digital waveforms (bounded ring buffer)
    pub samples: VecDeque<(f64, u64, u64)>,
    /// (time_ns, value) for continuous analog/optical telemetry (bounded ring buffer)
    pub analog_samples: VecDeque<(f64, f64)>,
}

impl TraceEntry {
    pub fn digital(name: String, width: u32, net_idx: Option<usize>) -> Self {
        Self {
            name,
            width,
            is_analog: false,
            analog_min: 0.0,
            analog_max: 1.0,
            analog_unit: "",
            net_idx,
            samples: VecDeque::new(),
            analog_samples: VecDeque::new(),
        }
    }

    pub fn analog(
        name: String,
        analog_min: f64,
        analog_max: f64,
        analog_unit: &'static str,
    ) -> Self {
        Self {
            name,
            width: 32,
            is_analog: true,
            analog_min,
            analog_max,
            analog_unit,
            net_idx: None,
            samples: VecDeque::new(),
            analog_samples: VecDeque::new(),
        }
    }

    pub fn push_digital(&mut self, t_ns: f64, aval: u64, bval: u64) {
        if let Some(last) = self.samples.back() {
            if last.1 == aval && last.2 == bval && (t_ns - last.0).abs() < 1e-9 {
                return;
            }
        }
        while self.samples.len() >= MAX_TRACE_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back((t_ns, aval, bval));
    }

    pub fn push_analog(&mut self, t_ns: f64, val: f64) {
        if let Some(last) = self.analog_samples.back() {
            if (last.1 - val).abs() < 1e-9 && (t_ns - last.0).abs() < 1e-9 {
                return;
            }
        }
        while self.analog_samples.len() >= MAX_TRACE_SAMPLES {
            self.analog_samples.pop_front();
        }
        self.analog_samples.push_back((t_ns, val));
    }

    pub fn format_at(&self, time_ns: f64, radix: WaveRadix) -> String {
        if self.is_analog {
            if self.analog_samples.is_empty() {
                return "--".to_string();
            }
            let pos = self.analog_samples.partition_point(|&(t, _)| t <= time_ns + 1e-6);
            return if pos > 0 {
                format!("{:.3} {}", self.analog_samples[pos - 1].1, self.analog_unit)
            } else {
                "--".to_string()
            };
        }

        if self.samples.is_empty() {
            return "--".to_string();
        }
        let pos = self.samples.partition_point(|&(t, _, _)| t <= time_ns + 1e-6);
        let idx = pos.saturating_sub(1);
        let (_, aval, bval) = self.samples[idx];
        Self::format_logic4(aval, bval, self.width, radix)
    }

    pub fn format_latest(&self, radix: WaveRadix) -> String {
        if self.is_analog {
            return self
                .analog_samples
                .back()
                .map(|(_, v)| format!("{v:.3} {}", self.analog_unit))
                .unwrap_or_else(|| "--".to_string());
        }
        self.samples
            .back()
            .map(|&(_, a, b)| Self::format_logic4(a, b, self.width, radix))
            .unwrap_or_else(|| "--".to_string())
    }

    pub fn format_logic4(aval: u64, bval: u64, width: u32, radix: WaveRadix) -> String {
        if width <= 1 {
            return match (aval & 1, bval & 1) {
                (0, 0) => "0".to_string(),
                (1, 0) => "1".to_string(),
                (1, 1) => "X".to_string(),
                _ => "Z".to_string(),
            };
        }
        let mask = if width >= 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        let a = aval & mask;
        let b = bval & mask;
        if b == mask && a == mask {
            return format!("{width}'hX");
        }
        if b == mask && a == 0 {
            return format!("{width}'hZ");
        }
        if b != 0 {
            return format!("0x{a:X}?");
        }
        match radix {
            WaveRadix::Hex => format!("0x{a:02X}"),
            WaveRadix::Dec => format!("{a}"),
            WaveRadix::Bin => format!("{a:0width$b}", width = (width.min(16)) as usize),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SvaEntry {
    pub name: String,
    pub kind: &'static str,
    pub pass_count: u64,
    pub fail_count: u64,
    pub vacuous_count: u64,
}

#[derive(Clone, Debug)]
pub struct CoverageEntry {
    pub label: &'static str,
    pub covered: usize,
    pub total: usize,
    pub percentage: f64,
}

#[derive(Clone, Debug)]
pub struct HierarchyNode {
    pub name: String,
    pub kind: HierarchyKind,
    pub children: Vec<HierarchyNode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HierarchyKind {
    Module,
    PhotonicsBlock,
    VerilogBlock,
    SvaGroup,
    Net(u32),
}

#[derive(Clone, Debug)]
pub struct LayerVis {
    pub layer_id: i16,
    pub datatype: i16,
    pub name: String,
    pub is_optical: bool,
    pub is_substrate: bool,
    pub visible: bool,
    pub color: [f32; 3],
    pub shape_count: usize,
}

/// Metadata for a pickable/movable 2D/3D layout component instance.
#[derive(Clone, Debug)]
pub struct SceneInstanceMeta {
    pub id: u32,
    pub parent_cell_idx: usize,
    pub inst_idx: usize,
    pub cell_name: String,
    pub world_bbox_dbu: Box2D,
    pub orientation: Orientation,
    pub dx_dbu: i64,
    pub dy_dbu: i64,
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

impl DiagnosticSeverity {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warning => "WARN",
            Self::Info => "INFO",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DiagnosticEntry {
    pub id: u32,
    pub domain: &'static str,
    pub severity: DiagnosticSeverity,
    pub layer_id: i16,
    pub rule: String,
    pub message: String,
    pub world_bbox_dbu: Box2D,
    pub sim_time_ps: u64,
    pub delta_cycle: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeatmapKind {
    None,
    Thermal,
    IrDrop,
    Voltage,
    AerialLitho,
    MetalDensity,
}

impl HeatmapKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::Thermal => "Temp (C)",
            Self::IrDrop => "IR Drop (V)",
            Self::Voltage => "Rail VDD (V)",
            Self::AerialLitho => "Aerial Litho",
            Self::MetalDensity => "Metal Fill",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtlSourceKind {
    SvDut,
    SvTestbench,
    DacDriverSv,
    VhdlCtrl,
}

impl RtlSourceKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::SvDut => "fifo_controller.sv",
            Self::SvTestbench => "tb_fifo_controller.sv",
            Self::DacDriverSv => "dac_driver_top.sv",
            Self::VhdlCtrl => "heater_dac_ctrl.vhd",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotonicSubTab {
    MziMode,
    FockQft,
    VqeQaoa,
    WignerGkpRhg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ViewMode {
    Stack3D,
    Layout2D,
    #[default]
    Split2d3d,
}

impl ViewMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Stack3D => "3D Stack",
            Self::Layout2D => "2D KLayout",
            Self::Split2d3d => "Split 2D|3D",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scene3dMode {
    #[default]
    Chip3D,
    DieStack3D,
    Quantum3D,
}

impl Scene3dMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Chip3D => "Chip 3D",
            Self::DieStack3D => "3D-IC Stack",
            Self::Quantum3D => "Quantum 3D",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TransformTool {
    #[default]
    Select,
    MoveXY,
    Ruler,
}

impl TransformTool {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::MoveXY => "Move XY",
            Self::Ruler => "Ruler DX/DY",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LayoutEditOp {
    pub parent_cell_idx: usize,
    pub inst_idx: usize,
    pub old_tf: LayoutTransform,
    pub new_tf: LayoutTransform,
}

#[derive(Clone, Debug)]
pub struct PhysicalFieldReport {
    pub layout_bbox_dbu: Box2D,
    pub grid_width: usize,
    pub grid_height: usize,
    pub peak_temp_c: f64,
    pub mean_temp_c: f64,
    pub peak_stress_mpa: f64,
    pub max_ir_drop_mv: f64,
    pub min_rail_v: f64,
    pub em_violations: usize,
    pub drc_rules_checked: usize,
    pub drc_violations: usize,
    pub lvs_matched: bool,
    pub lvs_mismatches: usize,
    pub lvs_extracted_mosfets: usize,
    pub pex_total_r_ohms: f64,
    pub pex_total_c_ff: f64,
    pub pex_max_rc_ps: f64,
    pub temp_grid: Vec<f64>,
    pub ir_drop_grid: Vec<f64>,
    pub voltage_grid: Vec<f64>,
    pub aerial_grid: Vec<f64>,
    pub metal_density_grid: Vec<f64>,
    pub optical_shape_count: usize,
    pub metal_shape_count: usize,
}

impl PhysicalFieldReport {
    pub fn active_grid(&self, kind: HeatmapKind) -> Option<(&[f64], &'static str)> {
        match kind {
            HeatmapKind::None => None,
            HeatmapKind::Thermal => Some((&self.temp_grid, "C")),
            HeatmapKind::IrDrop => Some((&self.ir_drop_grid, "V")),
            HeatmapKind::Voltage => Some((&self.voltage_grid, "V")),
            HeatmapKind::AerialLitho => Some((&self.aerial_grid, "a.u.")),
            HeatmapKind::MetalDensity => Some((&self.metal_density_grid, "frac")),
        }
    }
}

#[derive(Clone, Debug)]
pub struct QpuSuiteReport {
    pub preset_name: String,
    pub modes: usize,
    pub photons: usize,
    pub mode_limit_clamped: bool,
    pub fock_probs: Vec<(String, f64)>,
    pub total_shots: usize,
    pub vqe_min_energy_hartree: f64,
    pub vqe_exact_energy_hartree: f64,
    pub vqe_error_hartree: f64,
    pub vqe_trace: Vec<(usize, f64)>,
    pub qaoa_approx_ratio: f64,
    pub qaoa_max_cut: f64,
    pub qaoa_trace: Vec<(usize, f64)>,
    pub squeezing_db: f64,
    pub anti_squeezing_db: f64,
    pub wigner_grid_n: usize,
    pub wigner_grid: Vec<f64>,
    pub gkp_negativity_vol: f64,
    pub gkp_min_wigner: f64,
    pub gkp_syndrome_ok: bool,
    pub rhg_braid_winding: f64,
}

#[derive(Clone, Debug)]
pub struct UvmCrvReport {
    pub seed: u64,
    pub uvm_phases: Vec<String>,
    pub uvm_components: usize,
    pub crv_tier: String,
    pub dac_codes: Vec<u16>,
}

#[derive(Clone, Debug, Default)]
pub struct MixedLangReport {
    pub vhdl_entities: usize,
    pub sv_top: String,
    pub vhdl_sub: String,
    pub nodes: Vec<(String, String, &'static str)>,
    pub boundary_ports: Vec<(String, String, String, usize)>,
    pub parse_error: Option<String>,
}

#[derive(Resource)]
pub struct EdaState {
    pub workspace_root: PathBuf,
    pub manifest_path: PathBuf,
    pub project_title: String,
    pub manifest_label: String,
    pub workbench: UnifiedWorkbench,
    pub ultra_engine: Option<UltraSimEngine>,
    pub vcd_recording_enabled: bool,
    pub mode_2d: Option<Mode2D>,
    pub hom_result: HomResult,
    pub dac_codes: Vec<u16>,
    pub sim_time_ns: f64,
    pub delta_cycle: u32,
    pub playing: bool,
    pub rtl_code: String,
    pub tb_code: String,
    pub dac_driver_code: String,
    pub vhdl_code: String,
    pub rtl_file: String,
    pub active_source_kind: RtlSourceKind,
    pub mixed_lang_report: MixedLangReport,
    pub traces: Vec<TraceEntry>,
    pub sva_assertions: Vec<SvaEntry>,
    pub coverage_metrics: Vec<CoverageEntry>,
    pub functional_coverpoints: Vec<(String, usize, usize, f64)>,
    pub ucdb_merge_path: String,
    pub hierarchy_tree: Vec<HierarchyNode>,
    pub layer_visibility: Vec<LayerVis>,
    pub transcript: Vec<String>,
    pub cli_input: String,
    pub gds_source: GdsSceneSource,
    pub gds_reload_requested: bool,
    pub gds_stats: GdsStats,
    pub active_layout: Option<Layout>,
    pub active_spatial_index: PackedSpatialIndex,
    pub scene_instances: Vec<SceneInstanceMeta>,
    pub layout_xform_cx: f64,
    pub layout_xform_cy: f64,
    pub layout_xform_scale: f32,
    pub thermal_overlay_active: bool,
    pub thermal_dirty: bool,
    pub active_heatmap: HeatmapKind,
    pub heatmap_dirty: bool,
    pub selected_waveguide_width_um: f64,
    pub last_display_idx: usize,
    pub last_toggle_sum: u64,
    pub qpu_preset: String,
    pub qpu_squeezing_r: f64,
    pub qpu_gkp_delta: f64,
    pub qpu_report: Option<QpuSuiteReport>,
    pub uvm_crv_seed: u64,
    pub uvm_crv_report: Option<UvmCrvReport>,
    pub physical_report: Option<PhysicalFieldReport>,
    pub diagnostics: Vec<DiagnosticEntry>,
    pub selected_diagnostic: Option<usize>,
    pub signoff_report: Option<PreSiliconSignoffReport>,
    pub pending_worker_requests: Vec<WorkerRequest>,
    pub undo_stack: Vec<LayoutEditOp>,
    pub redo_stack: Vec<LayoutEditOp>,
    pub scene_rebuild_needed: bool,
    pub requested_scene_3d: Option<Scene3dMode>,
    pub flow_phase: f32,
    pub electronics_only: bool,
    pub hdl_preset_label: String,
    pub custom_dut_path: String,
    pub custom_tb_path: String,
    pub fsm_history: VecDeque<(f64, String, String, String)>,
    pub fsm_last_states: HashMap<String, String>,
}

impl Default for EdaState {
    fn default() -> Self {
        Self::from_cli_args(None, None, None, None, false)
    }
}

impl EdaState {
    pub fn from_cli_options(manifest_arg: Option<&str>, layout_arg: Option<&str>) -> Self {
        Self::from_cli_args(manifest_arg, layout_arg, None, None, false)
    }

    pub fn from_cli_args(
        manifest_arg: Option<&str>,
        layout_arg: Option<&str>,
        hdl_arg: Option<&str>,
        tb_arg: Option<&str>,
        apb_mode: bool,
    ) -> Self {
        let workspace_root = workspace_paths::resolve_workspace_root();
        let manifest_rel = manifest_arg.unwrap_or("examples/photonic_qpu_with_cmos_driver/photon_eda.toml");
        let manifest_path = workspace_paths::resolve_input_path(&workspace_root, manifest_rel);
        let mut boot_warnings = Vec::new();
        let mut workbench = match UnifiedWorkbench::from_manifest(&manifest_path) {
            Ok(wb) => wb,
            Err(err) => {
                boot_warnings.push(format!(
                    "[WARN] Manifest '{}' failed to load ({err}); using default workbench.",
                    manifest_path.display()
                ));
                UnifiedWorkbench::new_default()
            }
        };
        workbench.execute_command("set_dac 0 12800");
        workbench.execute_command("set_dac 1 6400");
        workbench.execute_command("step");

        let dac_codes = read_dac_codes(&workbench);
        let hom_result = compute_hom_from_workbench(&workbench);
        let mode_2d = solve_te_mode(0.45);

        let dut_path = workspace_paths::resolve_input_path(&workspace_root, "fifo_controller.sv");
        let tb_path = workspace_paths::resolve_input_path(&workspace_root, "tb_fifo_controller.sv");
        let dut_src = fs::read_to_string(&dut_path)
            .unwrap_or_else(|_| EMBEDDED_FIFO_SV.to_string());
        let tb_src = fs::read_to_string(&tb_path)
            .unwrap_or_else(|_| EMBEDDED_TB_FIFO_SV.to_string());

        let gds_source = if let Some(layout_path) = layout_arg {
            GdsSceneSource::WorkspaceFile(layout_path.to_string())
        } else {
            GdsSceneSource::SynthesizedQft4Qpu
        };

        let mut transcript = vec![
            format!(
                "Photon-EDA 3D Unified Electro-Photonic & HDL Workbench initialized (root: {}).",
                workspace_root.display()
            ),
            "Engines wired: UltraSim PDES, SVA, Accellera UCDB, ElectroPhotonicBridge, ModeSolver2D, HOM Quantum, Photonic PDK."
                .to_string(),
        ];
        transcript.extend(boot_warnings);

        let mut state = Self {
            workspace_root,
            manifest_path,
            project_title: workbench.project.project.name.clone(),
            manifest_label: format!(
                "{} | {:?}",
                workbench.project.photonic.pdk,
                workbench.project.bridge.coupling_mode
            ),
            workbench,
            ultra_engine: None,
            vcd_recording_enabled: false,
            mode_2d,
            hom_result,
            dac_codes,
            sim_time_ns: 0.0,
            delta_cycle: 0,
            playing: false,
            rtl_code: dut_src,
            tb_code: tb_src,
            dac_driver_code: EMBEDDED_DAC_DRIVER_SV.to_string(),
            vhdl_code: EMBEDDED_VHDL_HEATER.to_string(),
            rtl_file: "fifo_controller.sv".into(),
            active_source_kind: RtlSourceKind::SvDut,
            mixed_lang_report: MixedLangReport::default(),
            traces: Vec::new(),
            sva_assertions: Vec::new(),
            coverage_metrics: Vec::new(),
            functional_coverpoints: Vec::new(),
            ucdb_merge_path: "work/photon_eda_3d.ucdb.json".to_string(),
            hierarchy_tree: Vec::new(),
            layer_visibility: Vec::new(),
            transcript,
            cli_input: String::new(),
            gds_source,
            gds_reload_requested: layout_arg.is_some(),
            gds_stats: GdsStats::default(),
            active_layout: None,
            active_spatial_index: PackedSpatialIndex::new(),
            scene_instances: Vec::new(),
            layout_xform_cx: 0.0,
            layout_xform_cy: 0.0,
            layout_xform_scale: 1e-4,
            thermal_overlay_active: false,
            thermal_dirty: false,
            active_heatmap: HeatmapKind::None,
            heatmap_dirty: false,
            selected_waveguide_width_um: 0.45,
            last_display_idx: 0,
            last_toggle_sum: 0,
            qpu_preset: "qft4".to_string(),
            qpu_squeezing_r: 0.65,
            qpu_gkp_delta: 0.22,
            qpu_report: None,
            uvm_crv_seed: 0x2026_0512,
            uvm_crv_report: None,
            physical_report: None,
            diagnostics: Vec::new(),
            selected_diagnostic: None,
            signoff_report: None,
            pending_worker_requests: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            scene_rebuild_needed: false,
            requested_scene_3d: None,
            flow_phase: 0.0,
            electronics_only: false,
            hdl_preset_label: "Electro-Photonic: FIFO + QPU".to_string(),
            custom_dut_path: "fifo_controller.sv".to_string(),
            custom_tb_path: "tb_fifo_controller.sv".to_string(),
            fsm_history: VecDeque::new(),
            fsm_last_states: HashMap::new(),
        };

        if apb_mode {
            state.load_apb_preset();
        } else if let Some(hdl_path) = hdl_arg {
            state.load_hdl_paths(hdl_path, tb_arg);
        } else {
            state.compile_current_rtl(false);
            state.elaborate_mixed_lang();
            state.run_ns(120);
        }
        state
    }
}

impl EdaState {
    pub fn compile_current_rtl(&mut self, verbose: bool) {
        if self.active_source_kind == RtlSourceKind::VhdlCtrl {
            self.elaborate_mixed_lang();
            if let Some(ref err) = self.mixed_lang_report.parse_error {
                self.push_log(format!("[vhdl ERROR] {err}"));
            } else if verbose {
                self.push_log(format!(
                    "[vhdl] Parsed {} entity ({} mixed nodes, {} cross-language ports).",
                    self.mixed_lang_report.vhdl_sub,
                    self.mixed_lang_report.nodes.len(),
                    self.mixed_lang_report.boundary_ports.len()
                ));
            }
            return;
        }
        self.fsm_history.clear();
        self.fsm_last_states.clear();

        let has_inline_tb = self.rtl_code.contains("initial ")
            || self.rtl_code.contains("initial\n")
            || self.rtl_code.contains("initial\r")
            || self.rtl_code.contains("always #")
            || self.rtl_code.contains("module tb_");
        let dut_name = if self.rtl_file.trim().is_empty() {
            "dut.sv"
        } else {
            self.rtl_file.as_str()
        };

        let compiled = match self.active_source_kind {
            RtlSourceKind::DacDriverSv => UltraSimEngine::from_sources(
                &[("dac_driver_top.sv", self.dac_driver_code.as_str())],
                &[],
                None,
            ),
            RtlSourceKind::SvTestbench => UltraSimEngine::from_sources(
                &[
                    (dut_name, self.rtl_code.as_str()),
                    ("tb_dut.sv", self.tb_code.as_str()),
                ],
                &[],
                None,
            ),
            RtlSourceKind::SvDut => {
                if !has_inline_tb && !self.tb_code.trim().is_empty() {
                    UltraSimEngine::from_sources(
                        &[
                            (dut_name, self.rtl_code.as_str()),
                            ("tb_dut.sv", self.tb_code.as_str()),
                        ],
                        &[],
                        None,
                    )
                } else {
                    UltraSimEngine::from_sources(
                        &[(dut_name, self.rtl_code.as_str())],
                        &[],
                        None,
                    )
                }
            }
            RtlSourceKind::VhdlCtrl => unreachable!(),
        };

        match compiled {
            Ok(mut engine) => {
                if self.vcd_recording_enabled {
                    engine.enable_vcd_capture("work/photon_eda_3d.vcd");
                }
                self.attach_ultra_engine(engine);
                if verbose {
                    self.push_log(format!(
                        "[vlog] Compiled '{}' cleanly ({} live nets).",
                        self.rtl_file,
                        self.traces.iter().filter(|t| t.net_idx.is_some()).count()
                    ));
                }
            }
            Err(err) => {
                self.push_log(format!("[ERROR] UltraSim compilation failed: {err}"));
            }
        }
    }

    fn attach_ultra_engine(&mut self, engine: UltraSimEngine) {
        self.sim_time_ns = 0.0;
        self.delta_cycle = 0;
        self.last_display_idx = 0;
        self.last_toggle_sum = 0;
        self.traces.clear();
        self.hierarchy_tree.clear();

        let top = engine.system.top_module.clone();

        // Build unified hierarchy tree (HDL + Photonic + Physical)
        let mut hdl_children = Vec::new();
        let mut net_nodes_dut = Vec::new();
        let mut net_nodes_tb = Vec::new();

        let mut indexed: Vec<(usize, String, u32)> = engine
            .id_to_name
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.clone(), engine.net_widths[i]))
            .collect();
        indexed.sort_by_key(|(_, n, _)| (if n.contains(".dut.") { 0 } else { 1 }, n.clone()));

        for (net_idx, full_name, width) in &indexed {
            let short = full_name
                .strip_prefix(&format!("{top}."))
                .unwrap_or(full_name.as_str());
            let disp = if *width > 1 {
                format!("{short}[{}:0]", width - 1)
            } else {
                short.to_string()
            };
            self.traces
                .push(TraceEntry::digital(disp.clone(), *width, Some(*net_idx)));

            let node = HierarchyNode {
                name: disp,
                kind: HierarchyKind::Net(*width),
                children: vec![],
            };
            if full_name.contains(".dut.") {
                net_nodes_dut.push(node);
            } else {
                net_nodes_tb.push(node);
            }
        }

        if !net_nodes_dut.is_empty() {
            hdl_children.push(HierarchyNode {
                name: format!("dut ({top})"),
                kind: HierarchyKind::VerilogBlock,
                children: net_nodes_dut,
            });
        }
        hdl_children.extend(net_nodes_tb);

        self.hierarchy_tree.push(HierarchyNode {
            name: format!("{top} (UltraSim RTL)"),
            kind: HierarchyKind::Module,
            children: hdl_children,
        });

        let sva_nodes: Vec<HierarchyNode> = engine
            .sva_engine
            .get_stats()
            .into_iter()
            .map(|(name, _, _)| HierarchyNode {
                name,
                kind: HierarchyKind::SvaGroup,
                children: vec![],
            })
            .collect();
        if !sva_nodes.is_empty() {
            self.hierarchy_tree.push(HierarchyNode {
                name: format!("SVA Checker ({})", sva_nodes.len()),
                kind: HierarchyKind::SvaGroup,
                children: sva_nodes,
            });
        }

        if !engine.ucdb.fsm_db.fsms.is_empty() {
            let fsm_nodes: Vec<HierarchyNode> = engine
                .ucdb
                .fsm_db
                .fsms
                .values()
                .map(|f| HierarchyNode {
                    name: format!(
                        "{} [{}]",
                        f.name,
                        f.current_state.as_deref().unwrap_or("--")
                    ),
                    kind: HierarchyKind::VerilogBlock,
                    children: vec![],
                })
                .collect();
            self.hierarchy_tree.push(HierarchyNode {
                name: format!("FSM Controllers ({})", fsm_nodes.len()),
                kind: HierarchyKind::Module,
                children: fsm_nodes,
            });
        }

        if !self.electronics_only {
            self.hierarchy_tree.push(HierarchyNode {
                name: "photonic_qpu_2x2 (MZI Schur + Clements)".into(),
                kind: HierarchyKind::PhotonicsBlock,
                children: vec![
                    HierarchyNode {
                        name: "dac_heater_ch0 (TiN)".into(),
                        kind: HierarchyKind::PhotonicsBlock,
                        children: vec![],
                    },
                    HierarchyNode {
                        name: "dac_heater_ch1 (TiN)".into(),
                        kind: HierarchyKind::PhotonicsBlock,
                        children: vec![],
                    },
                    HierarchyNode {
                        name: "snspd_det_0 / det_1".into(),
                        kind: HierarchyKind::PhotonicsBlock,
                        children: vec![],
                    },
                ],
            });

            // Coupled Mixed-Signal & Optical Traces (voltage bounded to PDK Vref)
            let v_ref = self.workbench.bridge.default_v_ref.max(2.0);
            self.traces
                .push(TraceEntry::analog("v(dac_analog_out)".into(), 0.0, v_ref, "V"));
            self.traces
                .push(TraceEntry::analog("i(vdd_core_current)".into(), 0.0, 200.0, "mA"));
            self.traces
                .push(TraceEntry::analog("opt(mzi_bar_T)".into(), 0.0, 1.0, ""));
        }

        self.ultra_engine = Some(engine);
        if !self.electronics_only {
            self.sync_photonic_with_engine();
        }
        self.sample_engine_state();
        self.sync_sva_and_coverage();
    }

    fn sync_photonic_with_engine(&mut self) {
        if self.electronics_only {
            return;
        }
        let time_fs = self
            .ultra_engine
            .as_ref()
            .map(|e| e.sim_time_ps * FS_PER_PS)
            .unwrap_or((self.sim_time_ns * FS_PER_NS as f64) as u64);
        let top = self.workbench.project.hdl.top_module.clone();
        let num_heaters = self.workbench.bridge.num_heaters.max(2);
        if self.dac_codes.len() < num_heaters {
            self.dac_codes.resize(num_heaters, 0);
        }

        // Pull live HDL DAC registers from active UltraSimEngine when present (else use interactive sliders)
        if let Some(ref engine) = self.ultra_engine {
            let dut_top = engine.system.top_module.clone();
            for ch in 0..num_heaters {
                let q1 = format!("{top}.heater_dac_{ch}");
                let q2 = format!("{dut_top}.heater_dac_{ch}");
                let q3 = format!("dut.heater_dac_{ch}");
                if let Some((_, v, _)) = engine
                    .read_signal(&q1)
                    .or_else(|| engine.read_signal(&q2))
                    .or_else(|| engine.read_signal(&q3))
                {
                    if v.bval == 0 {
                        self.dac_codes[ch] = (v.aval & 0xFFFF) as u16;
                    }
                }
            }
        }

        let mut hdl_regs = self.workbench.hdl_panel.registers.clone();
        for (ch, &code) in self.dac_codes.iter().enumerate() {
            let reg_val = sim_core::logic4::Logic4Val::from_u64(code as u64);
            let net = format!("{top}.heater_dac_{ch}");
            hdl_regs.insert(net.clone(), reg_val);
            self.workbench.hdl_panel.registers.insert(net, reg_val);
        }
        self.workbench.hdl_panel.current_time_fs = time_fs;

        let wl_m = self.workbench.project.photonic.target_wavelength_nm * 1e-9;
        let mut input_fock = vec![0usize; self.workbench.bridge.num_modes.max(2)];
        input_fock[0] = 1;
        if input_fock.len() > 1 {
            input_fock[1] = 1;
        }

        if let Some(out) = self.workbench.bridge.step_co_sim(
            time_fs,
            &hdl_regs,
            wl_m,
            &input_fock,
            0.5,
            true,
        ) {
            self.workbench.trace_recorder.record_step(&hdl_regs, &out);
            self.workbench.hdl_panel.trace_history =
                self.workbench.trace_recorder.samples.iter().cloned().collect();
            self.workbench.photonic_panel.update_from_cosim(&out);
            for (det_net, val) in &out.detector_digital_outputs {
                self.workbench.hdl_panel.set_register(det_net, *val);
                if let Some(ref mut engine) = self.ultra_engine {
                    let _ = engine.set_signal(det_net, *val);
                    if let Some(short) = det_net.rsplit('.').next() {
                        let _ = engine.set_signal(short, *val);
                    }
                }
            }
        }
    }

    fn sample_engine_state(&mut self) {
        let Some(ref engine) = self.ultra_engine else {
            return;
        };
        let t_ns = (engine.sim_time_ps * FS_PER_PS) as f64 / FS_PER_NS as f64;
        self.sim_time_ns = t_ns;
        self.delta_cycle = engine.total_delta_cycles as u32;

        let toggle_sum: u64 = engine.toggle_counts.iter().sum();
        let delta_toggles = toggle_sum.saturating_sub(self.last_toggle_sum);
        self.last_toggle_sum = toggle_sum;

        let valid_hi = engine
            .read_signal("dut.valid")
            .map(|(_, v, _)| v.bval == 0 && (v.aval & 1) == 1)
            .unwrap_or(false);
        let ready_hi = engine
            .read_signal("dut.ready")
            .map(|(_, v, _)| v.bval == 0 && (v.aval & 1) == 1)
            .unwrap_or(false);

        let (v0, _) = self.current_voltages();
        let r_ohm = self.workbench.bridge.default_resistance_ohm.max(1e-3);
        let heater_ma: f64 = self
            .workbench
            .photonic_panel
            .last_snapshot
            .as_ref()
            .map(|s| {
                s.heater_voltages_v
                    .iter()
                    .filter(|v| v.is_finite())
                    .map(|v| (v / r_ohm) * 1000.0)
                    .sum()
            })
            .unwrap_or(0.0);
        let dyn_ma = (if valid_hi { 42.0 } else { 14.0 })
            + (if ready_hi { 8.0 } else { 0.0 })
            + heater_ma
            + (delta_toggles as f64 * 2.4).min(68.0);
        let bar_t = self.current_bar_transmission();

        let mut net_reads = Vec::with_capacity(self.traces.len());
        for trace in &self.traces {
            if let Some(net_idx) = trace.net_idx {
                let val = engine.netlist.read_net(FlatNetId(net_idx as u32));
                net_reads.push(Some((val.aval, val.bval)));
            } else {
                net_reads.push(None);
            }
        }

        for (trace, read) in self.traces.iter_mut().zip(net_reads) {
            if let Some((aval, bval)) = read {
                trace.push_digital(t_ns, aval, bval);
            } else if trace.is_analog {
                let val = if trace.name.contains("dac") {
                    v0
                } else if trace.name.contains("vdd") {
                    dyn_ma
                } else {
                    bar_t
                };
                trace.push_analog(t_ns, val);
            }
        }

        for (fsm_name, fsm) in &engine.ucdb.fsm_db.fsms {
            if let Some(ref cur) = fsm.current_state {
                let changed = self
                    .fsm_last_states
                    .get(fsm_name)
                    .map(|prev| prev != cur)
                    .unwrap_or(true);
                if changed {
                    let prev_state = self
                        .fsm_last_states
                        .get(fsm_name)
                        .cloned()
                        .unwrap_or_else(|| "RESET".to_string());
                    if self.fsm_history.len() >= 500 {
                        self.fsm_history.pop_front();
                    }
                    self.fsm_history
                        .push_back((t_ns, fsm_name.clone(), prev_state, cur.clone()));
                    self.fsm_last_states.insert(fsm_name.clone(), cur.clone());
                }
            }
        }
    }

    fn sync_sva_and_coverage(&mut self) {
        let bar_t = self.current_bar_transmission();
        let dac0 = self.dac_codes.first().copied().unwrap_or(0);
        let dac1 = self.dac_codes.get(1).copied().unwrap_or(0);
        let activity = self.delta_cycle as u64;

        let Some(ref mut engine) = self.ultra_engine else {
            return;
        };

        sample_functional_covergroups(&mut engine.ucdb, dac0, dac1, bar_t, activity);

        self.sva_assertions = engine
            .sva_engine
            .get_stats()
            .into_iter()
            .map(|(name, kind, st)| SvaEntry {
                name,
                kind: match kind {
                    SvaDirectiveKind::Assert => "ASSERT",
                    SvaDirectiveKind::Cover => "COVER",
                    SvaDirectiveKind::Assume => "ASSUME",
                },
                pass_count: st.passes,
                fail_count: st.failures,
                vacuous_count: st.vacuous_passes,
            })
            .collect();

        let summary = engine.summary();
        let (l_cov, l_tot, l_pct) = engine.ucdb.line_coverage_summary();
        let (b_cov, b_tot, b_pct) = engine.ucdb.branch_coverage_summary();
        let (t_cov, t_tot, t_pct) = engine.ucdb.toggle_coverage_summary();
        let (fs_cov, fs_tot, fs_pct) = engine.ucdb.fsm_state_summary();
        let (ft_cov, ft_tot, ft_pct) = engine.ucdb.fsm_trans_summary();
        let (fn_cov, fn_tot, fn_pct) = engine.ucdb.functional_coverage_summary();
        let mut fn_breakdown = Vec::new();
        for cg in engine.ucdb.covergroups.values() {
            for (cp_name, cp) in &cg.coverpoints {
                fn_breakdown.push((
                    format!("{}.{}", cg.name, cp_name),
                    cp.covered_bins(),
                    cp.total_countable_bins(),
                    cp.coverage_percentage(),
                ));
            }
            for (cr_name, cr) in &cg.crosses {
                fn_breakdown.push((
                    format!("{}.{}", cg.name, cr_name),
                    cr.covered_bins(),
                    cr.total_bins(),
                    cr.coverage_percentage(),
                ));
            }
        }
        self.functional_coverpoints = fn_breakdown;

        let sva_tot = summary.sva_assertions_total;
        let sva_pass = summary.sva_assertions_passed;
        let sva_pct = if sva_tot == 0 {
            100.0
        } else {
            sva_pass as f64 / sva_tot as f64 * 100.0
        };

        self.coverage_metrics = vec![
            CoverageEntry {
                label: "Line Coverage",
                covered: l_cov,
                total: l_tot,
                percentage: l_pct,
            },
            CoverageEntry {
                label: "Branch Coverage",
                covered: b_cov,
                total: b_tot,
                percentage: b_pct,
            },
            CoverageEntry {
                label: "Toggle Coverage",
                covered: t_cov,
                total: t_tot,
                percentage: t_pct,
            },
            CoverageEntry {
                label: "FSM State Coverage",
                covered: fs_cov,
                total: fs_tot,
                percentage: fs_pct,
            },
            CoverageEntry {
                label: "FSM Transitions",
                covered: ft_cov,
                total: ft_tot,
                percentage: ft_pct,
            },
            CoverageEntry {
                label: "Functional Covergroups",
                covered: fn_cov,
                total: fn_tot,
                percentage: fn_pct,
            },
            CoverageEntry {
                label: "SVA Assertions",
                covered: sva_pass,
                total: sva_tot,
                percentage: sva_pct,
            },
        ];
    }

    pub fn step_delta(&mut self) {
        if let Some(ref mut engine) = self.ultra_engine {
            if !engine.finished {
                let target_ps = engine.sim_time_ps + 5_000;
                let _ = engine.run_until(target_ps);
            }
        }
        self.sync_photonic_with_engine();
        self.sample_engine_state();
        self.sync_sva_and_coverage();
        self.refresh_photonic_derived();
    }

    pub fn run_until_finish(&mut self) {
        self.run_ns(10_000);
    }

    pub fn run_ns(&mut self, ns: u64) {
        let steps = ns.clamp(1, 50_000);
        let mut hit_finish = false;
        let mut err_msg: Option<String> = None;

        for _ in 0..steps {
            let step_res = {
                let Some(ref mut engine) = self.ultra_engine else {
                    break;
                };
                if engine.finished {
                    hit_finish = true;
                    break;
                }
                let next_ps = engine.sim_time_ps + 1_000;
                match engine.run_until(next_ps) {
                    Ok(_) => Ok(engine.finished),
                    Err(e) => Err(format!("{e:?}")),
                }
            };
            match step_res {
                Ok(finished) => {
                    self.sync_photonic_with_engine();
                    self.sample_engine_state();
                    if finished {
                        hit_finish = true;
                        break;
                    }
                }
                Err(e) => {
                    err_msg = Some(e);
                    break;
                }
            }
        }

        if let Some(e) = err_msg {
            self.push_log(format!("[ERROR] UltraSim error: {e}"));
        }

        self.sync_sva_and_coverage();
        if let Some(ref engine) = self.ultra_engine {
            let new_logs: Vec<String> = engine
                .display_logs
                .iter()
                .skip(self.last_display_idx)
                .cloned()
                .collect();
            self.last_display_idx = engine.display_logs.len();
            for line in new_logs {
                self.push_log(format!("[DUT] {line}"));
            }
        }

        self.refresh_photonic_derived();

        if hit_finish {
            self.playing = false;
            self.push_log(format!(
                "[UltraSim] $finish reached at {:.2} ns.",
                self.sim_time_ns
            ));
        } else {
            if ns > 50_000 {
                self.push_log("[WARN] Single run capped at 50,000 ns batch limit.");
            }
            self.push_log(format!(
                "[run {steps}ns] Advanced to {:.2} ns (delta {}).",
                self.sim_time_ns, self.delta_cycle
            ));
        }
    }

    pub fn restart(&mut self) {
        self.playing = false;
        let _ = self.workbench.execute_command("reset");
        self.compile_current_rtl(false);
        self.refresh_photonic_derived();
        self.push_log(format!("[reset] Restarted unified simulation at {:.2} ns.", self.sim_time_ns));
    }

    pub fn set_dac_code(&mut self, channel: usize, code: u16) {
        if channel >= self.dac_codes.len() {
            self.dac_codes.resize(channel + 1, 0);
        }
        self.dac_codes[channel] = code;
        let out = self
            .workbench
            .execute_command(&format!("set_dac {channel} {code}"));
        if let Some(ref mut engine) = self.ultra_engine {
            let val = sim_core::logic4::Logic4Val::from_u64(code as u64);
            let top = self.workbench.project.hdl.top_module.clone();
            let _ = engine.set_signal(&format!("{top}.heater_dac_{channel}"), val);
            let _ = engine.set_signal(&format!("heater_dac_{channel}"), val);
        }
        self.sync_photonic_with_engine();
        self.sample_engine_state();
        self.refresh_photonic_derived();
        if !out.is_empty() {
            self.push_log(out);
        }
    }

    pub fn toggle_thermal(&mut self) {
        self.thermal_overlay_active = !self.thermal_overlay_active;
        let cmd = if self.thermal_overlay_active {
            "thermal on"
        } else {
            "thermal off"
        };
        let out = self.workbench.execute_command(cmd);
        self.thermal_dirty = true;
        if self.thermal_overlay_active {
            if self.active_heatmap == HeatmapKind::None {
                self.active_heatmap = HeatmapKind::Thermal;
            }
            if self.physical_report.is_none() && self.active_layout.is_some() {
                self.queue_physical_analysis();
            }
        } else if self.active_heatmap == HeatmapKind::Thermal {
            self.active_heatmap = HeatmapKind::None;
        }
        self.heatmap_dirty = true;
        self.refresh_photonic_derived();
        self.push_log(out);
    }

    pub fn run_closed_loop(&mut self) {
        let out = self.workbench.execute_command("verify_closed_loop");
        self.dac_codes = read_dac_codes(&self.workbench);
        self.thermal_dirty = true;
        self.refresh_photonic_derived();
        self.push_log(out);
    }

    pub fn run_qft4_qpu(&mut self) {
        let out = self.workbench.execute_command("verify_qpu qft4");
        self.gds_source = GdsSceneSource::SynthesizedQft4Qpu;
        self.gds_reload_requested = true;
        self.thermal_dirty = true;
        self.refresh_photonic_derived();
        self.push_log(out);
        let req = WorkerRequest::VerifyQpuSuite {
            preset: self.qpu_preset.clone(),
            num_modes: 4,
            vqe_steps: 12,
            qaoa_layers: 2,
            squeezing_r: self.qpu_squeezing_r,
            gkp_delta: self.qpu_gkp_delta,
        };
        if let Ok(WorkerResponse::QpuSuiteReady { report, log }) =
            execute_job_sync(req, &AtomicBool::new(false))
        {
            self.qpu_report = Some(report);
            self.push_log(log);
        }
    }

    pub fn run_drc(&mut self) {
        if self.active_layout.is_some() {
            self.queue_physical_analysis();
            self.flush_pending_workers_sync();
        } else {
            let out = self.workbench.execute_command("drc");
            self.push_log(out);
        }
    }

    pub fn run_signoff(&mut self) {
        let _ = self.workbench.execute_command("signoff");
        self.queue_signoff();
        self.flush_pending_workers_sync();
        self.refresh_photonic_derived();
    }

    pub fn run_research(&mut self, target: &str) {
        let out = self.workbench.execute_command(&format!("research {target}"));
        self.push_log(out);
    }

    pub fn recompute_te_mode(&mut self) {
        let w = self.selected_waveguide_width_um.clamp(0.25, 1.20);
        self.mode_2d = solve_te_mode(w);
        self.workbench.photonic_panel.set_mode_profile_tab();
        if let Some(ref m) = self.mode_2d {
            self.push_log(format!(
                "[ModeSolver2D] w={w:.3} um -> n_eff={:.5}, n_g={:.4}, Gamma={:.1}%",
                m.effective_index,
                m.group_index,
                m.confinement_factor * 100.0
            ));
        }
    }

    pub fn queue_mode_2d(&mut self) {
        self.pending_worker_requests
            .push(WorkerRequest::SolveMode2D {
                width_um: self.selected_waveguide_width_um,
                wavelength_nm: self.workbench.project.photonic.target_wavelength_nm,
            });
    }

    pub fn queue_closed_loop(&mut self) {
        self.pending_worker_requests
            .push(WorkerRequest::VerifyClosedLoop {
                manifest_path: self.manifest_path.clone(),
                current_dac_codes: self.dac_codes.clone(),
            });
    }

    pub fn queue_qpu_suite(&mut self, vqe_steps: usize, qaoa_layers: usize) {
        self.pending_worker_requests
            .push(WorkerRequest::VerifyQpuSuite {
                preset: self.qpu_preset.clone(),
                num_modes: self.workbench.bridge.num_modes.clamp(2, 6),
                vqe_steps,
                qaoa_layers,
                squeezing_r: self.qpu_squeezing_r,
                gkp_delta: self.qpu_gkp_delta,
            });
    }

    pub fn queue_physical_analysis(&mut self) {
        self.pending_worker_requests
            .push(WorkerRequest::RunPhysicalAnalysis {
                layout: self.active_layout.clone(),
                pdk: self.active_pdk(),
                dac_codes: self.dac_codes.clone(),
                resistance_ohm: self.workbench.bridge.default_resistance_ohm,
                sim_time_ps: (self.sim_time_ns * 1000.0) as u64,
                delta_cycle: self.delta_cycle,
            });
    }

    pub fn queue_uvm_and_crv(&mut self) {
        let num_channels = self.dac_codes.len().max(self.workbench.bridge.num_heaters).max(2);
        self.pending_worker_requests
            .push(WorkerRequest::RunUvmAndCrv {
                seed: self.uvm_crv_seed,
                num_channels,
            });
        self.uvm_crv_seed = self.uvm_crv_seed.wrapping_add(1);
    }

    pub fn queue_signoff(&mut self) {
        let ucdb = self
            .ultra_engine
            .as_ref()
            .map(|e| e.ucdb.clone())
            .unwrap_or_else(|| {
                let mut u = UcisDatabase::new(&self.project_title, 1);
                ensure_functional_covergroups(&mut u);
                u
            });
        let (drc_viol, lvs_mis) = self
            .physical_report
            .as_ref()
            .map(|p| (p.drc_violations, p.lvs_mismatches))
            .unwrap_or((0, 0));
        self.pending_worker_requests
            .push(WorkerRequest::RunSignoffG1G8 {
                ucdb,
                drc_violations: drc_viol,
                lvs_mismatches: lvs_mis,
            });
    }

    pub fn queue_research(&mut self, target: &str) {
        self.pending_worker_requests
            .push(WorkerRequest::RunResearchTrack {
                manifest_path: self.manifest_path.clone(),
                target: target.to_string(),
            });
    }

    /// Synchronously drains pending worker requests (used by headless CLI & unit tests).
    pub fn flush_pending_workers_sync(&mut self) {
        let pending: Vec<WorkerRequest> = self.pending_worker_requests.drain(..).collect();
        let cancel = AtomicBool::new(false);
        for (idx, req) in pending.into_iter().enumerate() {
            let label = req.label();
            let result = execute_job_sync(req, &cancel);
            self.apply_worker_envelope(
                WorkerEnvelope {
                    job_id: idx as u64 + 1,
                    label,
                    elapsed_ms: 0,
                    result,
                },
                None,
            );
        }
    }

    pub fn apply_worker_envelope(
        &mut self,
        env: WorkerEnvelope,
        _ui_state: Option<&mut UiState>,
    ) {
        match env.result {
            Err(err) => {
                self.push_log(format!("[Worker #{} WARN] {}: {}", env.job_id, env.label, err));
            }
            Ok(resp) => match resp {
                WorkerResponse::Mode2DReady {
                    width_um,
                    wavelength_nm: _,
                    mode,
                } => {
                    self.selected_waveguide_width_um = width_um;
                    self.mode_2d = mode.clone();
                    self.workbench.photonic_panel.set_mode_profile_tab();
                    if let Some(m) = mode {
                        self.push_log(format!(
                            "[ModeSolver2D {}ms] w={width_um:.3} um -> n_eff={:.5}, n_g={:.4}, Gamma={:.1}%",
                            env.elapsed_ms,
                            m.effective_index,
                            m.group_index,
                            m.confinement_factor * 100.0
                        ));
                    }
                }
                WorkerResponse::ClosedLoopReady {
                    log,
                    dac_codes,
                    converged: _,
                } => {
                    for (ch, &code) in dac_codes.iter().enumerate() {
                        self.set_dac_code(ch, code);
                    }
                    self.thermal_dirty = true;
                    self.push_log(format!("[Worker {}ms] {log}", env.elapsed_ms));
                }
                WorkerResponse::QpuSuiteReady { report, log } => {
                    self.qpu_report = Some(report);
                    self.push_log(format!("[Worker {}ms] {log}", env.elapsed_ms));
                }
                WorkerResponse::PhysicalAnalysisReady {
                    report,
                    diagnostics,
                    log,
                } => {
                    self.physical_report = Some(report);
                    self.diagnostics = diagnostics;
                    self.selected_diagnostic = if self.diagnostics.is_empty() {
                        None
                    } else {
                        Some(0)
                    };
                    if self.active_heatmap == HeatmapKind::None {
                        self.active_heatmap = HeatmapKind::Thermal;
                    }
                    self.heatmap_dirty = true;
                    self.thermal_dirty = true;
                    self.push_log(format!("[Worker {}ms] {log}", env.elapsed_ms));
                }
                WorkerResponse::UvmCrvReady { report, log } => {
                    self.uvm_crv_report = Some(report);
                    self.push_log(format!("[Worker {}ms] {log}", env.elapsed_ms));
                }
                WorkerResponse::SignoffReady { report, log } => {
                    self.signoff_report = Some(report);
                    self.push_log(format!("[Worker {}ms] {log}", env.elapsed_ms));
                }
                WorkerResponse::ResearchReady { target, output } => {
                    let key = if target.eq_ignore_ascii_case("all") {
                        "ALL".to_string()
                    } else {
                        target.to_ascii_uppercase()
                    };
                    self.workbench
                        .last_track_outputs
                        .insert(key, output.clone());
                    self.push_log(format!("[Worker {}ms] {output}", env.elapsed_ms));
                }
            },
        }
    }

    pub fn apply_crv_stimulus(&mut self) {
        let Some(ref rep) = self.uvm_crv_report else {
            self.push_log("[CRV WARN] Run UVM & CRV Solver first before applying stimulus.");
            return;
        };
        let codes = rep.dac_codes.clone();
        for (ch, &code) in codes.iter().enumerate() {
            self.set_dac_code(ch, code);
        }
        self.step_delta();
        self.push_log(format!(
            "[CRV] Applied {} constrained heater channels to live DUT + stepped PDES ({:.1} ns).",
            codes.len(),
            self.sim_time_ns
        ));
    }

    pub fn switch_rtl_source(&mut self, kind: RtlSourceKind) {
        self.active_source_kind = kind;
        self.rtl_file = kind.label().to_string();
    }

    pub fn elaborate_mixed_lang(&mut self) {
        let mut rep = MixedLangReport::default();
        match VhdlParser::parse(&self.vhdl_code) {
            Ok(unit) => {
                rep.vhdl_entities = unit.entities.len();
                if let Some(vhdl_ent) = unit.entities.first() {
                    rep.vhdl_sub = vhdl_ent.name.clone();
                    let vhdl_arch = unit.find_architecture(&vhdl_ent.name, None);
                    let sv_design = VerilogParser::parse_and_elaborate(&self.rtl_code, &self.rtl_file);
                    rep.sv_top = sv_design.top_module.clone();
                    let overrides = HashMap::new();
                    match MixedElaborator::elaborate_sv_top_with_vhdl_sub(
                        &sv_design,
                        vhdl_ent,
                        vhdl_arch,
                        "u_heater_dac_ctrl",
                        &overrides,
                    ) {
                        Ok(graph) => {
                            for n in &graph.nodes {
                                let lang = match n.language {
                                    frontend::LanguageKind::SystemVerilog => "SV",
                                    frontend::LanguageKind::Vhdl => "VHDL",
                                };
                                rep.nodes.push((
                                    n.instance_path.clone(),
                                    n.unit_name.clone(),
                                    lang,
                                ));
                                for p in &n.boundary_ports {
                                    rep.boundary_ports.push((
                                        p.sv_port_name.clone(),
                                        if p.is_sv_to_vhdl { "SV->VHDL" } else { "VHDL->SV" }
                                            .to_string(),
                                        p.vhdl_port_name.clone(),
                                        p.width,
                                    ));
                                }
                            }
                        }
                        Err(e) => rep.parse_error = Some(e),
                    }
                } else {
                    rep.parse_error = Some("No VHDL entity declared in buffer.".to_string());
                }
            }
            Err(e) => rep.parse_error = Some(e),
        }
        self.mixed_lang_report = rep;
    }

    pub fn save_ucdb_to(&mut self, raw_path: &str) {
        let msg = match workspace_paths::sanitize_work_export_path(&self.workspace_root, raw_path) {
            Ok(safe_path) => {
                if let Some(ref engine) = self.ultra_engine {
                    let safe_str = safe_path.to_string_lossy();
                    match engine.ucdb.save_to_file(&safe_str) {
                        Ok(()) => format!(
                            "[UCDB] Saved Accellera UCIS database to '{}' ({:.1}% overall)",
                            safe_path.display(),
                            engine.ucdb.overall_cumulative_coverage()
                        ),
                        Err(e) => format!("[UCDB ERROR] {e}"),
                    }
                } else {
                    "[UCDB ERROR] UltraSimEngine unavailable.".to_string()
                }
            }
            Err(e) => format!("[UCDB ERROR] {e}"),
        };
        self.push_log(msg);
    }

    pub fn load_or_merge_ucdb(&mut self, raw_path: &str, merge: bool) {
        let path = workspace_paths::resolve_input_path(&self.workspace_root, raw_path);
        let p_str = path.to_string_lossy().to_string();
        match UcisDatabase::load_from_file(&p_str) {
            Ok(loaded) => {
                if let Some(ref mut engine) = self.ultra_engine {
                    if merge {
                        engine.ucdb.merge(&loaded);
                    } else {
                        engine.ucdb = loaded;
                    }
                    let pct = engine.ucdb.overall_cumulative_coverage();
                    self.sync_sva_and_coverage();
                    self.push_log(format!(
                        "[UCDB] {} '{}' -> {:.1}% cumulative coverage.",
                        if merge { "Merged" } else { "Loaded" },
                        path.display(),
                        pct
                    ));
                }
            }
            Err(e) => self.push_log(format!("[UCDB WARN] Failed to read '{}': {e}", path.display())),
        }
    }

    pub fn export_diagnostics_bundle(&mut self, raw_path: &str) {
        #[derive(Serialize)]
        struct DiagExport<'a> {
            id: u32,
            domain: &'static str,
            severity: &'static str,
            layer_id: i16,
            rule: &'a str,
            message: &'a str,
            bbox_dbu: [i64; 4],
            sim_time_ps: u64,
            delta_cycle: u32,
        }
        let msg = match workspace_paths::sanitize_work_export_path(&self.workspace_root, raw_path) {
            Ok(safe_path) => {
                let rows: Vec<DiagExport<'_>> = self
                    .diagnostics
                    .iter()
                    .map(|d| DiagExport {
                        id: d.id,
                        domain: d.domain,
                        severity: d.severity.label(),
                        layer_id: d.layer_id,
                        rule: &d.rule,
                        message: &d.message,
                        bbox_dbu: [
                            d.world_bbox_dbu.min.x,
                            d.world_bbox_dbu.min.y,
                            d.world_bbox_dbu.max.x,
                            d.world_bbox_dbu.max.y,
                        ],
                        sim_time_ps: d.sim_time_ps,
                        delta_cycle: d.delta_cycle,
                    })
                    .collect();
                match serde_json::to_string_pretty(&rows) {
                    Ok(json) => match fs::write(&safe_path, json) {
                        Ok(()) => format!(
                            "[Diag] Exported {} diagnostics to '{}'.",
                            rows.len(),
                            safe_path.display()
                        ),
                        Err(e) => format!("[Diag ERROR] {e}"),
                    },
                    Err(e) => format!("[Diag ERROR] {e}"),
                }
            }
            Err(e) => format!("[Diag ERROR] {e}"),
        };
        self.push_log(msg);
    }

    pub fn refresh_photonic_derived(&mut self) {
        self.dac_codes = read_dac_codes(&self.workbench);
        self.hom_result = compute_hom_from_workbench(&self.workbench);
        self.thermal_dirty = true;
    }

    pub fn refresh_scene_instances_from_layout(&mut self) {
        let Some(ref mut layout) = self.active_layout else {
            return;
        };
        let tops = layout.top_cells();
        let top_idx = tops.first().copied().unwrap_or(0);
        let pinned_map: HashMap<(usize, usize), bool> = self
            .scene_instances
            .iter()
            .map(|m| ((m.parent_cell_idx, m.inst_idx), m.pinned))
            .collect();
        let top_instances: Vec<_> = layout
            .cells
            .get(top_idx)
            .map(|c| c.instances.clone())
            .unwrap_or_default();
        let mut spatial_idx = PackedSpatialIndex::new();
        let mut next_instances = Vec::new();
        for (inst_idx, inst) in top_instances.into_iter().enumerate() {
            if let Some(child_name) = layout.cells.get(inst.cell_index).map(|c| c.name.clone()) {
                let cbox = layout.compute_cell_bbox(inst.cell_index);
                let wbox = inst.transform.apply_bbox(cbox);
                let id = next_instances.len() as u32;
                spatial_idx.insert(wbox, id);
                next_instances.push(SceneInstanceMeta {
                    id,
                    parent_cell_idx: top_idx,
                    inst_idx,
                    cell_name: child_name,
                    world_bbox_dbu: wbox,
                    orientation: inst.transform.orientation,
                    dx_dbu: inst.transform.displacement.x,
                    dy_dbu: inst.transform.displacement.y,
                    pinned: pinned_map.get(&(top_idx, inst_idx)).copied().unwrap_or(false),
                });
            }
        }
        if next_instances.is_empty() {
            if let Some(top_name) = layout.cells.get(top_idx).map(|c| c.name.clone()) {
                let bbox = layout.compute_cell_bbox(top_idx);
                spatial_idx.insert(bbox, 0);
                next_instances.push(SceneInstanceMeta {
                    id: 0,
                    parent_cell_idx: top_idx,
                    inst_idx: 0,
                    cell_name: top_name,
                    world_bbox_dbu: bbox,
                    orientation: Orientation::R0,
                    dx_dbu: 0,
                    dy_dbu: 0,
                    pinned: pinned_map.get(&(top_idx, 0)).copied().unwrap_or(false),
                });
            }
        }
        spatial_idx.build();
        self.active_spatial_index = spatial_idx;
        self.scene_instances = next_instances;
    }

    pub fn move_instance_by_dbu(
        &mut self,
        id: u32,
        dx_dbu: i64,
        dy_dbu: i64,
        snap_nm: i64,
    ) -> bool {
        let Some(meta) = self.scene_instances.iter().find(|m| m.id == id).cloned() else {
            return false;
        };
        if meta.pinned {
            self.push_log(format!("[CAD] '{}' is Pinned (unpin first to move).", meta.cell_name));
            return false;
        }
        let Some(ref mut layout) = self.active_layout else {
            return false;
        };
        let dbu_nm = (layout.dbu * 1e9).max(0.001);
        let snap_dbu = ((snap_nm as f64 / dbu_nm).round() as i64).max(1);
        let sdx = ((dx_dbu as f64 / snap_dbu as f64).round() as i64) * snap_dbu;
        let sdy = ((dy_dbu as f64 / snap_dbu as f64).round() as i64) * snap_dbu;
        if sdx == 0 && sdy == 0 {
            return false;
        }
        let Some(parent) = layout.cells.get_mut(meta.parent_cell_idx) else {
            return false;
        };
        if parent.instances.is_empty() {
            self.push_log(format!(
                "[CAD Move] '{}' is a flat root cell (no child instances to reposition).",
                meta.cell_name
            ));
            return false;
        }
        let Some(inst) = parent.instances.get_mut(meta.inst_idx) else {
            return false;
        };
        let old_tf = inst.transform;
        inst.transform.displacement.x += sdx;
        inst.transform.displacement.y += sdy;
        let new_tf = inst.transform;
        self.undo_stack.push(LayoutEditOp {
            parent_cell_idx: meta.parent_cell_idx,
            inst_idx: meta.inst_idx,
            old_tf,
            new_tf,
        });
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.refresh_scene_instances_from_layout();
        self.scene_rebuild_needed = true;
        self.heatmap_dirty = true;
        self.push_log(format!(
            "[CAD Move] '{}' shifted ({:+}, {:+}) dbu -> ({}, {})",
            meta.cell_name, sdx, sdy, new_tf.displacement.x, new_tf.displacement.y
        ));
        true
    }

    pub fn rotate_instance_90(&mut self, id: u32) -> bool {
        let Some(meta) = self.scene_instances.iter().find(|m| m.id == id).cloned() else {
            return false;
        };
        if meta.pinned {
            self.push_log(format!("[CAD] '{}' is Pinned (unpin first to rotate).", meta.cell_name));
            return false;
        }
        let Some(ref mut layout) = self.active_layout else {
            return false;
        };
        let Some(parent) = layout.cells.get_mut(meta.parent_cell_idx) else {
            return false;
        };
        if parent.instances.is_empty() {
            self.push_log(format!(
                "[CAD Move] '{}' is a flat root cell (no child instances to reposition).",
                meta.cell_name
            ));
            return false;
        }
        let Some(inst) = parent.instances.get_mut(meta.inst_idx) else {
            return false;
        };
        let old_tf = inst.transform;
        inst.transform.orientation = match old_tf.orientation {
            Orientation::R0 => Orientation::R90,
            Orientation::R90 => Orientation::R180,
            Orientation::R180 => Orientation::R270,
            Orientation::R270 => Orientation::R0,
            Orientation::M0 => Orientation::M90,
            Orientation::M90 => Orientation::M180,
            Orientation::M180 => Orientation::M270,
            Orientation::M270 => Orientation::M0,
        };
        let new_tf = inst.transform;
        self.undo_stack.push(LayoutEditOp {
            parent_cell_idx: meta.parent_cell_idx,
            inst_idx: meta.inst_idx,
            old_tf,
            new_tf,
        });
        self.redo_stack.clear();
        self.refresh_scene_instances_from_layout();
        self.scene_rebuild_needed = true;
        self.heatmap_dirty = true;
        self.push_log(format!(
            "[CAD Rotate] '{}' -> {:?}",
            meta.cell_name, new_tf.orientation
        ));
        true
    }

    pub fn toggle_pin_instance(&mut self, id: u32) -> bool {
        if let Some(meta) = self.scene_instances.iter_mut().find(|m| m.id == id) {
            meta.pinned = !meta.pinned;
            let state_lbl = if meta.pinned { "PINNED" } else { "UNPINNED" };
            let cname = meta.cell_name.clone();
            self.push_log(format!("[CAD] '{}' is now {state_lbl}.", cname));
            return true;
        }
        false
    }

    pub fn undo_layout_edit(&mut self) -> bool {
        let Some(op) = self.undo_stack.pop() else {
            return false;
        };
        if let Some(ref mut layout) = self.active_layout {
            if let Some(parent) = layout.cells.get_mut(op.parent_cell_idx) {
                if let Some(inst) = parent.instances.get_mut(op.inst_idx) {
                    inst.transform = op.old_tf;
                    self.redo_stack.push(op);
                    self.refresh_scene_instances_from_layout();
                    self.scene_rebuild_needed = true;
                    self.heatmap_dirty = true;
                    self.push_log("[CAD Undo] Reverted last placement transform.");
                    return true;
                }
            }
        }
        false
    }

    pub fn redo_layout_edit(&mut self) -> bool {
        let Some(op) = self.redo_stack.pop() else {
            return false;
        };
        if let Some(ref mut layout) = self.active_layout {
            if let Some(parent) = layout.cells.get_mut(op.parent_cell_idx) {
                if let Some(inst) = parent.instances.get_mut(op.inst_idx) {
                    inst.transform = op.new_tf;
                    self.undo_stack.push(op);
                    self.refresh_scene_instances_from_layout();
                    self.scene_rebuild_needed = true;
                    self.heatmap_dirty = true;
                    self.push_log("[CAD Redo] Reapplied placement transform.");
                    return true;
                }
            }
        }
        false
    }

    pub fn scrub_timeline_to_pct(&mut self, pct: f32) {
        let p = pct.clamp(0.0, 1.0) as f64;
        self.flow_phase = (p * 10.0) as f32;
        if let Some(bar_trace) = self.traces.iter().find(|t| t.is_analog && !t.analog_samples.is_empty()) {
            let max_t = bar_trace
                .analog_samples
                .back()
                .map(|s| s.0)
                .unwrap_or(self.sim_time_ns.max(1.0));
            let target_t = p * max_t;
            let idx = bar_trace
                .analog_samples
                .partition_point(|s| s.0 <= target_t)
                .saturating_sub(1);
            if let Some(&(t, _)) = bar_trace.analog_samples.get(idx) {
                self.sim_time_ns = t;
            }
        }
    }

    pub fn equivalent_cli_command(&self, theme: ThemeMode) -> String {
        let mut parts = vec![
            "photon_eda_3d.exe".to_string(),
            "--theme".to_string(),
            theme.cli_name().to_string(),
            "--run-ns".to_string(),
            (self.sim_time_ns.round().max(1.0) as u64).to_string(),
        ];
        if let GdsSceneSource::WorkspaceFile(ref p) = self.gds_source {
            parts.push("--layout".to_string());
            parts.push(format!("\"{p}\""));
        }
        if let Some(&c0) = self.dac_codes.first() {
            parts.push("--cmd".to_string());
            parts.push(format!("\"set_dac 0 {c0}\""));
        }
        parts.join(" ")
    }

    pub fn exec_cli(&mut self, raw: &str) {
        let cmd = raw.trim();
        if cmd.is_empty() {
            return;
        }
        self.push_log(format!("PHOTON-EDA > {cmd}"));
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        match parts[0].to_ascii_lowercase().as_str() {
            "compile" | "vlog" => self.compile_current_rtl(true),
            "step" => self.step_delta(),
            "reset" | "restart" => self.restart(),
            "run" => {
                if let Some(arg) = parts.get(1) {
                    if arg.eq_ignore_ascii_case("-all") || arg.eq_ignore_ascii_case("all") {
                        self.run_until_finish();
                    } else {
                        let clean = arg.trim_end_matches("ns").trim_end_matches("ps");
                        let ns = clean.parse::<u64>().unwrap_or(100);
                        self.run_ns(ns);
                    }
                } else {
                    self.run_ns(100);
                }
            }
            "set_dac" if parts.len() >= 3 => {
                if let (Ok(ch), Ok(val)) = (parts[1].parse::<usize>(), parts[2].parse::<u16>()) {
                    self.set_dac_code(ch, val);
                } else {
                    self.push_log("[CLI] Usage: set_dac <channel 0|1> <code 0..65535>");
                }
            }
            "thermal" => {
                let want_on = parts.get(1).map(|s| s.eq_ignore_ascii_case("on")).unwrap_or(!self.thermal_overlay_active);
                if want_on != self.thermal_overlay_active {
                    self.toggle_thermal();
                } else {
                    let out = self.workbench.execute_command(cmd);
                    self.push_log(out);
                }
            }
            "verify_closed_loop" | "optimize" => self.run_closed_loop(),
            "verify_qpu" => self.run_qft4_qpu(),
            "drc" => self.run_drc(),
            "signoff" => self.run_signoff(),
            "research" => self.run_research(parts.get(1).copied().unwrap_or("all")),
            "gds" => {
                let target = parts.get(1).copied().unwrap_or("qft4").to_ascii_lowercase();
                self.gds_source = match target.as_str() {
                    "qft4" | "synth" => GdsSceneSource::SynthesizedQft4Qpu,
                    "native" => GdsSceneSource::WorkspaceFile("native_rust_photonic_qpu.gds".into()),
                    "pennylane" => GdsSceneSource::WorkspaceFile("pennylane_photonic_qpu.gds".into()),
                    "chip" => GdsSceneSource::WorkspaceFile("photonic_qpu_chip.gds".into()),
                    "soc" | "prod" => GdsSceneSource::WorkspaceFile("work/production_soc_layout.gds".into()),
                    "clements" => GdsSceneSource::WorkspaceFile("crates/diff_photonic_pdk/target/clements_4x4_qpu.gds".into()),
                    _ => GdsSceneSource::DemoSoc,
                };
                self.gds_reload_requested = true;
                self.push_log(format!("[GDSII] Queued 3D scene reload: {}", self.gds_source.label()));
            }
            "export_vcd" => {
                let raw_path = parts.get(1).copied().unwrap_or("work/photon_eda_3d_export.vcd");
                let msg = match workspace_paths::sanitize_work_export_path(&self.workspace_root, raw_path) {
                    Ok(safe_path) => {
                        let (vcd, changes) = if self.vcd_recording_enabled {
                            if let Some(ref mut engine) = self.ultra_engine {
                                (engine.export_vcd_string(), engine.vcd_changes)
                            } else {
                                build_vcd_from_traces(&self.traces, &self.workbench.project.hdl.top_module)
                            }
                        } else {
                            build_vcd_from_traces(&self.traces, &self.workbench.project.hdl.top_module)
                        };
                        match fs::write(&safe_path, &vcd) {
                            Ok(()) => format!(
                                "[VCD] Exported {} bytes ({} transitions) to '{}'",
                                vcd.len(),
                                changes,
                                safe_path.display()
                            ),
                            Err(e) => format!("[VCD ERROR] {e}"),
                        }
                    }
                    Err(e) => format!("[VCD ERROR] {e}"),
                };
                self.push_log(msg);
            }
            "export_saif" => {
                let raw_path = parts.get(1).copied().unwrap_or("work/photon_eda_3d.saif");
                let msg = match workspace_paths::sanitize_work_export_path(&self.workspace_root, raw_path) {
                    Ok(safe_path) => {
                        if let Some(ref engine) = self.ultra_engine {
                            let (stats, saif) = engine.export_saif_string();
                            match fs::write(&safe_path, &saif) {
                                Ok(()) => format!(
                                    "[SAIF] Exported {} nets ({} bytes) to '{}'",
                                    stats.len(),
                                    saif.len(),
                                    safe_path.display()
                                ),
                                Err(e) => format!("[SAIF ERROR] {e}"),
                            }
                        } else {
                            "[SAIF ERROR] UltraSimEngine unavailable.".to_string()
                        }
                    }
                    Err(e) => format!("[SAIF ERROR] {e}"),
                };
                self.push_log(msg);
            }
            "export_ucdb" => {
                let raw_path = parts.get(1).copied().unwrap_or("work/photon_eda_3d.ucdb.json");
                self.save_ucdb_to(raw_path);
            }
            "load_ucdb" => {
                let raw_path = parts.get(1).copied().unwrap_or("work/photon_eda_3d.ucdb.json");
                self.load_or_merge_ucdb(raw_path, false);
            }
            "merge_ucdb" => {
                let raw_path = parts.get(1).copied().unwrap_or("work/photon_eda_3d.ucdb.json");
                self.load_or_merge_ucdb(raw_path, true);
            }
            "phys" => {
                self.queue_physical_analysis();
                self.flush_pending_workers_sync();
            }
            "uvm" | "crv" => {
                self.queue_uvm_and_crv();
                self.flush_pending_workers_sync();
                if parts[0].eq_ignore_ascii_case("crv") {
                    self.apply_crv_stimulus();
                }
            }
            "vhdl" => {
                self.elaborate_mixed_lang();
                self.push_log(format!(
                    "[Mixed-HDL] SV top='{}' + VHDL sub='{}' ({} nodes, {} boundary ports).",
                    self.mixed_lang_report.sv_top,
                    self.mixed_lang_report.vhdl_sub,
                    self.mixed_lang_report.nodes.len(),
                    self.mixed_lang_report.boundary_ports.len(),
                ));
            }
            "qpu" | "vqe" | "qaoa" | "wigner" => {
                self.queue_qpu_suite(12, 2);
                self.flush_pending_workers_sync();
            }
            "export_diag" => {
                let raw_path = parts.get(1).copied().unwrap_or("work/diagnostics.json");
                self.export_diagnostics_bundle(raw_path);
            }
            "apb" => self.load_apb_preset(),
            "fifo" => self.load_fifo_qpu_preset(),
            "load_hdl" if parts.len() >= 2 => {
                self.load_hdl_paths(parts[1], parts.get(2).copied());
            }
            "fsm" => self.log_fsm_summary(),
            "scene" => {
                let target = parts.get(1).copied().unwrap_or("chip").to_ascii_lowercase();
                let mode = match target.as_str() {
                    "3dic" | "stack" | "die" | "diestack" => Scene3dMode::DieStack3D,
                    "quantum" | "wigner" | "bloch" | "qpu" => Scene3dMode::Quantum3D,
                    _ => Scene3dMode::Chip3D,
                };
                self.requested_scene_3d = Some(mode);
                self.push_log(format!("[3D Scene] Switched 3D viewport mode to {}", mode.label()));
            }
            "clear" => self.transcript.clear(),
            _ => {
                let out = self.workbench.execute_command(cmd);
                self.push_log(out);
            }
        }
    }

    pub fn load_apb_preset(&mut self) {
        self.playing = false;
        self.electronics_only = true;
        self.hdl_preset_label = "Pure Electronics: AMBA APB".to_string();
        self.project_title = "amba_apb_slave".to_string();
        self.manifest_label = "Pure Electronics (IEEE 1800-2023 + SVA + FSM)".to_string();
        self.rtl_file = "apb_slave.sv".to_string();
        self.custom_dut_path = "apb_slave.sv".to_string();
        self.custom_tb_path = "tb_apb.sv".to_string();
        self.rtl_code = EMBEDDED_APB_SV.to_string();
        self.tb_code = EMBEDDED_TB_APB_SV.to_string();
        self.active_source_kind = RtlSourceKind::SvDut;
        self.compile_current_rtl(true);
        self.run_ns(180);
        self.log_fsm_summary();
    }

    pub fn load_fifo_qpu_preset(&mut self) {
        self.playing = false;
        self.electronics_only = false;
        self.hdl_preset_label = "Electro-Photonic: FIFO + QPU".to_string();
        self.project_title = self.workbench.project.project.name.clone();
        self.manifest_label = format!(
            "{} | {:?}",
            self.workbench.project.photonic.pdk, self.workbench.project.bridge.coupling_mode
        );
        self.rtl_file = "fifo_controller.sv".to_string();
        self.custom_dut_path = "fifo_controller.sv".to_string();
        self.custom_tb_path = "tb_fifo_controller.sv".to_string();
        let dut_path = workspace_paths::resolve_input_path(&self.workspace_root, "fifo_controller.sv");
        let tb_path = workspace_paths::resolve_input_path(&self.workspace_root, "tb_fifo_controller.sv");
        self.rtl_code = fs::read_to_string(&dut_path).unwrap_or_else(|_| EMBEDDED_FIFO_SV.to_string());
        self.tb_code = fs::read_to_string(&tb_path).unwrap_or_else(|_| EMBEDDED_TB_FIFO_SV.to_string());
        self.active_source_kind = RtlSourceKind::SvDut;
        self.compile_current_rtl(true);
        self.run_ns(120);
    }

    pub fn load_hdl_paths(&mut self, dut_path_raw: &str, tb_path_raw: Option<&str>) {
        self.playing = false;
        let dut_resolved = workspace_paths::resolve_input_path(&self.workspace_root, dut_path_raw);
        match fs::read_to_string(&dut_resolved) {
            Ok(dut_src) => {
                self.electronics_only = true;
                self.rtl_code = dut_src;
                self.rtl_file = dut_resolved
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("custom_dut.sv")
                    .to_string();
                self.custom_dut_path = dut_path_raw.to_string();
                self.hdl_preset_label = format!("Pure Electronics: {}", self.rtl_file);
                self.project_title = self.rtl_file.trim_end_matches(".sv").trim_end_matches(".v").to_string();
                self.manifest_label = "Custom Pure Electronics RTL".to_string();

                if let Some(tb_raw) = tb_path_raw.filter(|s| !s.trim().is_empty()) {
                    let tb_resolved = workspace_paths::resolve_input_path(&self.workspace_root, tb_raw);
                    match fs::read_to_string(&tb_resolved) {
                        Ok(tb_src) => {
                            self.tb_code = tb_src;
                            self.custom_tb_path = tb_raw.to_string();
                        }
                        Err(e) => {
                            self.push_log(format!("[HDL WARN] Failed to read testbench '{}': {e}", tb_resolved.display()));
                            self.tb_code.clear();
                        }
                    }
                } else {
                    self.tb_code.clear();
                    self.custom_tb_path.clear();
                }

                self.active_source_kind = RtlSourceKind::SvDut;
                self.compile_current_rtl(true);
                self.run_ns(200);
                self.log_fsm_summary();
            }
            Err(e) => {
                self.push_log(format!("[HDL ERROR] Cannot read '{}': {e}", dut_resolved.display()));
            }
        }
    }

    pub fn log_fsm_summary(&mut self) {
        let Some(ref engine) = self.ultra_engine else {
            self.push_log("[FSM] No active UltraSimEngine.");
            return;
        };
        if engine.ucdb.fsm_db.fsms.is_empty() {
            self.push_log("[FSM] No enum or case/localparam FSM state variables detected in current RTL.");
            return;
        }
        let lines: Vec<String> = engine
            .ucdb
            .fsm_db
            .fsms
            .values()
            .map(|f| {
                let hit_edges: Vec<String> = f
                    .transitions
                    .values()
                    .filter(|t| t.hit_count > 0)
                    .map(|t| format!("{}->{} ({}x)", t.from_state, t.to_state, t.hit_count))
                    .collect();
                format!(
                    "[FSM] {} | cur={} | states={}/{} ({:.1}%) | edges={}",
                    f.name,
                    f.current_state.as_deref().unwrap_or("--"),
                    f.visited_states.len(),
                    f.states.len(),
                    f.state_coverage_percentage(),
                    if hit_edges.is_empty() {
                        "none".to_string()
                    } else {
                        hit_edges.join(", ")
                    }
                )
            })
            .collect();
        for l in lines {
            self.push_log(l);
        }
    }

    pub fn push_log(&mut self, text: impl Into<String>) {
        for line in text.into().lines() {
            let trimmed = line.trim_end();
            if !trimmed.is_empty() {
                self.transcript.push(trimmed.to_string());
            }
        }
        if self.transcript.len() > 250 {
            let excess = self.transcript.len() - 250;
            self.transcript.drain(0..excess);
        }
    }

    pub fn current_phases_rad(&self) -> (f64, f64) {
        if let Some(ref snap) = self.workbench.photonic_panel.last_snapshot {
            let p0 = snap.effective_phases_rad.first().copied().unwrap_or(0.0);
            let p1 = snap.effective_phases_rad.get(1).copied().unwrap_or(0.0);
            if p0.is_finite() && p1.is_finite() {
                return (p0, p1);
            }
        }
        (self.workbench.photonic_panel.inner.phase_offset_rad, 0.0)
    }

    pub fn current_voltages(&self) -> (f64, f64) {
        if let Some(ref snap) = self.workbench.photonic_panel.last_snapshot {
            let v0 = snap.heater_voltages_v.first().copied().unwrap_or(0.0);
            let v1 = snap.heater_voltages_v.get(1).copied().unwrap_or(0.0);
            if v0.is_finite() && v1.is_finite() {
                return (v0, v1);
            }
        }
        (0.0, 0.0)
    }

    pub fn current_bar_transmission(&self) -> f64 {
        if let Some(ref snap) = self.workbench.photonic_panel.last_snapshot {
            if !snap.is_unknown_x && snap.transmission_matrix.rows >= 1 && snap.transmission_matrix.cols >= 1 {
                return snap.transmission_matrix.get(0, 0).norm_sqr().clamp(0.0, 1.0);
            }
        }
        0.5
    }

    pub fn current_cross_transmission(&self) -> f64 {
        if let Some(ref snap) = self.workbench.photonic_panel.last_snapshot {
            if !snap.is_unknown_x && snap.transmission_matrix.rows >= 2 && snap.transmission_matrix.cols >= 1 {
                return snap.transmission_matrix.get(1, 0).norm_sqr().clamp(0.0, 1.0);
            }
        }
        0.5
    }

    pub fn channel_phase_voltage(&self, ch: usize) -> (f64, f64) {
        if let Some(ref snap) = self.workbench.photonic_panel.last_snapshot {
            let p = snap.effective_phases_rad.get(ch).copied().unwrap_or(0.0);
            let v = snap.heater_voltages_v.get(ch).copied().unwrap_or(0.0);
            if p.is_finite() && v.is_finite() {
                return (p, v);
            }
        }
        (0.0, 0.0)
    }

    pub fn active_pdk(&self) -> PhotonicPdk {
        let key = self.workbench.project.photonic.pdk.to_ascii_lowercase();
        if key.contains("aim") {
            PhotonicPdk::aim_photonics()
        } else if key.contains("gf") || key.contains("fotonix") {
            PhotonicPdk::gf_fotonix()
        } else {
            PhotonicPdk::siepic_ubc()
        }
    }

    pub fn current_peak_temp_c(&self) -> f64 {
        if let Some(ref snap) = self.workbench.photonic_panel.last_snapshot {
            let r_ohm = self.workbench.bridge.default_resistance_ohm.max(1e-3);
            let total_p_mw: f64 = snap
                .heater_voltages_v
                .iter()
                .filter(|v| v.is_finite())
                .map(|v| ((v * v) / r_ohm) * 1000.0)
                .sum();
            let mp_base = self
                .workbench
                .physical_panel
                .multiphysics
                .as_ref()
                .map(|m| m.peak_temp_c)
                .unwrap_or(25.0);
            let live_t = 25.0 + total_p_mw * 0.85;
            return if self.thermal_overlay_active {
                mp_base.max(live_t)
            } else {
                live_t
            };
        }
        25.0
    }

    pub fn current_pex_delay_ps(&self) -> f64 {
        self.workbench
            .physical_panel
            .multiphysics
            .as_ref()
            .map(|m| m.pex_elmore_delay_ps)
            .unwrap_or(14.8)
    }

    pub fn synthesize_active_qpu_gds_bytes(&self) -> Vec<u8> {
        if let Some(ref mm) = self.workbench.last_multimode_optimization {
            if !mm.gds_bytes.is_empty() {
                return mm.gds_bytes.clone();
            }
        }
        let unitary = TargetUnitaryPreset::Qft4.build_unitary();
        let mesh = ClementsMesh::decompose(&unitary).unwrap_or_else(|_| ClementsMesh::new(4));
        let synth = QpuMeshLayoutSynthesizer::new(self.active_pdk());
        let (mut writer, _, _) = synth.synthesize(&mesh, "PHOTON_EDA_QPU");
        writer.finalize().to_vec()
    }
}

fn read_dac_codes(wb: &UnifiedWorkbench) -> Vec<u16> {
    let top = &wb.project.hdl.top_module;
    let count = wb.bridge.num_heaters.max(2);
    let mut codes = Vec::with_capacity(count);
    for ch in 0..count {
        let primary = format!("{top}.heater_dac_{ch}");
        let fallback_a = format!("dac_driver_top.heater_dac_{ch}");
        let fallback_b = format!("dac_ch{ch}_code");
        let val = wb
            .hdl_panel
            .registers
            .get(&primary)
            .or_else(|| wb.hdl_panel.registers.get(&fallback_a))
            .or_else(|| wb.hdl_panel.registers.get(&fallback_b));
        if let Some(v) = val {
            if v.bval == 0 {
                codes.push((v.aval & 0xFFFF) as u16);
            } else {
                codes.push(0);
            }
        } else {
            codes.push(match ch {
                0 => 12800,
                1 => 6400,
                _ => 0,
            });
        }
    }
    codes
}

fn build_vcd_from_traces(traces: &[TraceEntry], top_module: &str) -> (String, usize) {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "$date\n   November 27, 2026\n$end");
    let _ = writeln!(out, "$version\n   Photon-EDA 3D Unified VCD\n$end");
    let _ = writeln!(out, "$timescale 1ps $end");
    let _ = writeln!(out, "$scope module {top_module} $end");
    let mut syms = Vec::with_capacity(traces.len());
    for (i, tr) in traces.iter().enumerate() {
        let sym = format!("s{i}");
        let clean = tr.name.replace(' ', "_");
        if tr.is_analog {
            let _ = writeln!(out, "$var real 64 {sym} {clean} $end");
        } else {
            let _ = writeln!(out, "$var wire {} {sym} {clean} $end", tr.width.max(1));
        }
        syms.push(sym);
    }
    let _ = writeln!(out, "$upscope $end");
    let _ = writeln!(out, "$enddefinitions $end");

    let mut events: std::collections::BTreeMap<u64, Vec<(usize, bool, u64, u64, f64)>> =
        std::collections::BTreeMap::new();
    for (i, tr) in traces.iter().enumerate() {
        if tr.is_analog {
            for &(t_ns, v) in &tr.analog_samples {
                let t_ps = (t_ns.max(0.0) * 1000.0).round() as u64;
                events.entry(t_ps).or_default().push((i, true, 0, 0, v));
            }
        } else {
            for &(t_ns, a, b) in &tr.samples {
                let t_ps = (t_ns.max(0.0) * 1000.0).round() as u64;
                events.entry(t_ps).or_default().push((i, false, a, b, 0.0));
            }
        }
    }
    let mut changes = 0usize;
    for (t_ps, items) in events {
        let _ = writeln!(out, "#{t_ps}");
        for (idx, is_analog, a, b, f) in items {
            if is_analog {
                let _ = writeln!(out, "r{f:.6} {}", syms[idx]);
            } else {
                let w = traces[idx].width.max(1);
                if w == 1 {
                    let ch = match (a & 1, b & 1) {
                        (0, 0) => '0',
                        (1, 0) => '1',
                        (0, 1) => 'z',
                        _ => 'x',
                    };
                    let _ = writeln!(out, "{ch}{}", syms[idx]);
                } else {
                    let _ = write!(out, "b");
                    for bit in (0..w).rev() {
                        let av = (a >> bit) & 1;
                        let bv = (b >> bit) & 1;
                        let ch = match (av, bv) {
                            (0, 0) => '0',
                            (1, 0) => '1',
                            (0, 1) => 'z',
                            _ => 'x',
                        };
                        let _ = write!(out, "{ch}");
                    }
                    let _ = writeln!(out, " {}", syms[idx]);
                }
            }
            changes += 1;
        }
    }
    (out, changes)
}

fn solve_te_mode(width_um: f64) -> Option<Mode2D> {
    ModeSolver2D::new(1.55e-6, width_um * 1e-6, 0.22e-6, 3.476, 1.444, 1.444)
        .solve_fundamental_te()
        .ok()
}

fn compute_hom_from_workbench(wb: &UnifiedWorkbench) -> HomResult {
    let mut u2 = MatrixC64::zeros(2, 2);
    let mut used_live = false;
    if let Some(ref snap) = wb.photonic_panel.last_snapshot {
        if !snap.is_unknown_x && snap.transmission_matrix.rows >= 2 && snap.transmission_matrix.cols >= 2 {
            for r in 0..2 {
                for c in 0..2 {
                    u2.set(r, c, snap.transmission_matrix.get(r, c));
                }
            }
            used_live = true;
        }
    }
    if !used_live {
        let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
        u2.set(0, 0, Complex::new(inv_sqrt2, 0.0));
        u2.set(0, 1, Complex::new(0.0, inv_sqrt2));
        u2.set(1, 0, Complex::new(0.0, inv_sqrt2));
        u2.set(1, 1, Complex::new(inv_sqrt2, 0.0));
    }
    HongOuMandelEngine::simulate_dip(&u2, 1.0, 0.0, (-3.0, 3.0), 81)
}

#[derive(Resource)]
pub struct UiState {
    pub theme_mode: ThemeMode,
    pub last_applied_theme: Option<ThemeMode>,
    pub canvas_bg_override: Option<ThemeMode>,
    pub view_mode: ViewMode,
    pub scene_3d_mode: Scene3dMode,
    pub transform_tool: TransformTool,
    pub grid_snap_nm: i64,
    pub selected_instance_id: Option<u32>,
    pub ruler_p1_dbu: Option<(i64, i64)>,
    pub ruler_p2_dbu: Option<(i64, i64)>,
    pub ruler_active_drag: bool,
    pub layout_2d_center_dbu: [f64; 2],
    pub layout_2d_zoom: f32,
    pub layout_2d_fit_req: bool,
    pub layout_2d_dragging_inst: Option<(u32, i64, i64)>,
    pub drag_preview_dbu: Option<(i64, i64)>,
    pub viewport_3d_rect: Option<[f32; 4]>,
    pub flow_speed: f32,
    pub reduced_motion: bool,
    pub timeline_scrub_pct: Option<f32>,
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub workspace_tab: WorkspaceTab,
    pub bottom_tab: BottomScopeTab,
    pub photonic_subtab: PhotonicSubTab,
    pub qpu_vqe_steps: usize,
    pub qpu_qaoa_layers: usize,
    pub jump_to_bbox_req: Option<Box2D>,
    pub show_left_panel: bool,
    pub show_right_panel: bool,
    pub show_bottom_scope: bool,
    pub show_transcript: bool,
    pub selected_cell: Option<String>,
    pub selected_signal: Option<String>,
    pub wave_zoom: f32,
    pub wave_scroll_ns: f64,
    pub cursor1_ns: f64,
    pub cursor2_ns: f64,
    pub wave_radix: WaveRadix,
    pub wave_filter: String,
    pub plot_db_scale: bool,
    pub selected_fsm: Option<String>,
    pub fsm_show_all_pairs: bool,
    pub camera_preset_req: Option<CameraPreset>,
    pub theme_initialized: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Black,
            last_applied_theme: None,
            canvas_bg_override: None,
            view_mode: ViewMode::Split2d3d,
            scene_3d_mode: Scene3dMode::Chip3D,
            transform_tool: TransformTool::Select,
            grid_snap_nm: 100,
            selected_instance_id: None,
            ruler_p1_dbu: None,
            ruler_p2_dbu: None,
            ruler_active_drag: false,
            layout_2d_center_dbu: [0.0, 0.0],
            layout_2d_zoom: 1.0,
            layout_2d_fit_req: true,
            layout_2d_dragging_inst: None,
            drag_preview_dbu: None,
            viewport_3d_rect: None,
            flow_speed: 1.0,
            reduced_motion: false,
            timeline_scrub_pct: None,
            command_palette_open: false,
            command_palette_query: String::new(),
            workspace_tab: WorkspaceTab::Composite3d,
            bottom_tab: BottomScopeTab::Waveform,
            photonic_subtab: PhotonicSubTab::MziMode,
            qpu_vqe_steps: 12,
            qpu_qaoa_layers: 2,
            jump_to_bbox_req: None,
            show_left_panel: true,
            show_right_panel: true,
            show_bottom_scope: true,
            show_transcript: true,
            selected_cell: Some("PHOTON_EDA_QPU".to_string()),
            selected_signal: Some("dut.rdata[31:0]".to_string()),
            wave_zoom: 1.0,
            wave_scroll_ns: 0.0,
            cursor1_ns: 45.0,
            cursor2_ns: 95.0,
            wave_radix: WaveRadix::Hex,
            wave_filter: String::new(),
            plot_db_scale: false,
            selected_fsm: None,
            fsm_show_all_pairs: false,
            camera_preset_req: None,
            theme_initialized: false,
        }
    }
}

#[derive(Component)]
pub struct ChipLayer {
    pub layer_id: i16,
    pub datatype: i16,
    pub layer_name: String,
    pub is_grid: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eda_state_real_engines_bootstrap_and_step() {
        let mut state = EdaState::default();
        assert!(state.ultra_engine.is_some());
        assert!(state.sim_time_ns >= 100.0);
        assert!(state.mode_2d.as_ref().map(|m| m.effective_index).unwrap_or(0.0) > 2.0);
        assert!(!state.traces.is_empty());
        assert!(!state.coverage_metrics.is_empty());
        assert!(!state.sva_assertions.is_empty());

        // Run through $finish at 495ns and verify real FIFO XOR output
        state.run_ns(500);
        assert!(state.sim_time_ns >= 490.0);
        let rdata = state
            .traces
            .iter()
            .find(|t| t.name.contains("dut.rdata"))
            .expect("dut.rdata trace present");
        let val = rdata.format_latest(WaveRadix::Hex);
        assert!(val.contains("F5555552"), "expected XOR readback, got {val}");

        // Synthesize active QFT-4 GDSII and ensure non-empty valid stream
        let gds = state.synthesize_active_qpu_gds_bytes();
        assert!(gds.len() > 1000, "expected valid synthesized QPU GDSII stream");
    }

    #[test]
    fn test_eda_state_closed_loop_and_cli() {
        let mut state = EdaState::default();
        state.exec_cli("set_dac 0 32768");
        assert_eq!(state.dac_codes[0], 32768);
        let t_at_mid = state.current_bar_transmission();
        state.exec_cli("set_dac 0 0");
        state.exec_cli("set_dac 1 0");
        let t_at_zero = state.current_bar_transmission();
        assert!(t_at_zero < 1e-3 && (t_at_mid - t_at_zero).abs() > 0.01);
        state.exec_cli("drc");
        state.run_research("r1");
        assert!(state.workbench.last_track_outputs.contains_key("R1"));
        state.run_qft4_qpu();
        assert!(state.dac_codes.len() >= 12);
        assert!(!state.transcript.is_empty());
    }

    #[test]
    fn test_functional_coverage_ucdb_save_and_merge() {
        let mut state = EdaState::default();
        assert!(
            !state.functional_coverpoints.is_empty(),
            "functional coverpoints should populate during bootstrap"
        );
        state.exec_cli("set_dac 0 49152");
        state.step_delta();
        let ucdb_rel = "work/test_step4_cov.ucdb.json";
        state.save_ucdb_to(ucdb_rel);
        let saved_abs = state.workspace_root.join(ucdb_rel);
        assert!(saved_abs.exists(), "UCDB export file should exist under work/");
        state.load_or_merge_ucdb(ucdb_rel, true);
        let _ = fs::remove_file(&saved_abs);
    }

    #[test]
    fn test_step4_worker_qpu_uvm_crv_physical_and_mixed_hdl() {
        let mut state = EdaState::default();

        // 1. Mixed-language SV + VHDL elaboration
        state.elaborate_mixed_lang();
        assert!(state.mixed_lang_report.parse_error.is_none());
        assert_eq!(state.mixed_lang_report.vhdl_sub, "heater_dac_ctrl");
        assert!(state.mixed_lang_report.nodes.len() >= 2);
        assert!(!state.mixed_lang_report.boundary_ports.is_empty());

        // 2. UVM 1.2 phase runner + CRV constraint solver + live DUT stimulus application
        state.queue_uvm_and_crv();
        state.flush_pending_workers_sync();
        let expected_dac0 = {
            let uvm_rep = state.uvm_crv_report.as_ref().expect("UVM+CRV report present");
            assert_eq!(uvm_rep.uvm_phases.len(), 9);
            assert!(!uvm_rep.dac_codes.is_empty());
            uvm_rep.dac_codes[0]
        };
        state.apply_crv_stimulus();
        assert_eq!(state.dac_codes[0], expected_dac0);

        // 3. QPU Suite (Fock, VQE, QAOA, Wigner, GKP, RHG)
        state.queue_qpu_suite(8, 1);
        state.flush_pending_workers_sync();
        let qpu = state.qpu_report.as_ref().expect("QPU report present");
        assert!(qpu.modes <= 6);
        assert!(!qpu.fock_probs.is_empty());
        assert!(!qpu.vqe_trace.is_empty());
        assert!(!qpu.qaoa_trace.is_empty());
        assert_eq!(qpu.wigner_grid.len(), qpu.wigner_grid_n * qpu.wigner_grid_n);

        // 4. Physical multiphysics + DRC + LVS + PEX on real Layout
        let gds = state.synthesize_active_qpu_gds_bytes();
        let layout = layout_sim::GdsReader::new(std::io::Cursor::new(&gds))
            .load_layout()
            .expect("valid QPU GDSII");
        state.active_layout = Some(layout);
        state.queue_physical_analysis();
        state.flush_pending_workers_sync();
        let phys = state.physical_report.as_ref().expect("Physical report present");
        assert!(phys.peak_temp_c >= 25.0);
        assert_eq!(phys.temp_grid.len(), phys.grid_width * phys.grid_height);
        assert_eq!(phys.ir_drop_grid.len(), phys.grid_width * phys.grid_height);
        assert_eq!(phys.aerial_grid.len(), phys.grid_width * phys.grid_height);

        // 5. Signoff G1-G8 using live UCDB + DRC/LVS counts
        state.queue_signoff();
        state.flush_pending_workers_sync();
        assert!(state.signoff_report.as_ref().map(|r| r.gates.len()).unwrap_or(0) == 8);
    }

    #[test]
    fn test_step5_layout_edit_move_rotate_pin_undo_redo_and_cli_cmd() {
        let mut state = EdaState::default();
        let mut layout = Layout::new(1e-9);
        let wg_layer = layout.get_or_create_layer(1, 0);
        let child_idx = layout.create_cell("MZI_CELL");
        layout.cells[child_idx]
            .ensure_layer(wg_layer)
            .insert_box(Box2D::from_coords(0, 0, 4000, 500));
        let top_idx = layout.create_cell("TOP_QPU");
        layout.cells[top_idx].add_instance(layout_sim::Instance::new(
            child_idx,
            LayoutTransform::new(1000, 2000, Orientation::R0),
        ));

        state.active_layout = Some(layout);
        state.refresh_scene_instances_from_layout();
        assert!(!state.scene_instances.is_empty());

        let id = state.scene_instances[0].id;
        let orig_x = state.scene_instances[0].dx_dbu;
        assert!(state.move_instance_by_dbu(id, 500, 0, 100));
        assert!(state.scene_rebuild_needed);
        assert_ne!(state.scene_instances[0].dx_dbu, orig_x);

        assert!(state.rotate_instance_90(id));
        assert!(state.undo_layout_edit());
        assert!(state.undo_layout_edit());
        assert_eq!(state.scene_instances[0].dx_dbu, orig_x);
        assert!(state.redo_layout_edit());

        // Pin blocks moves cleanly
        assert!(state.toggle_pin_instance(id));
        assert!(!state.move_instance_by_dbu(id, 200, 0, 100));

        let cli = state.equivalent_cli_command(ThemeMode::White);
        assert!(cli.contains("--theme white"));
    }

    #[test]
    fn test_apb_pure_electronics_preset_and_fsm_viewer_data() {
        let mut state = EdaState::default();
        // Verify default FIFO+QPU has live FSM tracking & transition history
        let fifo_engine = state.ultra_engine.as_ref().expect("default ultra engine");
        assert!(fifo_engine.ucdb.fsm_db.fsms.contains_key("tb_fifo_controller.dut.current_state"));
        assert!(!state.fsm_history.is_empty(), "FIFO FSM transitions should be logged");

        // Switch to Pure Electronics AMBA APB mode
        state.exec_cli("apb");
        assert!(state.electronics_only);
        let apb_engine = state.ultra_engine.as_ref().expect("APB ultra engine");
        assert!(
            apb_engine.ucdb.fsm_db.fsms.contains_key("tb_apb.dut.apb_state"),
            "APB FSM should be extracted into UCDB"
        );
        let apb_fsm = &apb_engine.ucdb.fsm_db.fsms["tb_apb.dut.apb_state"];
        assert_eq!(apb_fsm.state_coverage_percentage(), 100.0);
        let (_, prdata, _) = apb_engine.read_signal("dut.prdata").expect("read dut.prdata");
        assert_eq!(prdata.aval, 0xCAFE_1234);
        assert!(
            state.sva_assertions.iter().all(|a| a.fail_count == 0),
            "APB SVA protocol assertions should have zero failures"
        );
        assert!(!state.fsm_history.is_empty(), "APB FSM history should populate");
    }
}
