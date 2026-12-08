use std::io::{Write, Result};
use crate::pex::ExtractedNetParasitics;

/// Triple timing delay tuple: (minimum, typical, maximum) in picoseconds.
#[derive(Debug, Clone, Copy)]
pub struct TimingTriple {
    pub min_ps: f64,
    pub typ_ps: f64,
    pub max_ps: f64,
}

impl TimingTriple {
    pub fn symmetrical(delay_ps: f64) -> Self {
        Self {
            min_ps: delay_ps * 0.85,
            typ_ps: delay_ps,
            max_ps: delay_ps * 1.25,
        }
    }
}

/// Extracted Interconnect Delay Entry for SDF Back-Annotation.
#[derive(Debug, Clone)]
pub struct SdfInterconnect {
    pub net_name: String,
    pub driver_port: String,
    pub load_port: String,
    pub delay: TimingTriple,
}

/// IEEE 1497 Standard Delay Format (SDF v3.0) Generator.
pub struct SdfWriter;

impl SdfWriter {
    /// Generates standard IEEE 1497 SDF 3.0 content from extracted net parasitics.
    pub fn generate_sdf_string(
        design_name: &str,
        nets: &[ExtractedNetParasitics],
        interconnects: &[SdfInterconnect],
    ) -> String {
        let mut buffer = Vec::new();
        Self::write_sdf(&mut buffer, design_name, nets, interconnects).unwrap();
        String::from_utf8(buffer).unwrap()
    }

    /// Writes IEEE 1497 SDF 3.0 file to any `Write` stream.
    pub fn write_sdf<W: Write>(
        writer: &mut W,
        design_name: &str,
        nets: &[ExtractedNetParasitics],
        interconnects: &[SdfInterconnect],
    ) -> Result<()> {
        writeln!(writer, "(DELAYFILE")?;
        writeln!(writer, "  (SDFVERSION \"3.0\")")?;
        writeln!(writer, "  (DESIGN \"{}\")", design_name)?;
        writeln!(writer, "  (DATE \"2026-11-20\")")?;
        writeln!(writer, "  (VENDOR \"KLayout Native EDA Engine\")")?;
        writeln!(writer, "  (PROGRAM \"layout_sim\")")?;
        writeln!(writer, "  (VERSION \"0.1.0\")")?;
        writeln!(writer, "  (DIVIDER /)")?;
        writeln!(writer, "  (VOLTAGE 1.0:1.0:1.0)")?;
        writeln!(writer, "  (PROCESS \"typical\")")?;
        writeln!(writer, "  (TEMPERATURE 25.0:25.0:25.0)")?;
        writeln!(writer, "  (TIMESCALE 1ps)\n")?;

        // Write Top-Level Cell Delay Annotation
        writeln!(writer, "  (CELL")?;
        writeln!(writer, "    (CELLTYPE \"{}\")", design_name)?;
        writeln!(writer, "    (INSTANCE *)")?;
        writeln!(writer, "    (DELAY")?;
        writeln!(writer, "      (ABSOLUTE")?;

        // 1. Explicit Interconnect delay paths
        for conn in interconnects {
            writeln!(
                writer,
                "        (INTERCONNECT {} {} ({:.1}:{:.1}:{:.1}))",
                conn.driver_port,
                conn.load_port,
                conn.delay.min_ps,
                conn.delay.typ_ps,
                conn.delay.max_ps
            )?;
        }

        // 2. Extracted PEX distributed nets
        for net in nets {
            let delay = TimingTriple::symmetrical(net.elmore_delay_ps.max(0.5));
            writeln!(
                writer,
                "        (INTERCONNECT {}.src {}.in ({:.1}:{:.1}:{:.1}))",
                net.net_name,
                net.net_name,
                delay.min_ps,
                delay.typ_ps,
                delay.max_ps
            )?;
        }

        writeln!(writer, "      )")?;
        writeln!(writer, "    )")?;
        writeln!(writer, "  )")?;
        writeln!(writer, ")")?;

        writer.flush()?;
        Ok(())
    }
}
